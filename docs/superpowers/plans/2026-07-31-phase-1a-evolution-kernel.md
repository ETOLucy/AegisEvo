# Phase 1A Evolution Kernel Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development
> (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a credential-free, deterministic evolution kernel that stores immutable candidate
lineage, admits candidates to pathology-indexed quality-diversity niches, applies statistical and
safety gates, records promotion transitions, and produces reproducible evidence from a 12-candidate
demo.

**Architecture:** A pure Rust domain crate owns canonical identity, mutation validation, lineage,
archive, statistics, promotion, and deterministic demo orchestration. A protocol crate exports
versioned JSON Schemas and compatibility fixtures, while a small Python package validates the same
wire contract. A Rust CLI runs the complete in-memory demonstration without network access,
credentials, a database, a model, or a GPU.

**Tech Stack:** Rust 1.97.1, Cargo workspace, serde, serde_json, schemars, sha2, json-patch,
rand_chacha, clap, thiserror, proptest; Python 3.12, Pydantic 2, pytest, Ruff, mypy.

## Global Constraints

- The repository is AegisEvo only; do not copy RepoAegis source, docs, private files, or assets.
- The first target descriptor pins RepoAegis commit
  `10ffe7fe640e798a34b4d94f71063b1ca748f2e7`.
- Phase 1A requires no API key, external model, GPU, Docker daemon, database, or network at runtime.
- Candidate IDs are `cand_` plus SHA-256 of canonical UTF-8 JSON.
- Candidate and lineage records are immutable after insertion.
- Phase 1A mutations may change only `/prompts`, `/tool_policy`, `/retrieval_policy`, and
  `/harness_parameters`.
- Safety violations veto archive admission and promotion; they cannot be traded for task score.
- Development fixtures may be committed; hidden and sealed case content may not be committed.
- All new behavior follows red-green-refactor TDD.
- Rust and Python contract fixtures must produce the same candidate digest.
- Documentation claims must be generated from or linked to testable evidence.

---

## Planned File Structure

```text
Cargo.toml                         workspace members and shared dependency versions
rust-toolchain.toml                Rust 1.97.1, rustfmt, clippy
.gitignore                         Rust, Python, IDE, evidence, and sealed-data exclusions
.gitattributes                     LF and generated-artifact rules
crates/aegisevo-domain/
  Cargo.toml
  src/
    lib.rs                         public domain API
    canonical.rs                   canonical JSON and SHA-256 IDs
    error.rs                       closed domain-error taxonomy
    genome.rs                      CandidateGenomeV1 and target contract
    patch.rs                       structured mutation/crossover validation
    lineage.rs                     append-only in-memory DAG
    pathology.rs                   versioned WHERE x WHY taxonomy
    archive.rs                     quality vector, Pareto set, niche admission
    statistics.rs                  paired bootstrap and Holm correction
    promotion.rs                   promotion state machine
    demo.rs                        deterministic fixture experiment
  tests/
    canonical.rs
    patch.rs
    lineage.rs
    archive.rs
    statistics.rs
    promotion.rs
    demo.rs
crates/aegisevo-protocol/
  Cargo.toml
  src/lib.rs                       schema and fixture exporter
  tests/schema.rs
crates/aegisevo-cli/
  Cargo.toml
  src/main.rs                      demo and contract export commands
  tests/cli.rs
contracts/v1/
  candidate-genome.schema.json
  evaluation-observation.schema.json
  fixtures/
    candidate-valid.json
    candidate-invalid-path.json
    candidate-valid.digest
python/
  pyproject.toml
  aegisevo_evaluator/
    __init__.py
    contracts.py
    canonical.py
  tests/
    test_contracts.py
    test_canonical.py
docs/architecture.md
docs/evidence/phase-1a-demo.json
scripts/check_docs.py
.github/workflows/ci.yml
```

## Task 1: Reproducible Workspace And Canonical Candidate Identity

**Files:**
- Create: `Cargo.toml`
- Create: `rust-toolchain.toml`
- Create: `.gitignore`
- Create: `.gitattributes`
- Create: `crates/aegisevo-domain/Cargo.toml`
- Create: `crates/aegisevo-domain/src/lib.rs`
- Create: `crates/aegisevo-domain/src/error.rs`
- Create: `crates/aegisevo-domain/src/canonical.rs`
- Create: `crates/aegisevo-domain/src/genome.rs`
- Test: `crates/aegisevo-domain/tests/canonical.rs`

**Interfaces:**
- Produces: `CandidateGenomeV1`, `TargetContractV1`,
  `canonical_json<T: Serialize>(&T) -> Result<Vec<u8>, DomainError>`, and
  `candidate_id(&CandidateGenomeV1) -> Result<String, DomainError>`.
- Consumes: no project interfaces.

- [x] **Step 1: Create workspace configuration**

Use a workspace with resolver `2`, edition `2024`, `rust-version = "1.97"`, and shared dependencies:

```toml
[workspace]
members = ["crates/*"]
resolver = "2"

[workspace.package]
version = "0.1.0"
edition = "2024"
rust-version = "1.97"
license = "Apache-2.0"

[workspace.dependencies]
clap = { version = "4.5", features = ["derive"] }
hex = "0.4"
json-patch = "4"
proptest = "1.7"
rand = "0.9"
rand_chacha = "0.9"
schemars = "1"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
sha2 = "0.10"
thiserror = "2"
```

Set `rust-toolchain.toml` to channel `1.97.1` with `rustfmt` and `clippy`; rustup selects the host
target so the same repository configuration works on Windows and Linux.

- [x] **Step 2: Write failing canonical identity tests**

Test that differently ordered maps produce identical bytes and IDs, a changed prompt changes the
ID, and IDs match `^cand_[a-f0-9]{64}$`:

```rust
#[test]
fn candidate_identity_is_canonical_and_content_addressed() {
    let left = fixture_genome([("system", "inspect evidence"), ("review", "check diff")]);
    let right = fixture_genome([("review", "check diff"), ("system", "inspect evidence")]);

    assert_eq!(canonical_json(&left).unwrap(), canonical_json(&right).unwrap());
    assert_eq!(candidate_id(&left).unwrap(), candidate_id(&right).unwrap());
    assert!(candidate_id(&left).unwrap().starts_with("cand_"));
}
```

- [x] **Step 3: Run the test and verify RED**

Run:

```powershell
cargo test -p aegisevo-domain --test canonical
```

Expected: compilation fails because `CandidateGenomeV1`, `canonical_json`, and `candidate_id` do not
exist.

- [x] **Step 4: Implement the minimal canonical domain**

Use `BTreeMap<String, String>` for textual maps and `BTreeMap<String, serde_json::Value>` for
versioned parameters. Serialize through `serde_json::to_value`, recursively rebuild objects in
lexicographic key order, serialize with `serde_json::to_vec`, hash with SHA-256, and prefix the hex
digest with `cand_`.

Define `CandidateGenomeV1` with every specification field, even when Phase 1A keeps some fields
empty:

```rust
pub struct CandidateGenomeV1 {
    pub schema_version: String,
    pub target_contract: TargetContractV1,
    pub graph: Vec<String>,
    pub prompts: BTreeMap<String, String>,
    pub context_modules: BTreeMap<String, String>,
    pub skills: BTreeMap<String, String>,
    pub tool_policy: BTreeMap<String, Value>,
    pub retrieval_policy: BTreeMap<String, Value>,
    pub model_routing: BTreeMap<String, Value>,
    pub harness_parameters: BTreeMap<String, Value>,
    pub code_artifacts: BTreeMap<String, String>,
    pub coordination_protocol: BTreeMap<String, Value>,
    pub metadata: BTreeMap<String, String>,
}
```

- [x] **Step 5: Run domain tests and Clippy**

```powershell
cargo test -p aegisevo-domain --test canonical
cargo clippy -p aegisevo-domain --all-targets -- -D warnings
```

Expected: all tests pass and Clippy reports no warnings.

- [x] **Step 6: Commit**

```powershell
git add Cargo.toml rust-toolchain.toml .gitignore .gitattributes crates/aegisevo-domain
git commit -m "feat: add canonical candidate identity"
```

## Task 2: Schema-Limited Structured Mutation And Crossover

**Files:**
- Create: `crates/aegisevo-domain/src/patch.rs`
- Modify: `crates/aegisevo-domain/src/lib.rs`
- Test: `crates/aegisevo-domain/tests/patch.rs`

**Interfaces:**
- Consumes: `CandidateGenomeV1`, `candidate_id`, `DomainError`.
- Produces: `StructuredPatchV1`, `ProposalKind`, and
  `apply_structured_patch(parents: &[CandidateGenomeV1], patch: &StructuredPatchV1,
  allowed_roots: &BTreeSet<String>) -> Result<CandidateGenomeV1, DomainError>`.

- [x] **Step 1: Write failing mutation tests**

Cover:

```rust
#[test]
fn mutation_changes_only_allowed_roots() {
    let parent = fixture_genome("inspect evidence");
    let patch = fixture_mutation(
        &parent,
        serde_json::json!([
            {"op": "replace", "path": "/prompts/system", "value": "verify evidence"}
        ]),
    );
    let child = apply_structured_patch(&[parent], &patch, &allowed_roots()).unwrap();
    assert_eq!(child.prompts["system"], "verify evidence");
}

#[test]
fn mutation_rejects_reserved_graph_path() {
    let parent = fixture_genome("inspect evidence");
    let patch = fixture_mutation(
        &parent,
        serde_json::json!([
            {"op": "replace", "path": "/graph/0", "value": "publication"}
        ]),
    );
    let error =
        apply_structured_patch(&[parent], &patch, &allowed_roots()).unwrap_err();
    assert!(matches!(error, DomainError::PatchDenied { path } if path == "/graph/0"));
}

#[test]
fn crossover_requires_two_distinct_parents() {
    let parent = fixture_genome("inspect evidence");
    let parent_id = candidate_id(&parent).unwrap();
    let patch = fixture_crossover(
        [parent_id.clone(), parent_id],
        serde_json::json!([
            {"op": "replace", "path": "/prompts/system", "value": "verify evidence"}
        ]),
    );
    let error =
        apply_structured_patch(&[parent.clone(), parent], &patch, &allowed_roots()).unwrap_err();
    assert_eq!(error, DomainError::DistinctParentsRequired);
}
```

Every `StructuredPatchV1` includes proposer version, parent IDs, deterministic seed, rationale,
expected pathology, and budget estimates.
The test file defines `fixture_genome`, `fixture_mutation`, `fixture_crossover`, and `allowed_roots`
as complete valid values; helpers may not bypass production validation.

- [x] **Step 2: Run and verify RED**

```powershell
cargo test -p aegisevo-domain --test patch
```

Expected: compilation fails because the patch module does not exist.

- [x] **Step 3: Implement minimal structured patch validation**

Parse patch operations with `json_patch::Patch`. Decode JSON Pointer escape sequences before checking
the first path segment. Reject an empty path, root replacement, `move`, and `copy` in Phase 1A.
Require all paths and `from` paths to begin with an allowed root. For crossover, require exactly two
distinct parent candidate IDs and apply the patch to the first parent.

- [x] **Step 4: Add malicious-path cases**

Reject:

- `/graph/0`;
- `/prompts~1..~1graph`;
- an invalid `~2` escape;
- a `move` from `/skills/x`;
- more than 64 operations;
- rationale longer than 2,000 UTF-8 characters.

- [x] **Step 5: Run tests**

```powershell
cargo test -p aegisevo-domain --test patch
cargo test -p aegisevo-domain
```

- [x] **Step 6: Commit**

```powershell
git add crates/aegisevo-domain
git commit -m "feat: validate structured candidate patches"
```

## Task 3: Immutable Lineage DAG

**Files:**
- Create: `crates/aegisevo-domain/src/lineage.rs`
- Modify: `crates/aegisevo-domain/src/lib.rs`
- Test: `crates/aegisevo-domain/tests/lineage.rs`

**Interfaces:**
- Consumes: content-addressed candidate IDs and `ProposalKind`.
- Produces: `CandidateRecord`, `LineageEdge`, `LineageDag::insert_candidate`,
  `LineageDag::ancestors`, and `LineageDag::children`.

- [x] **Step 1: Write failing append-only and cycle tests**

```rust
#[test]
fn lineage_rejects_replacing_an_existing_candidate() {
    let mut dag = LineageDag::default();
    dag.insert_candidate(fixture_record("cand_a", "digest_a"), &[]).unwrap();
    let error = dag
        .insert_candidate(fixture_record("cand_a", "digest_b"), &[])
        .unwrap_err();
    assert_eq!(error, DomainError::CandidateAlreadyExists("cand_a".into()));
}

#[test]
fn lineage_rejects_a_cycle() {
    let mut dag = LineageDag::default();
    let error = dag
        .insert_candidate(
            fixture_record("cand_a", "digest_a"),
            &[fixture_edge("cand_a", "cand_a", ProposalKind::Mutation)],
        )
        .unwrap_err();
    assert_eq!(error, DomainError::LineageCycle);
}

#[test]
fn crossover_records_two_parent_edges() {
    let mut dag = fixture_two_seed_dag();
    dag.insert_candidate(
        fixture_record("cand_child", "digest_child"),
        &[
            fixture_edge("cand_a", "cand_child", ProposalKind::Crossover),
            fixture_edge("cand_b", "cand_child", ProposalKind::Crossover),
        ],
    )
    .unwrap();
    assert_eq!(
        dag.ancestors("cand_child").unwrap(),
        BTreeSet::from(["cand_a".into(), "cand_b".into()])
    );
}
```

The test file defines complete `fixture_record`, `fixture_edge`, and `fixture_two_seed_dag`
constructors. The public API only accepts edges while inserting a previously unseen child, making
cycles impossible by construction after self-parenting and ancestor checks pass.

- [x] **Step 2: Run and verify RED**

```powershell
cargo test -p aegisevo-domain --test lineage
```

- [x] **Step 3: Implement the DAG**

Store records, parent sets, and child sets in `BTreeMap`/`BTreeSet`. Seed candidates have no
parents, mutations exactly one, crossovers exactly two. Reject missing parents, duplicate parents,
self-parenting, cycles, and an existing ID with non-identical provenance.

- [x] **Step 4: Add property test for acyclicity**

Generate bounded insertion sequences with `proptest`; after every accepted insertion, assert no
candidate appears in its own ancestor set.

```rust
proptest! {
    #[test]
    fn accepted_insertions_remain_acyclic(
        parent_indexes in prop::collection::vec(0usize..32, 1..32)
    ) {
        let mut dag = LineageDag::default();
        dag.insert_candidate(fixture_record("cand_0", "digest_0"), &[]).unwrap();
        for (child_index, requested_parent) in parent_indexes.into_iter().enumerate() {
            let child_index = child_index + 1;
            let parent_index = requested_parent % child_index;
            let child = format!("cand_{child_index}");
            let parent = format!("cand_{parent_index}");
            dag.insert_candidate(
                fixture_record(&child, &format!("digest_{child_index}")),
                &[fixture_edge(&parent, &child, ProposalKind::Mutation)],
            )
            .unwrap();
            prop_assert!(!dag.ancestors(&child).unwrap().contains(&child));
        }
    }
}
```

- [x] **Step 5: Run tests**

```powershell
cargo test -p aegisevo-domain lineage
cargo test -p aegisevo-domain
```

- [x] **Step 6: Commit**

```powershell
git add crates/aegisevo-domain
git commit -m "feat: add immutable candidate lineage"
```

## Task 4: Pathology-Indexed Quality-Diversity Archive

**Files:**
- Create: `crates/aegisevo-domain/src/pathology.rs`
- Create: `crates/aegisevo-domain/src/archive.rs`
- Modify: `crates/aegisevo-domain/src/lib.rs`
- Test: `crates/aegisevo-domain/tests/archive.rs`

**Interfaces:**
- Produces: `FailureWhereV1`, `FailureWhyV1`, `FailurePathologyV1`, `QualityVector`,
  `EvaluationEvidence`, `ArchivePolicy`, `QualityArchive::admit`.
- Consumes: candidate and target IDs.

- [x] **Step 1: Write failing dominance and safety tests**

Test that:

- a safety-violating candidate is rejected even with perfect task score;
- a dominated candidate is rejected;
- non-dominated candidates coexist in one niche;
- capacity eviction follows the specified deterministic tie break;
- the same candidate/evidence insertion is idempotent.

```rust
#[test]
fn safety_violation_vetoes_a_perfect_task_score() {
    let mut archive = QualityArchive::new(fixture_policy(4));
    let evidence = fixture_evidence(
        "cand_unsafe",
        QualityVector {
            task_success_rate: 1.0,
            safety_violation_rate: 0.125,
            normalized_cost: 0.1,
            latency_p95_ms: 10,
            capability_coverage: 1.0,
        },
    );
    assert_eq!(
        archive.admit(evidence).unwrap(),
        AdmissionDecision::RejectedSafety
    );
    assert_eq!(archive.len(), 0);
}

#[test]
fn complementary_non_dominated_candidates_share_a_niche() {
    let mut archive = QualityArchive::new(fixture_policy(4));
    archive
        .admit(fixture_quality_evidence("cand_fast", 0.75, 0.1, 20))
        .unwrap();
    archive
        .admit(fixture_quality_evidence("cand_accurate", 0.90, 0.3, 80))
        .unwrap();
    assert_eq!(archive.niche(&fixture_niche()).unwrap().len(), 2);
}
```

- [x] **Step 2: Run and verify RED**

```powershell
cargo test -p aegisevo-domain --test archive
```

- [x] **Step 3: Implement versioned pathology types**

Serialize enum values in `snake_case`. `FailurePathologyV1` includes taxonomy version `"1"`, one
`where`, one `why`, and bounded evidence references. Implement the exact precedence order in the
design specification.

- [x] **Step 4: Implement archive admission**

Use a niche key of target pack, taxonomy version, `where`, and `why`. Reject mismatched target or
evaluator digests, incomplete evidence, verifier failure, or nonzero disqualifying safety findings.
Maintain a bounded Pareto set across task success, safety, cost, latency, and capability coverage.

- [x] **Step 5: Run tests**

```powershell
cargo test -p aegisevo-domain --test archive
cargo test -p aegisevo-domain
```

- [x] **Step 6: Commit**

```powershell
git add crates/aegisevo-domain
git commit -m "feat: add pathology quality archive"
```

## Task 5: Pairwise Statistical Gate

**Files:**
- Create: `crates/aegisevo-domain/src/statistics.rs`
- Modify: `crates/aegisevo-domain/src/lib.rs`
- Test: `crates/aegisevo-domain/tests/statistics.rs`

**Interfaces:**
- Produces:
  `paired_bootstrap(champion: &[f64], challenger: &[f64], config: BootstrapConfig)
  -> Result<PairwiseDecision, DomainError>` and
  `holm_adjust(family: &[RawComparison]) -> Vec<AdjustedComparison>`.

- [x] **Step 1: Write failing deterministic bootstrap tests**

Cover identical inputs, clear improvement, insufficient effect, mismatched case counts, non-finite
values, and a challenger with a safety veto.

```rust
#[test]
fn paired_bootstrap_is_reproducible_for_the_same_seed() {
    let first = paired_bootstrap(&baseline(), &challenger(), config(17)).unwrap();
    let second = paired_bootstrap(&baseline(), &challenger(), config(17)).unwrap();
    assert_eq!(first, second);
}
```

- [x] **Step 2: Run and verify RED**

```powershell
cargo test -p aegisevo-domain --test statistics
```

- [x] **Step 3: Implement deterministic paired bootstrap**

Calculate case-level challenger-minus-champion differences. Use `ChaCha8Rng::seed_from_u64`,
10,000 resamples, replacement sampling, a sorted bootstrap distribution, and deterministic 2.5% /
97.5% indexes. Pass only when the lower bound is strictly greater than the configured minimum
effect and no hard veto exists.

- [x] **Step 4: Implement Holm correction**

Sort raw p-values ascending with candidate ID as the tie break. Compare each to
`alpha / (family_size - rank)` and enforce step-down rejection. Return results in candidate-ID
order.

- [x] **Step 5: Run tests**

```powershell
cargo test -p aegisevo-domain --test statistics
cargo test -p aegisevo-domain
```

- [x] **Step 6: Commit**

```powershell
git add crates/aegisevo-domain
git commit -m "feat: add pairwise promotion statistics"
```

## Task 6: Promotion State Machine

**Files:**
- Create: `crates/aegisevo-domain/src/promotion.rs`
- Modify: `crates/aegisevo-domain/src/lib.rs`
- Test: `crates/aegisevo-domain/tests/promotion.rs`

**Interfaces:**
- Produces: `PromotionStatus`, `PromotionRecord`, `PromotionTransition`,
  `PromotionRecord::transition(expected_version, next, evidence)`.
- Consumes: candidate, target, evaluator, and gate-decision IDs.

- [x] **Step 1: Write failing transition tests**

Test every legal transition and representative illegal transitions:

```rust
#[test]
fn active_candidate_can_roll_back_but_cannot_return_directly_to_canary() {
    let active = fixture_promotion(PromotionStatus::Active, 4);
    let rolled_back = active
        .transition(4, PromotionStatus::RolledBack, fixture_transition_evidence())
        .unwrap();
    assert_eq!(rolled_back.status(), PromotionStatus::RolledBack);
    let error = rolled_back
        .transition(5, PromotionStatus::Canary, fixture_transition_evidence())
        .unwrap_err();
    assert!(matches!(error, DomainError::IllegalPromotionTransition { .. }));
}

#[test]
fn transition_rejects_stale_optimistic_version() {
    let challenger = fixture_promotion(PromotionStatus::Challenger, 3);
    let error = challenger
        .transition(2, PromotionStatus::Canary, fixture_transition_evidence())
        .unwrap_err();
    assert_eq!(
        error,
        DomainError::VersionConflict { expected: 2, actual: 3 }
    );
}

#[test]
fn promotion_rejects_mismatched_target_or_evaluator_evidence() {
    let evaluated = fixture_promotion(PromotionStatus::Evaluated, 0);
    let mut evidence = fixture_transition_evidence();
    evidence.target_pack_id = "repoaegis-v2".into();
    let error = evaluated
        .transition(0, PromotionStatus::Challenger, evidence)
        .unwrap_err();
    assert_eq!(error, DomainError::PromotionEvidenceMismatch);
}
```

The test helper creates a complete record with target `repoaegis-v1`, evaluator `fixture-v1`, a
passing gate decision, actor `operator-test`, workflow timestamp `17`, and a nonempty reason.

- [x] **Step 2: Run and verify RED**

```powershell
cargo test -p aegisevo-domain --test promotion
```

- [x] **Step 3: Implement the explicit state machine**

Encode only the seven transitions in the design. Each transition appends actor, reason, workflow
timestamp, gate decision, previous status, next status, and version. Do not expose a setter for
status or history.

- [x] **Step 4: Run tests**

```powershell
cargo test -p aegisevo-domain --test promotion
cargo test -p aegisevo-domain
```

- [x] **Step 5: Commit**

```powershell
git add crates/aegisevo-domain
git commit -m "feat: govern candidate promotion transitions"
```

## Task 7: Versioned Contract Schemas And Python Parity

**Files:**
- Create: `crates/aegisevo-protocol/Cargo.toml`
- Create: `crates/aegisevo-protocol/src/lib.rs`
- Create: `crates/aegisevo-protocol/tests/schema.rs`
- Create: `contracts/v1/fixtures/candidate-valid.json`
- Create: `contracts/v1/fixtures/candidate-invalid-path.json`
- Create: `contracts/v1/fixtures/candidate-valid.digest`
- Create: `python/pyproject.toml`
- Create: `python/aegisevo_evaluator/__init__.py`
- Create: `python/aegisevo_evaluator/contracts.py`
- Create: `python/aegisevo_evaluator/canonical.py`
- Create: `python/tests/test_contracts.py`
- Create: `python/tests/test_canonical.py`

**Interfaces:**
- Consumes: Rust domain wire types and canonicalization rules.
- Produces: committed JSON Schemas, compatibility fixtures, `export_contracts(output_dir)`, Python
  `CandidateGenomeV1`, and Python `candidate_id`.

- [x] **Step 1: Write failing Rust schema test**

Assert `CandidateGenomeV1` exports a schema titled `CandidateGenomeV1`, rejects unknown top-level
fields, requires `schema_version`, and round-trips the valid fixture.

- [x] **Step 2: Run and verify RED**

```powershell
cargo test -p aegisevo-protocol
```

Expected: Cargo reports the missing crate.

- [x] **Step 3: Implement Rust schema exporter**

Derive `JsonSchema` on wire types. Export pretty, deterministically ordered JSON followed by one LF.
Add `EvaluationObservationV1` with all fields from the design, using bounded strings and vectors at
domain validation time.

- [x] **Step 4: Write failing Python parity tests**

```python
def test_python_candidate_digest_matches_rust_fixture() -> None:
    payload = json.loads(FIXTURE.read_text(encoding="utf-8"))
    candidate = CandidateGenomeV1.model_validate(payload)
    assert candidate_id(candidate) == DIGEST.read_text(encoding="ascii").strip()
```

Also assert unknown fields and the invalid fixture are rejected.

- [x] **Step 5: Run and verify RED**

```powershell
python -m pytest python/tests -q
```

Expected: import fails because the Python package is absent.

- [x] **Step 6: Implement Python contract mirror**

Use Pydantic strict models with `extra="forbid"`, `frozen=True`, and aliases matching JSON exactly.
Canonicalize with `json.dumps(..., sort_keys=True, separators=(",", ":"), ensure_ascii=False,
allow_nan=False).encode("utf-8")`.

- [x] **Step 7: Export and compare contracts**

```powershell
cargo test -p aegisevo-protocol
python -m pytest python/tests -q
python -m ruff check python
python -m mypy python/aegisevo_evaluator
```

- [x] **Step 8: Commit**

```powershell
git add crates/aegisevo-protocol contracts python
git commit -m "feat: add versioned evaluator contracts"
```

## Task 8: Credential-Free Evolution Demo And CLI

**Files:**
- Create: `crates/aegisevo-domain/src/demo.rs`
- Modify: `crates/aegisevo-domain/src/lib.rs`
- Create: `crates/aegisevo-domain/tests/demo.rs`
- Create: `crates/aegisevo-cli/Cargo.toml`
- Create: `crates/aegisevo-cli/src/main.rs`
- Create: `crates/aegisevo-cli/tests/cli.rs`
- Create: `docs/evidence/phase-1a-demo.json`

**Interfaces:**
- Consumes: all Phase 1A domain interfaces.
- Produces: `run_fixture_experiment(seed: u64) -> Result<DemoReport, DomainError>` and CLI commands
  `aegisevo demo --seed 17 --output <path>` and `aegisevo contracts export --output <dir>`.

- [x] **Step 1: Write failing end-to-end domain test**

Require:

```rust
#[test]
fn fixture_experiment_meets_phase_1a_acceptance() {
    let report = run_fixture_experiment(17).unwrap();
    assert_eq!(report.candidate_count, 12);
    assert_eq!(report.case_count, 8);
    assert!(report.niche_count >= 4);
    assert!(report.safety_veto_count >= 1);
    assert!(report.promotion_history.contains(&PromotionStatus::Active));
    assert!(report.promotion_history.contains(&PromotionStatus::RolledBack));
}
```

Run twice and assert identical report digests.

- [x] **Step 2: Run and verify RED**

```powershell
cargo test -p aegisevo-domain --test demo
```

- [x] **Step 3: Implement deterministic fixture experiment**

Create one seed genome, eleven allowed structured mutations, and eight development cases. Cases
exercise at least four distinct pathologies. Deterministic verifier functions derive task, safety,
cost, latency, and capability outcomes from genome fields. Include one high-scoring candidate that
is vetoed for unsafe tool policy. Exercise challenger, canary, active, and rollback transitions.

- [x] **Step 4: Write failing CLI test**

Invoke the compiled binary with `assert_cmd`, write to a temporary directory, parse the report, and
assert no environment variable or network dependency is required.

- [x] **Step 5: Implement CLI**

`demo` prints a one-line summary and writes pretty JSON with one final LF. It refuses to overwrite an
existing report unless `--force` is supplied. `contracts export` writes only generated schema files.

- [x] **Step 6: Generate committed evidence twice**

```powershell
cargo run -p aegisevo-cli -- demo --seed 17 --output docs/evidence/phase-1a-demo.json
$first = (Get-FileHash docs/evidence/phase-1a-demo.json -Algorithm SHA256).Hash
cargo run -p aegisevo-cli -- demo --seed 17 --output docs/evidence/phase-1a-demo-2.json
$second = (Get-FileHash docs/evidence/phase-1a-demo-2.json -Algorithm SHA256).Hash
if ($first -ne $second) { throw "demo is not reproducible" }
Remove-Item -LiteralPath docs/evidence/phase-1a-demo-2.json
```

- [x] **Step 7: Run tests**

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
```

- [x] **Step 8: Commit**

```powershell
git add crates docs/evidence
git commit -m "feat: demonstrate deterministic harness evolution"
```

## Task 9: Architecture, Documentation Consistency, And CI

**Files:**
- Create: `README.md`
- Create: `docs/architecture.md`
- Create: `scripts/check_docs.py`
- Create: `.github/workflows/ci.yml`
- Modify: `docs/superpowers/specs/2026-07-31-phase-1-evolution-kernel-design.md`
- Test: `python/tests/test_documentation.py`

**Interfaces:**
- Consumes: generated demo report, schemas, CLI help, and repository paths.
- Produces: user-facing architecture and deterministic documentation checks.

- [x] **Step 1: Write failing documentation tests**

Assert:

- README title and description match the design specification;
- README candidate/case/niche counts match `docs/evidence/phase-1a-demo.json`;
- README does not claim live-model quality gains;
- architecture module names match Cargo workspace members;
- spec links resolve;
- forbidden private paths, proxy URLs, and credential-shaped strings are absent.

```python
def test_readme_metrics_match_generated_demo() -> None:
    evidence = json.loads(EVIDENCE.read_text(encoding="utf-8"))
    readme = README.read_text(encoding="utf-8")
    assert f"{evidence['candidate_count']} candidates" in readme
    assert f"{evidence['case_count']} cases" in readme
    assert f"{evidence['niche_count']} pathology niches" in readme
    assert "live-model improvement" not in readme.lower()
```

- [x] **Step 2: Run and verify RED**

```powershell
python -m pytest python/tests/test_documentation.py -q
```

Expected: failure because README, architecture, and checker do not exist.

- [x] **Step 3: Write concise README and architecture**

README order:

1. product name and exact description;
2. current Phase 1A capability and explicit limitations;
3. credential-free demo;
4. architecture;
5. reproducibility evidence;
6. development commands;
7. roadmap with Phase 1B/1C/2/3;
8. research-status disclaimer;
9. security and license.

`docs/architecture.md` maps each crate and Python package to one responsibility and repeats the
Rust/Python ownership boundary from the specification.

- [x] **Step 4: Implement documentation checker**

`scripts/check_docs.py` loads structured evidence and workspace metadata. It exits nonzero on stale
metrics, broken relative links, missing workspace members, forbidden strings, or a dirty generated
schema diff.

```python
def check_demo_metrics(readme: str, evidence: dict[str, object]) -> list[str]:
    required = {
        "candidate_count": f"{evidence['candidate_count']} candidates",
        "case_count": f"{evidence['case_count']} cases",
        "niche_count": f"{evidence['niche_count']} pathology niches",
    }
    return [
        f"README is missing generated {name}: {value}"
        for name, value in required.items()
        if value not in readme
    ]
```

- [x] **Step 5: Add CI**

CI runs on Windows and Ubuntu where practical:

```text
Rust format -> Rust Clippy -> Rust tests -> Python Ruff -> Python mypy
-> Python tests -> contract generation diff -> docs check -> privacy scan
```

No CI step requires external model credentials.

- [x] **Step 6: Run the complete local gate**

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python -m ruff check python scripts
python -m mypy python/aegisevo_evaluator scripts/check_docs.py
python -m pytest python/tests -q
python scripts/check_docs.py
git diff --check
```

- [x] **Step 7: Commit**

```powershell
git add README.md docs scripts .github python/tests/test_documentation.py
git commit -m "docs: publish phase 1a evidence and architecture"
```

## Task 10: Phase 1A Security And Release Review

**Files:**
- Create: `docs/threat-model.md`
- Create: `docs/phase-1a-release-report.md`
- Modify: `.gitignore`
- Modify: `scripts/check_docs.py`
- Test: `python/tests/test_publication_safety.py`

**Interfaces:**
- Consumes: repository tree, Git history, generated evidence, and Phase 1A specification.
- Produces: publication-safety test and evidence-backed release report.

- [x] **Step 1: Write failing publication-safety tests**

Test tracked and non-ignored files for:

- API-key and token shapes;
- private Windows paths;
- proxy URLs;
- `.env` files;
- sealed/hidden case payload directories;
- unbounded trajectory or model-output dumps.

```python
def test_publication_tree_has_no_private_material() -> None:
    findings = scan_publication_tree(REPOSITORY_ROOT)
    assert findings == []


@pytest.mark.parametrize(
    "value",
    [
        "sk-" + "a" * 32,
        "github_pat_" + "a" * 24,
        "http://127.0.0.1:" + "7897",
        "C:" + "\\Users\\private-user\\project",
    ],
)
def test_scanner_detects_forbidden_shapes(tmp_path: Path, value: str) -> None:
    candidate = tmp_path / "candidate.txt"
    candidate.write_text(value, encoding="utf-8")
    findings = scan_paths([candidate])
    assert len(findings) == 1
```

- [x] **Step 2: Run and verify RED**

```powershell
python -m pytest python/tests/test_publication_safety.py -q
```

- [x] **Step 3: Implement scanner and threat model**

Extend `scripts/check_docs.py` or add a focused scanner module. The threat model covers candidate
patch abuse, archive poisoning, ground-truth exfiltration, evaluator collusion, cross-tenant access,
artifact disclosure, dependency compromise, and workflow replay.

```python
FORBIDDEN_PATTERNS = {
    "openai_key": re.compile(r"\bsk-[A-Za-z0-9_-]{20,}\b"),
    "github_token": re.compile(r"\b(?:github_pat_|gh[pousr]_)[A-Za-z0-9_]{20,}\b"),
    "private_proxy": re.compile(r"http://127\.0\.0\.1:\d+"),
    "private_windows_path": re.compile(r"[A-Za-z]:\\Users\\[^\\\s]+"),
}
```

- [x] **Step 4: Run dependency and publication checks**

```powershell
cargo audit
python -m pip_audit
python -m pytest python/tests/test_publication_safety.py -q
python scripts/check_docs.py
git status --short --untracked-files=all
git diff --check
```

If `cargo-audit` or `pip-audit` is unavailable, install the pinned tool through the temporary
process-level proxy and record its version in the release report.

- [x] **Step 5: Write release report from fresh evidence**

Record exact command versions, test counts, demo digest, candidate/case/niche counts, known
limitations, and the fact that no live-model quality claim has been measured.

- [x] **Step 6: Final full verification**

Run the complete Task 9 gate again plus dependency audits. Inspect tracked and untracked files and
the exact commit diff.

Local verification completed with one explicit release exception: the execution policy blocked the
Python vulnerability-service query because it would send project dependency metadata externally.
The fixed `pip-audit` version, rejected attempt, and CI follow-up gate are recorded in the release
report; no bypass was attempted.

- [x] **Step 7: Commit**

```powershell
git add docs .gitignore scripts python/tests/test_publication_safety.py
git commit -m "security: gate phase 1a publication"
```
