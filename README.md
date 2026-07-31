# AegisEvo

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/brand/aegisevo-lockup-dark.svg">
  <img src="docs/brand/aegisevo-lockup.svg" width="560" alt="AegisEvo paired-wing seed logo and wordmark">
</picture>

**AegisEvo: A Governed Co-Evolution Platform for Agent Harnesses, Skills, and Evaluators**

A governed platform for evolving agent harnesses, skills, code, and evaluators through sandboxed, benchmark-gated search.

## Phase 1A

The current release is a deterministic, credential-free evolution kernel. It provides
content-addressed candidate genomes, schema-limited mutation and crossover, an immutable lineage
DAG, a gated semantic quality-diversity archive, paired statistical comparison, and governed
promotion transitions.

The committed fixture evaluates **12 candidates** across **8 cases**, populates
**4 pathology niches**, rejects one high-scoring unsafe candidate, and records a statistically gated
challenger-to-canary-to-active-to-rollback lifecycle. These are deterministic fixture results.
Phase 1A does not measure model-quality improvement, call a live model, evolve evaluator
populations, or modify model weights.

## Run The Demo

Prerequisites are Rust 1.97.1 and Cargo. No API key, external model, database, network, or GPU is required.

```powershell
cargo run -p aegisevo-cli -- demo --seed 17 --output demo.json
```

The command refuses to overwrite an existing file unless `--force` is supplied. Generate the
versioned JSON contracts with:

```powershell
cargo run -p aegisevo-cli -- contracts export --output generated-contracts
```

## Architecture

Phase 1A separates the Rust decision kernel from the Python evaluator contract:

- `aegisevo-domain` owns candidate identity, structured patches, lineage, archive admission,
  statistics, promotion, and the deterministic experiment.
- `aegisevo-protocol` exports strict JSON Schemas for cross-language contracts.
- `aegisevo-cli` exposes the credential-free demo and contract export commands.
- `aegisevo_evaluator` validates the same wire contract with strict Pydantic models.

See [the architecture guide](docs/architecture.md) for ownership boundaries, data flow, and
explicitly unimplemented components.

## Reproducibility Evidence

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

CI runs the same credential-free gates on Ubuntu and Windows. The repository does not contain
hidden or sealed test payloads.

## Roadmap

- **Phase 1B:** PostgreSQL persistence, an Axum control plane, transactional provenance,
  idempotent commands, fenced local workers, an outbox, and OpenTelemetry.
- **Phase 1C:** Temporal and Ray adapters, sealed-test mounting, durable experiment reports,
  operations views, and deployment hardening.
- **Phase 2:** skill, context, coordination-protocol, and fixed-epoch evaluator-challenger
  evolution.
- **Phase 3:** optional Agentic RL, model-weight adapters, GPU scheduling, and transfer studies.

These roadmap items are not implemented in Phase 1A.

## Research Status

Research claims and adoption decisions are recorded in the
[research evidence ledger](docs/research/2026-07-31-agent-evolution-foundations.md). It
distinguishes author-reported conference status from early arXiv preprints; the July 2026 papers
are not presented as peer-reviewed results.

## Security And License

Candidate patches are allowlisted, unsafe evidence is a hard veto, promotion requires statistical
and approval gates, and the demo runs without credentials or target-repository writes. RepoAegis is
an external pinned target descriptor; its source, private documentation, and brand assets are not
copied into this repository.

See the [Phase 1A threat model](docs/threat-model.md) and
[release report](docs/phase-1a-release-report.md) for residual risks and gate evidence.

Licensed under the [Apache License 2.0](LICENSE).
