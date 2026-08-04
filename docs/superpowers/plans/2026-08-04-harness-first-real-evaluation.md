# Harness-First Real Evaluation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a real API-backed, sandboxed repository-task evaluation path that measures whether AegisEvo Harness-first evolution beats a fixed baseline and equal-budget random search.

**Architecture:** Extend the existing versioned observation contract with typed usage and normalized failure metadata, then add provider-neutral model, benchmark, and sandbox ports to the worker. Implement one OpenAI-compatible gateway and one Multi-SWE-bench adapter without allowing endpoint metadata past the adapter boundary. Run calibration, development, and frozen-final experiments through the existing fenced jobs, archive, paired statistics, and governed promotion flow.

**Tech Stack:** Rust 1.97.1, Tokio, Reqwest with rustls, SQLx/PostgreSQL 17, Axum, serde/schemars, Python 3.12/Pydantic, Docker, OpenAI Responses API, Multi-SWE-bench, SWE-bench Verified, SWE-bench-Live

## Global Constraints

- Read credentials and optional connection configuration only from process environment.
- No AegisEvo financial spend cap; equal task-level token and call budgets remain mandatory for experimental fairness.
- Never persist or publish credentials, API domains, base URLs, request URLs, proxy addresses, authorization headers, or raw transport errors.
- Persist model name, input/output/cached/reasoning tokens, request count, latency, and estimated cost.
- Keep the selected model fixed across baseline, random-search, and AegisEvo arms.
- Official benchmark tests are the primary correctness oracle and cannot be overridden by an LLM judge.
- Calibration tasks never enter reported quality statistics.
- Final tasks remain inaccessible until model, harness, evaluator, budgets, tools, safety policy, and seeds are frozen.
- Candidate genomes cannot modify benchmark tests, sandbox policy, model identity, safety gates, accounting, or arm budgets.
- Implement tasks in order; every new interface is test-first and provider-neutral.

---

### Task 1: Version the real-evaluation observation contract

**Files:**
- Modify: `crates/aegisevo-protocol/src/lib.rs`
- Modify: `python/aegisevo_evaluator/contracts.py`
- Modify: `crates/aegisevo-protocol/tests/schema.rs`
- Modify: `python/tests/test_contracts.py`
- Regenerate: `contracts/v1/evaluation-observation.schema.json`

**Interfaces:**
- Produces: `ModelUsageV1`, `EvaluationFailureV1`, and extended `EvaluationObservationV1`.
- Consumes: Existing `EvaluationCaseRoleV1` and `FailurePathologyV1`.

- [ ] **Step 1: Write failing Rust schema tests**

Assert that the observation schema requires `model_name`, `usage`, `estimated_cost`, and
`failure`, and rejects forbidden property names:

```rust
for required in ["model_name", "usage", "estimated_cost", "failure"] {
    assert!(schema["required"].as_array().unwrap().iter().any(|v| v == required));
}
let encoded = serde_json::to_string(&schema).unwrap();
for forbidden in ["base_url", "request_url", "proxy_url", "authorization"] {
    assert!(!encoded.contains(forbidden));
}
```

- [ ] **Step 2: Write failing Python contract tests**

Add strict models expected by the wire format:

```python
payload["model_name"] = "pinned-model"
payload["usage"] = {
    "input_tokens": 100,
    "output_tokens": 20,
    "cached_tokens": 40,
    "reasoning_tokens": 5,
    "model_call_count": 2,
}
payload["estimated_cost"] = 0.01
payload["failure"] = None
observation = EvaluationObservationV1.model_validate(payload)
assert observation.usage.cached_tokens == 40
```

Also inject `base_url` and assert strict validation rejects it.

- [ ] **Step 3: Run tests and verify RED**

```powershell
cargo test -p aegisevo-protocol --test schema
python -m pytest python/tests/test_contracts.py -q
```

Expected: Rust assertion or Python import/validation failure because the new types do not exist.

- [ ] **Step 4: Implement the shared types**

Add Rust structs:

```rust
#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ModelUsageV1 {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cached_tokens: u64,
    pub reasoning_tokens: u64,
    pub model_call_count: u32,
}

#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EvaluationFailureV1 {
    pub class: String,
    pub retryable: bool,
}
```

Extend `EvaluationObservationV1` with:

```rust
pub model_name: String,
pub usage: ModelUsageV1,
pub estimated_cost: f64,
pub failure: Option<EvaluationFailureV1>,
```

Remove the duplicated top-level `model_call_count`, `input_tokens`, and `output_tokens`. Mirror
the exact shape with strict frozen Pydantic models.

- [ ] **Step 5: Regenerate contracts and verify GREEN**

```powershell
cargo run -p aegisevo-cli -- contracts export --output .generated-contracts
Copy-Item .generated-contracts\evaluation-observation.schema.json contracts\v1\evaluation-observation.schema.json
cargo test -p aegisevo-protocol --test schema
python -m pytest python/tests/test_contracts.py -q
```

Expected: all contract tests pass.

- [ ] **Step 6: Commit**

```powershell
git add crates/aegisevo-protocol python/aegisevo_evaluator python/tests/test_contracts.py contracts/v1
git commit -m "feat: version real evaluation observations"
```

---

### Task 2: Define provider-neutral evaluation ports

**Files:**
- Create: `crates/aegisevo-worker/src/model.rs`
- Create: `crates/aegisevo-worker/src/benchmark.rs`
- Create: `crates/aegisevo-worker/src/sandbox.rs`
- Modify: `crates/aegisevo-worker/src/lib.rs`
- Create: `crates/aegisevo-worker/tests/ports.rs`

**Interfaces:**
- Produces:
  - `ModelGateway::respond(&ModelRequest) -> Result<ModelResponse, ModelError>`
  - `BenchmarkAdapter::materialize(&BenchmarkCase, &Path) -> Result<MaterializedCase, BenchmarkError>`
  - `BenchmarkAdapter::verify(&MaterializedCase) -> Result<VerifierOutcome, BenchmarkError>`
  - `SandboxRunner::run(&SandboxCommand) -> Result<SandboxOutput, SandboxError>`

- [ ] **Step 1: Write compile-failing interface tests**

Create fake implementations that use `async_trait` and assert typed responses can be constructed
without endpoint fields:

```rust
#[tokio::test]
async fn model_response_contains_usage_but_no_connection_metadata() {
    let response = FakeModel.respond(&fixture_request()).await.unwrap();
    assert_eq!(response.model_name, "fixture-model");
    assert_eq!(response.usage.model_call_count, 1);
}
```

- [ ] **Step 2: Run and verify RED**

```powershell
cargo test -p aegisevo-worker --test ports
```

Expected: compilation fails because the modules and traits do not exist.

- [ ] **Step 3: Implement minimal types and async traits**

Use bounded strings and byte buffers. `ModelError`, `BenchmarkError`, and `SandboxError` expose
only enum-like classes and static messages:

```rust
pub enum ModelError {
    MissingCredential,
    RateLimited,
    Transport,
    InvalidResponse,
    BudgetExceeded,
}
```

`ModelResponse` contains `model_name`, assistant text, `ModelUsageV1`, latency, estimated cost, and
a correlation ID. It has no URL, host, header, or raw-error field.

- [ ] **Step 4: Run interface tests**

```powershell
cargo test -p aegisevo-worker --test ports
cargo clippy -p aegisevo-worker --all-targets -- -D warnings
```

Expected: PASS.

- [ ] **Step 5: Commit**

```powershell
git add crates/aegisevo-worker
git commit -m "feat: define real evaluation adapter ports"
```

---

### Task 3: Implement environment configuration and redaction

**Files:**
- Create: `crates/aegisevo-worker/src/config.rs`
- Create: `crates/aegisevo-worker/src/redaction.rs`
- Modify: `crates/aegisevo-worker/src/lib.rs`
- Create: `crates/aegisevo-worker/tests/privacy.rs`

**Interfaces:**
- Produces:
  - `ModelConfig::from_env() -> Result<ModelConfig, ModelError>`
  - `sanitize_provider_error(&str) -> &'static str`
- Consumes: `OPENAI_API_KEY`, model name, and optional process-only connection settings.

- [ ] **Step 1: Write failing privacy tests**

Use synthetic secrets and endpoints:

```rust
#[test]
fn debug_output_never_contains_credentials_or_endpoint() {
    let config = ModelConfig::from_values(
        "synthetic-secret",
        "fixture-model",
        Some(&("https".to_owned() + "://" + "private.invalid/v1")),
    );
    let rendered = format!("{config:?}");
    assert!(!rendered.contains("synthetic-secret"));
    assert!(!rendered.contains("private.invalid"));
}
```

Also test sanitized transport errors containing a synthetic URL and proxy address.

- [ ] **Step 2: Run and verify RED**

```powershell
cargo test -p aegisevo-worker --test privacy
```

Expected: compile failure because config and redaction modules do not exist.

- [ ] **Step 3: Implement secret-bearing configuration**

Store the credential and endpoint in non-serializable wrappers with manual redacted `Debug`.
Expose only methods needed to construct the HTTP client. Never implement `Serialize` for
`ModelConfig`.

`sanitize_provider_error` maps inputs to static categories such as `provider_transport_error`,
`provider_rate_limited`, and `provider_invalid_response`; it never returns the input string.

- [ ] **Step 4: Verify privacy and publication scans**

```powershell
cargo test -p aegisevo-worker --test privacy
python -m pytest python/tests/test_publication_safety.py -q
python scripts/check_docs.py
```

Expected: PASS.

- [ ] **Step 5: Commit**

```powershell
git add crates/aegisevo-worker
git commit -m "security: isolate model connection configuration"
```

---

### Task 4: Implement the OpenAI-compatible model gateway

**Files:**
- Modify: `Cargo.toml`
- Modify: `crates/aegisevo-worker/Cargo.toml`
- Create: `crates/aegisevo-worker/src/openai_gateway.rs`
- Modify: `crates/aegisevo-worker/src/lib.rs`
- Create: `crates/aegisevo-worker/tests/openai_gateway.rs`

**Interfaces:**
- Produces: `OpenAiModelGateway` implementing `ModelGateway`.
- Consumes: `ModelConfig`, `ModelRequest`, Responses API JSON, usage metadata.

- [ ] **Step 1: Add mock-server contract tests**

Start a loopback Axum test server that returns a minimal Responses-shaped payload. Assert:

```rust
assert_eq!(response.model_name, "fixture-model");
assert_eq!(response.usage.input_tokens, 120);
assert_eq!(response.usage.output_tokens, 30);
assert_eq!(response.usage.cached_tokens, 40);
assert_eq!(response.usage.reasoning_tokens, 8);
assert_eq!(response.usage.model_call_count, 1);
```

Add tests for `429`, malformed JSON, and a transport failure whose public error contains no server
address.

- [ ] **Step 2: Run and verify RED**

```powershell
cargo test -p aegisevo-worker --test openai_gateway
```

Expected: compile failure because the gateway does not exist.

- [ ] **Step 3: Add the HTTP dependency**

Add workspace `reqwest` with `default-features = false`, `json`, and `rustls-tls`. Keep endpoint and
credential access inside this module.

- [ ] **Step 4: Implement one bounded Responses request**

Build the request from `ModelRequest`, set bearer auth from the secret wrapper, impose request and
response size limits, parse text plus usage, and map all errors to `ModelError`. Enforce
`max_output_tokens`, remaining task calls, and remaining task tokens before sending.

- [ ] **Step 5: Verify gateway tests**

```powershell
cargo test -p aegisevo-worker --test openai_gateway
cargo clippy -p aegisevo-worker --all-targets -- -D warnings
```

Expected: all gateway cases PASS.

- [ ] **Step 6: Commit**

```powershell
git add Cargo.toml Cargo.lock crates/aegisevo-worker
git commit -m "feat: add bounded model gateway"
```

---

### Task 5: Implement the process sandbox

**Files:**
- Create: `crates/aegisevo-worker/src/process_sandbox.rs`
- Modify: `crates/aegisevo-worker/src/lib.rs`
- Create: `crates/aegisevo-worker/tests/process_sandbox.rs`

**Interfaces:**
- Produces: `ProcessSandbox` implementing `SandboxRunner`.
- Consumes: canonical workspace root, allowlisted executable/action, timeout, output byte limit.

- [ ] **Step 1: Write failing sandbox tests**

Test:

- a command inside the task workspace succeeds;
- `..` and absolute escape paths are rejected;
- non-allowlisted commands are rejected;
- environment variables containing credentials and connection configuration are removed;
- timeout terminates the process;
- stdout/stderr are truncated at the declared byte limit.

- [ ] **Step 2: Run and verify RED**

```powershell
cargo test -p aegisevo-worker --test process_sandbox
```

Expected: compile failure because `ProcessSandbox` does not exist.

- [ ] **Step 3: Implement minimal allowlisted execution**

Canonicalize the task root and working directory before spawn. Construct a clean environment
containing only explicit task variables. Use Tokio process timeout and bounded output collection.
Represent tools as an enum rather than accepting arbitrary shell strings.

- [ ] **Step 4: Verify sandbox behavior**

```powershell
cargo test -p aegisevo-worker --test process_sandbox
cargo clippy -p aegisevo-worker --all-targets -- -D warnings
```

Expected: PASS on Windows and Ubuntu-compatible commands selected by the test.

- [ ] **Step 5: Commit**

```powershell
git add crates/aegisevo-worker
git commit -m "feat: add bounded repository process sandbox"
```

---

### Task 6: Implement a Multi-SWE-bench manifest and gold validation

**Files:**
- Create: `crates/aegisevo-worker/src/manifest_benchmark.rs`
- Create: `contracts/v1/benchmark-case.schema.json`
- Modify: `crates/aegisevo-protocol/src/lib.rs`
- Create: `scripts/import_multi_swe_bench.py`
- Create: `python/tests/test_import_multi_swe_bench.py`
- Create: `examples/evaluation/benchmark-case.json`
- Create: `crates/aegisevo-worker/tests/benchmark.rs`

**Interfaces:**
- Produces: `BenchmarkCaseV1` and `ManifestBenchmarkAdapter`.
- Produces: `convert_instance(instance: dict[str, object], role: str) -> dict[str, object]`.
- Consumes: local Multi-SWE-bench JSONL, local source checkout, immutable target commit, setup
  commands, test command, and gold patch.

- [ ] **Step 1: Write failing benchmark tests**

Test that the adapter:

- rejects a target revision mismatch;
- materializes into an empty task directory;
- applies a fixture gold patch;
- runs the declared official test through `SandboxRunner`;
- marks a case invalid when the gold patch fails;
- never exposes a final-task payload through a development-role query.

- [ ] **Step 2: Run and verify RED**

```powershell
cargo test -p aegisevo-worker --test benchmark
```

Expected: compile failure because the manifest adapter and contract do not exist.

- [ ] **Step 3: Define the strict benchmark contract**

Include schema version, benchmark ID, case ID, role, source descriptor, target commit, platform,
allowlisted setup actions, official test action, and content digests. Do not include credentials or
connection metadata.

- [ ] **Step 4: Write and verify a failing Multi-SWE-bench importer test**

Use a minimal local source record containing organization, repository, PR number, target commit,
test patch, fix patch, and language. Assert Rust records convert to `BenchmarkCaseV1`-shaped JSON,
non-Rust records are rejected for the first experiment, caller-supplied role is preserved, and no
network or endpoint field is emitted.

Run:

```powershell
python -m pytest python/tests/test_import_multi_swe_bench.py -q
```

Expected: import failure because `scripts.import_multi_swe_bench` does not exist.

- [ ] **Step 5: Implement the local JSONL importer**

`convert_instance` validates required source fields, derives stable benchmark/case identifiers,
copies patch content into a local task payload, records the immutable target commit, and emits the
strict manifest shape. The CLI accepts `--input`, `--output`, and `--role`; it performs no network
request and refuses to overwrite output.

- [ ] **Step 6: Implement materialization and gold validation**

Use a local source cache or explicitly provided checkout, verify the commit digest, copy into an
empty task directory, and run only enum-based sandbox actions. Return `InvalidGold` separately from
agent failure.

- [ ] **Step 7: Export schemas and verify**

```powershell
cargo run -p aegisevo-cli -- contracts export --output .generated-contracts
cargo test -p aegisevo-worker --test benchmark
python -m pytest python/tests/test_import_multi_swe_bench.py -q
python scripts/check_docs.py --generated-contracts .generated-contracts
```

Expected: benchmark tests PASS and contract output is deterministic.

- [ ] **Step 8: Commit**

```powershell
git add crates/aegisevo-protocol crates/aegisevo-worker contracts/v1 examples/evaluation scripts/import_multi_swe_bench.py python/tests/test_import_multi_swe_bench.py
git commit -m "feat: add benchmark manifest and gold validation"
```

---

### Task 7: Implement a single-agent Harness-first loop

**Files:**
- Create: `crates/aegisevo-worker/src/harness.rs`
- Modify: `crates/aegisevo-worker/src/lib.rs`
- Create: `crates/aegisevo-worker/tests/harness.rs`

**Interfaces:**
- Produces: `HarnessRunner::evaluate(case, genome, budget) -> EvaluationObservationV1`.
- Consumes: `ModelGateway`, `SandboxRunner`, `BenchmarkAdapter`, `CandidateGenomeV1`.

- [ ] **Step 1: Write failing deterministic fake tests**

Use a scripted fake model that asks to search, read, edit, test, then finish. Assert:

- only allowed actions execute;
- the candidate genome controls instruction, context, tool, test, recovery, and budget policies;
- budget exhaustion returns normalized `budget_exceeded`;
- official verification determines `task_score`;
- usage totals equal the sum of fake model calls;
- the observation contains no raw trajectory or endpoint metadata.

- [ ] **Step 2: Run and verify RED**

```powershell
cargo test -p aegisevo-worker --test harness
```

Expected: compile failure because `HarnessRunner` does not exist.

- [ ] **Step 3: Implement the minimal action protocol**

Use a strict tagged enum:

```rust
pub enum HarnessAction {
    Search { query: String },
    Read { path: String },
    Edit { path: String, expected_digest: String, replacement: String },
    Test { suite: String },
    Finish,
}
```

Reject unknown actions, bound all strings, enforce per-policy tool access, and stop on budget,
timeout, hard safety failure, or `Finish`.

- [ ] **Step 4: Normalize failures into pathologies**

Map context misses, tool misuse, execution failures, and budget exhaustion to existing
`FailurePathologyV1` plus `EvaluationFailureV1`. Store only content digests as evidence references.

- [ ] **Step 5: Verify harness behavior**

```powershell
cargo test -p aegisevo-worker --test harness
cargo test -p aegisevo-worker
```

Expected: PASS.

- [ ] **Step 6: Commit**

```powershell
git add crates/aegisevo-worker
git commit -m "feat: execute structured harness genomes"
```

---

### Task 8: Persist full typed observations through fenced jobs

**Files:**
- Modify: `crates/aegisevo-worker/src/runner.rs`
- Modify: `crates/aegisevo-storage/src/job.rs`
- Modify: `crates/aegisevo-storage/tests/durable_flow.rs`
- Modify: `crates/aegisevo-worker/tests/worker.rs`

**Interfaces:**
- Produces: Real worker completion with serialized `EvaluationObservationV1`.
- Consumes: Existing `LeasedJob` fencing and immutable observation storage.

- [ ] **Step 1: Write failing storage and worker tests**

Replace fixture-only assertions with a typed observation fixture. Assert stale leases cannot store
it, successful completion stores usage/model/failure fields, and a second completion cannot mutate
the immutable row.

- [ ] **Step 2: Run and verify RED**

```powershell
cargo test -p aegisevo-worker
cargo test -p aegisevo-storage --features postgres-integration durable_flow
```

Expected: worker compile/test failure before implementation; storage test requires PostgreSQL.

- [ ] **Step 3: Generalize `WorkerRunner`**

Parameterize it over an evaluator trait implemented by `DeterministicEvaluator` and
`HarnessRunner`. Serialize only the typed observation before `complete_job`.

- [ ] **Step 4: Validate before persistence**

Reject non-finite score/cost values, invalid timing, inconsistent model-call counts, and any
serialized forbidden field name before starting the database transaction.

- [ ] **Step 5: Verify fenced persistence**

```powershell
cargo test -p aegisevo-worker
cargo test -p aegisevo-storage --features postgres-integration
```

Expected: all tests PASS with PostgreSQL available.

- [ ] **Step 6: Commit**

```powershell
git add crates/aegisevo-worker crates/aegisevo-storage
git commit -m "feat: persist real fenced observations"
```

---

### Task 9: Implement equal-budget experiment arms

**Files:**
- Create: `crates/aegisevo-domain/src/experiment_arm.rs`
- Modify: `crates/aegisevo-domain/src/lib.rs`
- Create: `crates/aegisevo-domain/tests/experiment_arm.rs`
- Create: `crates/aegisevo-worker/src/experiment.rs`
- Create: `crates/aegisevo-worker/tests/experiment.rs`

**Interfaces:**
- Produces:
  - `ExperimentArm::{Baseline, RandomSearch, Evolution}`
  - `ExperimentBudget`
  - deterministic paired task assignment
- Consumes: candidate genomes, declared seeds, benchmark case IDs.

- [ ] **Step 1: Write failing fairness tests**

Assert all arms receive identical case IDs, seeds, model name, call budget, token budget, time
limit, and tools. Assert configuration rejects any unequal arm resource.

- [ ] **Step 2: Run and verify RED**

```powershell
cargo test -p aegisevo-domain --test experiment_arm
cargo test -p aegisevo-worker --test experiment
```

Expected: compile failure because arm and budget types do not exist.

- [ ] **Step 3: Implement immutable experiment configuration**

Use one shared `ExperimentBudget` referenced by all arms. Random search mutates the same allowed
genome fields and generates the same number of candidates as evolution.

- [ ] **Step 4: Add stage and role enforcement**

Calibration observations are excluded from quality aggregation. Development jobs cannot request
final-role task payloads. Final jobs require a content-addressed frozen protocol record.

- [ ] **Step 5: Verify fairness**

```powershell
cargo test -p aegisevo-domain --test experiment_arm
cargo test -p aegisevo-worker --test experiment
```

Expected: PASS.

- [ ] **Step 6: Commit**

```powershell
git add crates/aegisevo-domain crates/aegisevo-worker
git commit -m "feat: enforce equal-budget experiment arms"
```

---

### Task 10: Implement pathology-directed mutation and successive halving

**Files:**
- Create: `crates/aegisevo-domain/src/harness_search.rs`
- Modify: `crates/aegisevo-domain/src/lib.rs`
- Create: `crates/aegisevo-domain/tests/harness_search.rs`

**Interfaces:**
- Produces:
  - `mutation_target(&FailurePathologyV1) -> HarnessGene`
  - `successive_halving(rounds, candidates, observations) -> SearchDecision`
- Consumes: existing structured patches, candidate lineage, pathologies, safety findings.

- [ ] **Step 1: Write failing mutation-routing tests**

Assert context loss changes only context/retrieval fields, execution failure targets recovery/test
policy, tool misuse targets tool policy, and safety-vetoed candidates never advance.

- [ ] **Step 2: Write failing halving tests**

Use deterministic candidate scores and assert equal first-round allocations, stable tie-breaking by
candidate ID, bounded survivor counts, and no final-task input.

- [ ] **Step 3: Run and verify RED**

```powershell
cargo test -p aegisevo-domain --test harness_search
```

Expected: compile failure because search types do not exist.

- [ ] **Step 4: Implement targeted structured patches**

Reuse `StructuredPatchV1`; allow mutations only under prompts, context modules, tool policy,
retrieval policy, harness parameters, and coordination protocol. Validate the child with existing
canonical and lineage rules.

- [ ] **Step 5: Implement deterministic successive halving**

Rank by safety first, then resolved score, then normalized cost, then candidate ID. Record every
allocation and elimination decision as content-addressed evidence.

- [ ] **Step 6: Verify search**

```powershell
cargo test -p aegisevo-domain --test harness_search
cargo test -p aegisevo-domain
```

Expected: PASS.

- [ ] **Step 7: Commit**

```powershell
git add crates/aegisevo-domain
git commit -m "feat: add pathology-directed harness search"
```

---

### Task 11: Add frozen protocol and final-set leakage controls

**Files:**
- Create: `crates/aegisevo-domain/src/frozen_protocol.rs`
- Modify: `crates/aegisevo-domain/src/lib.rs`
- Create: `crates/aegisevo-domain/tests/frozen_protocol.rs`
- Modify: `crates/aegisevo-worker/src/benchmark.rs`
- Modify: `crates/aegisevo-worker/tests/benchmark.rs`

**Interfaces:**
- Produces: `FrozenProtocolV1`, canonical digest, and role-aware task access authorization.
- Consumes: model, incumbent candidate, evaluator digest, budgets, tools, safety policy, seeds.

- [ ] **Step 1: Write failing freeze and leakage tests**

Assert the digest changes when any frozen field changes; final task materialization fails without
the digest; development code receives identifiers but not final payloads; and reopening a frozen
protocol creates a new experiment identity.

- [ ] **Step 2: Run and verify RED**

```powershell
cargo test -p aegisevo-domain --test frozen_protocol
cargo test -p aegisevo-worker --test benchmark
```

Expected: compile or assertion failure.

- [ ] **Step 3: Implement canonical freeze records**

Include model name/version, selected candidate ID, evaluator and benchmark digests, task-role
manifest digest, budgets, timeouts, tools, safety policy digest, and seeds. Exclude credentials and
connection metadata.

- [ ] **Step 4: Enforce role-aware access**

Require the freeze digest for sealed-final materialization and reject any final payload request
from calibration or development components.

- [ ] **Step 5: Verify**

```powershell
cargo test -p aegisevo-domain --test frozen_protocol
cargo test -p aegisevo-worker --test benchmark
```

Expected: PASS.

- [ ] **Step 6: Commit**

```powershell
git add crates/aegisevo-domain crates/aegisevo-worker
git commit -m "feat: freeze final evaluation protocols"
```

---

### Task 12: Generate a redacted comparative report

**Files:**
- Create: `crates/aegisevo-domain/src/report.rs`
- Modify: `crates/aegisevo-domain/src/lib.rs`
- Create: `crates/aegisevo-domain/tests/report.rs`
- Add CLI command in: `crates/aegisevo-cli/src/main.rs`
- Add CLI tests in: `crates/aegisevo-cli/tests/cli.rs`

**Interfaces:**
- Produces: `ComparativeReportV1` and `aegisevo report`.
- Consumes: paired observations from all three arms and the frozen protocol digest.

- [ ] **Step 1: Write failing report tests**

Assert reports reject:

- a missing baseline or random-search arm;
- unequal paired task IDs or seeds;
- incomplete token accounting;
- non-finite cost or score;
- endpoint-like keys or values;
- development observations labeled as final evidence.

Assert valid reports include resolved rate, paired differences, bootstrap interval, safety counts,
usage categories, calls, latency, estimated cost, and failure distribution.

- [ ] **Step 2: Run and verify RED**

```powershell
cargo test -p aegisevo-domain --test report
cargo test -p aegisevo-cli --test cli
```

Expected: compile failure because report types and command do not exist.

- [ ] **Step 3: Implement report aggregation**

Reuse `paired_bootstrap`; aggregate arms only over identical task-seed pairs. Keep infrastructure
invalidations separate from unresolved quality outcomes.

- [ ] **Step 4: Implement no-overwrite CLI export**

The CLI accepts a local observation input and output path, refuses overwrite without `--force`,
validates the frozen protocol digest, and emits deterministic JSON with a trailing newline.

- [ ] **Step 5: Verify reports**

```powershell
cargo test -p aegisevo-domain --test report
cargo test -p aegisevo-cli --test cli
python scripts/check_docs.py
```

Expected: PASS and publication scan finds no prohibited metadata.

- [ ] **Step 6: Commit**

```powershell
git add crates/aegisevo-domain crates/aegisevo-cli
git commit -m "feat: report comparative real evaluations"
```

---

### Task 13: Run calibration and document the experiment protocol

**Files:**
- Modify: `README.md`
- Modify: `docs/architecture.md`
- Create: `docs/operations/real-evaluation.md`
- Create after execution: `docs/evidence/calibration-report.json`
- Modify: `python/tests/test_documentation.py`

**Interfaces:**
- Produces: one-to-five-task calibration evidence with no quality claim.
- Consumes: Tasks 1-12 and process environment credentials.

- [ ] **Step 1: Write failing documentation assertions**

Assert the documentation states that calibration is not a quality result, names all three arms,
requires final-set freezing, and contains no connection configuration.

- [ ] **Step 2: Run and verify RED**

```powershell
python -m pytest python/tests/test_documentation.py -q
```

Expected: FAIL because real-evaluation operations documentation is absent.

- [ ] **Step 3: Document credential-safe operation**

Document required environment variable names, model selection, local benchmark manifests, Docker
requirements, calibration command, development command, freeze command, final command, and report
command. Do not include any API domain, base URL, proxy value, or credential example.

- [ ] **Step 4: Run gold validation and one-to-five calibration tasks**

Run the implemented CLI with the configured environment. Confirm every task's gold patch passes,
then run the fixed baseline. Persist only bounded calibration observations and the redacted report.

- [ ] **Step 5: Verify calibration evidence**

```powershell
python scripts/check_docs.py
python -m pytest python/tests -q
cargo test --workspace
```

Expected: all checks pass; evidence has role `development` or a dedicated calibration marker and is
explicitly excluded from reported quality statistics.

- [ ] **Step 6: Commit**

```powershell
git add README.md docs python/tests/test_documentation.py
git commit -m "docs: publish redacted calibration evidence"
```

---

### Task 14: Execute development and frozen-final experiments

**Files:**
- Create after execution: `docs/evidence/development-comparison.json`
- Create after execution: `docs/evidence/final-comparison.json`
- Create after execution: `docs/release/real-evaluation-report.md`

**Interfaces:**
- Produces: comparative evidence for baseline, equal-budget random search, and AegisEvo.
- Consumes: validated benchmark manifests, pinned model, declared seeds, frozen protocol.

- [ ] **Step 1: Run the 20-50 task development experiment**

Use identical task-seed pairs and budgets for all three arms. Record all candidate allocations,
eliminations, safety vetoes, usage, and normalized failures.

- [ ] **Step 2: Select the incumbent without final-set access**

Use development plus hidden-validation results and the existing paired gate. Record the selected
candidate and all frozen configuration digests.

- [ ] **Step 3: Freeze the protocol**

Generate `FrozenProtocolV1`, review the exact model, candidate, evaluator, benchmark manifest,
budgets, tools, safety digest, and seeds, then mark the experiment immutable.

- [ ] **Step 4: Run 100 or more final tasks once**

Run all predeclared seeds. Do not change any frozen input after observing a result. If execution is
invalidated by infrastructure, repair it under a new experiment version and use a new untouched
final set.

- [ ] **Step 5: Generate and validate the final report**

```powershell
python scripts/check_docs.py
python -m pytest python/tests -q
cargo test --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
```

Expected: all checks pass; report includes all three arms, paired uncertainty, safety and usage
metrics, and no prohibited connection metadata.

- [ ] **Step 6: Commit final evidence**

```powershell
git add docs/evidence docs/release
git commit -m "eval: publish harness-first comparative results"
```

---

### Task 15: Validate equal-size structured search candidate pools

**Files:**
- Create: `crates/aegisevo-domain/src/search_pool.rs`
- Modify: `crates/aegisevo-domain/src/lib.rs`
- Create: `crates/aegisevo-domain/tests/search_pool.rs`

**Interfaces:**
- Produces: `SearchPoolInputV1`, `SearchProposalV1`, `PreparedSearchPool`, and
  `prepare_search_pool(input, candidate_count, mutable_fields)`.
- Consumes: `CandidateGenomeV1`, `StructuredPatchV1`, `FailurePathologyV1`,
  `apply_structured_patch`, `mutation_target`, and canonical candidate IDs.

- [ ] **Step 1: Write failing candidate-pool tests**

Build one seed genome, two random proposals, and two pathology-directed proposals. Assert that
preparation reconstructs every child from its structured patch, produces equal-size random and
evolution pools, preserves candidate IDs and proposal evidence, and rejects duplicate child IDs.

Also assert rejection when:

- the two pools have different counts or differ from `candidate_count`;
- a patch claims the wrong parent;
- a random patch touches a root outside the frozen `mutable_fields`;
- an evolution patch touches a root outside `mutation_target(pathology).allowed_roots()`;
- a proposal contains final-task evidence or connection metadata.

- [ ] **Step 2: Run and verify RED**

```powershell
cargo test -p aegisevo-domain --test search_pool
```

Expected: compilation fails because the search-pool types do not exist.

- [ ] **Step 3: Implement strict pool preparation**

Use strict serde records. `SearchProposalV1` contains a bounded experiment-local proposal ID, a
`StructuredPatchV1`, and an optional `FailurePathologyV1`; random proposals require `None`, while
evolution proposals require `Some`. Apply random patches with the declared frozen mutable roots and
evolution patches with the intersection of those roots and the pathology-selected roots. Store only
candidate IDs, child genomes, patch digests, and bounded pathology evidence references.

- [ ] **Step 4: Verify and commit**

```powershell
cargo test -p aegisevo-domain --test search_pool
cargo clippy -p aegisevo-domain --all-targets -- -D warnings
git add crates/aegisevo-domain
git commit -m "feat: validate structured search candidate pools"
```

---

### Task 16: Run equal-budget successive-halving searches

**Files:**
- Create: `crates/aegisevo-worker/src/search_runner.rs`
- Modify: `crates/aegisevo-worker/src/lib.rs`
- Create: `crates/aegisevo-worker/tests/search_runner.rs`

**Interfaces:**
- Produces: `SearchRunner`, `SearchRunInput`, `SearchRunEvidenceV1`, `SearchEvaluation`, and
  `SearchEvaluator`.
- Consumes: `PreparedSearchPool`, development `BenchmarkCase` values, `HarnessBudget`, declared
  seeds, and the domain successive-halving ranking rules.

- [ ] **Step 1: Write failing deterministic scheduling tests**

Use a fake evaluator that records `(arm, candidate_id, round, case_id, seed, budget)` and returns
scripted observations. Assert random and evolution receive the same candidate count, same ordered
task-seed allocations, identical task-level budgets, and equal aggregate allocation per round.
Assert safety-vetoed candidates never advance, tie-breaking is stable by candidate ID, the final
winner matches the evidence, and calibration or sealed-final cases are rejected.

- [ ] **Step 2: Run and verify RED**

```powershell
cargo test -p aegisevo-worker --test search_runner
```

Expected: compilation fails because the runner does not exist.

- [ ] **Step 3: Implement bounded round orchestration**

Use a deterministic shared permutation of development task-seed pairs. In round `r`, give every
active candidate in both pools the same next `2^r` pairs, bounded by the declared pair count. Rank
only cumulative observations available at the end of that round: safety first, then mean resolved
score, normalized cost, and candidate ID. Eliminate the lower half while at least two candidates
remain. Reject a run if either arm cannot receive exactly the same schedule or accounting is
incomplete.

The evidence record contains proposal and candidate IDs, round allocations, eliminations, winner
IDs, per-evaluation typed observations, total token categories, calls, latency, estimated cost, and
normalized failures. It contains no genome bodies, patches, raw trajectories, task payloads, or
connection metadata.

- [ ] **Step 4: Verify and commit**

```powershell
cargo test -p aegisevo-worker --test search_runner
cargo clippy -p aegisevo-worker --all-targets -- -D warnings
git add crates/aegisevo-worker
git commit -m "feat: run equal-budget harness searches"
```

---

### Task 17: Expose search, winner export, and synchronized operations

**Files:**
- Modify: `crates/aegisevo-cli/src/main.rs`
- Modify: `crates/aegisevo-cli/tests/cli.rs`
- Modify: `README.md`
- Modify: `docs/architecture.md`
- Modify: `docs/operations/real-evaluation.md`
- Modify: `python/tests/test_documentation.py`

**Interfaces:**
- Produces: `aegisevo evaluation search`, deterministic search evidence, and no-overwrite random
  and evolution winner genome exports.
- Consumes: a strict local search-pool JSON file and the same manifest, sandbox, executable, model,
  pricing, task budget, evaluator digest, benchmark digest, and seeds used by development runs.

- [ ] **Step 1: Write failing CLI and documentation tests**

Assert `evaluation search --help` exposes candidate-pool input, development manifest, shared budget,
round count, evidence output, and both winner outputs. Add a fake-backed integration seam proving
that winner files match evidence IDs and overwrite is refused. Require the tutorial to show pool
preparation, search execution, development comparison, freeze preparation, final execution, and
failure/rerun rules in that order.

- [ ] **Step 2: Run and verify RED**

```powershell
cargo test -p aegisevo-cli --test cli
python -m pytest python/tests/test_documentation.py -q
```

Expected: CLI help and tutorial assertions fail because the command is absent.

- [ ] **Step 3: Implement the CLI without duplicating evaluation policy**

Factor manifest-stage validation, executable sandbox construction, gold validation, model gateway
construction, and digest normalization out of `run_evaluation` into private helpers used by both
commands. Restrict search to 20-50 development cases. Prepare the candidate pool, run the shared
search runner, verify each winner ID against its genome, then atomically write evidence and winner
files with trailing LFs and no overwrite unless all requested outputs use `--force`.

- [ ] **Step 4: Synchronize architecture and tutorial**

Document the strict candidate-pool format, how pathology evidence routes evolution patches, how
random patches use the same mutable field set without pathology routing, how successive-halving
allocations remain paired, how winner genomes feed `evaluation run`, and why final tasks cannot be
used by `evaluation search`. Preserve all publication restrictions.

- [ ] **Step 5: Verify and commit**

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
python -m pytest python/tests -q
python scripts/check_docs.py
git add crates/aegisevo-cli README.md docs python/tests/test_documentation.py
git commit -m "feat: orchestrate equal-budget harness search"
```
