<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/aegisevo-mark-reversed.svg">
    <img src="docs/aegisevo-mark.svg" width="112" alt="AegisEvo paired-wing seed mark">
  </picture>
</p>

<h1 align="center">AegisEvo</h1>

<p align="center">
  <a href="https://github.com/ETOLucy/AegisEvo/actions/workflows/ci.yml"><img src="https://github.com/ETOLucy/AegisEvo/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/rust-1.97-245dcc.svg" alt="Rust 1.97"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-177245.svg" alt="License: Apache-2.0"></a>
</p>

<p align="center">
  Governed agent evolution and evaluation through sandboxed, benchmark-gated search.
</p>

## Phase 1B

The current release combines the deterministic evolution kernel with a durable local control
plane. It adds PostgreSQL persistence, a strict Axum API, tenant and role enforcement, idempotent
commands, fenced local workers, immutable facts, a transactional outbox, and bounded telemetry.
The kernel provides
content-addressed candidate genomes, schema-limited mutation and crossover, an immutable lineage
DAG, a gated semantic quality-diversity archive, paired statistical comparison, and governed
promotion transitions.

The committed fixture evaluates **12 candidates** across **8 cases**, populates
**4 pathology niches**, rejects one high-scoring unsafe candidate, and records a statistically gated
challenger-to-canary-to-active-to-rollback lifecycle. These are deterministic fixture results.
Phase 1B does not measure model-quality improvement, call a live model, evolve evaluator
populations, modify model weights, or claim production readiness.

The current branch also contains a provider-neutral live-model gateway, a structured single-agent
harness, official SWE-bench report import, equal-budget experiment arms, frozen-final access
controls, and deterministic comparative reporting. Eight SWE-bench Verified tasks were frozen
before evaluation and kept out of development. RepoAegis generated 4 predictions; the official
SWE-bench 4.1.0 Docker harness resolved 3 of them. Generation failures remain in the denominator,
so the strict result is **3/8 (37.5%)**. The formal holdout recorded 387,775 model tokens: 179,328
cache-hit input, 184,636 cache-miss input, and 23,811 output. This small fixed subset supports neither statistical-significance nor
> **Benchmark status (2026-02)**: OpenAI deprecated SWE-bench Verified after an audit found
defective test cases (59.4% of a reviewed subset) and training-data contamination, and recommends
SWE-bench Pro. The 3/8 result above is retained as a historical, methodologically honest record
(frozen protocol, official harness, failures in the denominator), not as a current capability
claim. Authoritative evaluation is migrating to SWE-bench Pro with explicit contamination
self-checks and a disjoint frozen holdout.

automatic-promotion claims. See the [fixed-subset protocol](evaluation/swebench/README.md), the
[redacted result](docs/evidence/swebench/holdout-v2-summary.json), and the
[larger three-arm evaluation tutorial](docs/operations/real-evaluation.md).

## Run The Demo

The original fixture needs Rust 1.97.1 and Cargo. The durable flow additionally needs PostgreSQL
17; see [the local operations guide](docs/operations/phase-1b-local.md).

```powershell
cargo run -p aegisevo-cli -- demo --seed 17 --output demo.json
```

The command refuses to overwrite an existing file unless `--force` is supplied. Generate the
versioned JSON contracts with:

```powershell
cargo run -p aegisevo-cli -- contracts export --output generated-contracts
```

## Architecture

![AegisEvo durable control plane](docs/diagrams/aegisevo-control-plane.png)

Phase 1A separates the Rust decision kernel from the Python evaluator contract:

- `aegisevo-domain` owns candidate identity, structured patches, lineage, archive admission,
  statistics, promotion, and the deterministic experiment.
- `aegisevo-protocol` exports strict JSON Schemas for cross-language contracts.
- `aegisevo-cli` exposes the credential-free demo, contract export, and local report commands.
- `aegisevo-control` owns identities, commands, authorization, and telemetry policy.
- `aegisevo-storage` owns PostgreSQL migrations and tenant-scoped durable transactions.
- `aegisevo-api` owns HTTP authentication, limits, typed problems, and route adaptation.
- `aegisevo-worker` owns deterministic fixture evaluation and the bounded live harness under
  fenced leases.
- `aegisevo_evaluator` validates the same wire contract with strict Pydantic models.

See [the architecture guide](docs/architecture.md) for ownership boundaries, data flow, and
explicitly unimplemented components. The separate
[promotion-governance diagram](docs/diagrams/aegisevo-promotion-governance.png) traces the
evidence, safety, budget, approval, canary, active, and rollback gates. Editable sources are
checked in for both the [control-plane](docs/diagrams/aegisevo-control-plane.excalidraw) and
[promotion](docs/diagrams/aegisevo-promotion-governance.excalidraw) views.

## Reproducibility Evidence

> **Direction endorsed by independent research**: Russo (2026),
> *Govern the Repository, Not the Agent* (arXiv:2606.28235) — repository-level governance,
> not per-agent evaluation.

The canonical report is committed at
[docs/evidence/phase-1a-demo.json](docs/evidence/phase-1a-demo.json).

| Property | Evidence |
| --- | --- |
| Seed | `17` |
| Candidates | `12` |
| Development cases | `8` |
| Pathology niches | `4` |
| Bootstrap resamples | `10,000` |
| Report SHA-256 | `C380D398B435B123E83AD0CC6B9DF0A85B2A9A924040DB0E4E93D9E42901C7BD` |

The CLI integration test regenerates the report twice in an empty environment and compares it
byte-for-byte with the committed artifact. Rust and Python fixtures also assert the same canonical
candidate digest.

### Pairwise gate decomposition

`PairwiseDecision` separates the two orthogonal gates that used to share one boolean:
`statistically_significant` (95% CI lower bound above the minimum effect) and
`safety_gate_passed` (no hard safety veto). `passed` is only true when both hold, so a
promotion can distinguish "rejected for safety" from "rejected for insufficient evidence".
Each decision also reports `sample_size`, `ci_width`, and a `warnings` list (small-sample
warning below n=30; BCa correction is a tracked TODO).

## Development

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python -m ruff check python scripts
python -m mypy python/aegisevo_evaluator scripts/check_docs.py
python -m pytest python/tests -q
python scripts/check_docs.py
```

CI runs portable gates on Ubuntu and Windows and PostgreSQL integration gates on Ubuntu. The
repository does not contain hidden or sealed test payloads.

## Roadmap

- **Phase 1C:** Temporal and Ray adapters, sealed-test mounting, durable experiment reports,
  operations views, and deployment hardening.
- **Phase 2:** skill, context, coordination-protocol, and fixed-epoch evaluator-challenger
  evolution.
- **Phase 3:** optional Agentic RL, model-weight adapters, GPU scheduling, and transfer studies.

These roadmap items are not implemented in Phase 1B.

## Joint Governance Flow With RepoAegis

AegisEvo and RepoAegis form one governed pipeline. RepoAegis is the repository-maintenance control
plane; AegisEvo is its search, evaluation, and promotion platform. AegisEvo never maintains a second
coding agent; it drives the pinned RepoAegis runtime through a versioned, content-addressed target
pack.

![AegisEvo evidence and promotion governance](docs/diagrams/aegisevo-promotion-governance.png)

- **RepoAegis** executes real repository tasks: materialize the pinned commit -> plan -> approve ->
  patch -> container verification -> review -> commit/push -> draft PR.
- **Target pack** freezes the RepoAegis commit, runtime source, images, and policy digests
  (`repoaegis-target-pack/v2`). The separate SWE-bench protocol binds task IDs, model,
  orchestration metadata, and token-accounting policy.
- **AegisEvo** consumes the target pack through the versioned `repoaegis-http-v1` adapter, runs
  equal-budget baseline / random / evolution search, and reports resolution, safety, usage, and
  latency evidence (`evaluation-observation/v1`).
- **Controlled promotion** requires absolute quality, statistical significance, zero safety
  regression, budget compliance, and human approval. A new RepoAegis release creates a new target
  pack instead of overwriting the previous one. The current interview-scale subset does not invoke
  this promotion gate; it reports directional evidence only.

### Version Compatibility

| RepoAegis | Target pack | AegisEvo | Contract |
|---|---|---|---|
| `978d24e` (evaluated revision) | `repoaegis-target-pack/v2` (`repoaegis-v2`) | `ed1f445` (evaluated revision) | `repoaegis-http-v1` adapter + `evaluation-observation/v1` |

Cross-language digest checks and the live joint demo verify runtime compatibility: AegisEvo drives
a real RepoAegis task to `completed`. That historical demo did not prove task resolution; only an
official verifier report may establish `resolved`. See
[RepoAegis](https://github.com/ETOLucy/RepoAegis) for the control plane.

## Security And License

Candidate patches are allowlisted, unsafe evidence is a hard veto, promotion requires statistical
and approval gates, and the demo runs without credentials or target-repository writes. RepoAegis is
an external pinned target descriptor; its source, private documentation, and brand assets are not
copied into this repository.

See the [threat model](docs/threat-model.md) for residual risks and gate evidence.

Licensed under the [Apache License 2.0](LICENSE).
