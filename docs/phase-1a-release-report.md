# AegisEvo Phase 1A Release Report

Date: 2026-07-31

## Decision

**Conditional local release candidate.** The deterministic implementation, tests, schemas,
documentation, Rust dependency audit, and publication scanner pass locally. Remote publication is
not claimed complete until the GitHub Actions matrix succeeds and the Python vulnerability service
query is authorized or runs in CI.

## Reviewed Revision

- Branch: `feature/phase-1a-evolution-kernel`
- Reviewed base: `785b33ce1bd4442536e0fd04159b4eb8a8e31b06`
- Rust toolchain: `rustc 1.97.1`, `cargo 1.97.1`
- Python: `3.12.10`

The security-report commit is identified by Git history rather than embedded in its own content.

## Delivered Scope

- Content-addressed candidate genomes and strict cross-language contracts.
- Structured mutation/crossover validation with decoded path allowlists.
- Append-only candidate lineage and pathology-indexed Pareto archive.
- Deterministic paired bootstrap, Holm correction, and hard safety veto.
- Governed challenger, canary, active, and rollback transitions.
- Credential-free CLI demo and byte-stable evidence/schema export.
- Documentation consistency, publication safety, and Ubuntu/Windows CI definitions.

RepoAegis is only the pinned external target descriptor at commit
`10ffe7fe640e798a34b4d94f71063b1ca748f2e7`; its source, private files, and brand assets are not
included.

## Verification Evidence

| Gate | Result |
| --- | --- |
| Rust tests | 61 Rust tests passed, 0 failed |
| Python tests | 24 Python tests passed, 0 failed |
| Rust formatting | `cargo fmt --all -- --check` passed |
| Rust lint | Clippy workspace/all-targets with warnings denied passed |
| Python lint | Ruff passed |
| Python types | strict mypy passed |
| Contract regeneration | two generated schemas matched committed files byte-for-byte |
| Documentation | metrics, workspace members, relative links, and generated contracts passed |
| Publication scan | tracked and non-ignored tree returned zero findings |
| Demo reproducibility | two seed-17 reports were byte-identical |

Canonical demo evidence:

- 12 candidates;
- 8 development cases;
- 4 `WHERE x WHY` pathology niches;
- 1 high-scoring safety-vetoed candidate;
- 10,000 paired-bootstrap resamples;
- active and rollback transitions gated by a content-addressed passing decision;
- SHA-256:
  `C380D398B435B123E83AD0CC6B9DF0A85B2A9A924040DB0E4E93D9E42901C7BD`.

## Dependency Audits

### Rust

`cargo-audit 0.22.2` loaded 1,174 RustSec advisories and scanned 92 Cargo.lock dependencies. It
reported no vulnerability finding. A second `--no-fetch` scan completed from the cached advisory
database; it warned that offline crates.io version lookup was unavailable but exited successfully
after scanning the lockfile.

### Python

`pip-audit 2.10.1` is installed in the ignored project virtual environment. The vulnerability query
was **not executed** locally because the execution policy rejected sending local project dependency
metadata to an external vulnerability service. No bypass was attempted. The pinned audit runs in
the repository CI dependency-audit job when external access is authorized there.

## Security Review

The repository-grounded [threat model](threat-model.md) identifies no current remote attack surface.
The two highest current residual risks are accidental publication (TM-005) and CI/dependency
compromise (TM-006). Current controls include:

- deny-unknown-field Rust contracts and strict/frozen Python models;
- decoded JSON Pointer allowlists and bounded patch inputs;
- immutable lineage and evaluator/target drift checks;
- hard safety veto plus pairwise and approval-gated promotion;
- default no-overwrite CLI output;
- tracked/non-ignored publication scanning without secret-value output;
- locked Rust dependencies and pinned audit tool versions.

Before Phase 1B, the threat model must be updated for authentication, authorization, multi-tenancy,
PostgreSQL, fenced evaluator workers, the outbox, telemetry, and network egress. Target-pack mounts,
Temporal, Ray, and executable candidate isolation remain later review triggers.

## Known Limitations

- The experiment is a deterministic fixture and does not measure live-model quality improvement.
- There is no API, database, durable workflow, multi-tenant boundary, Ray worker, or target adapter.
- Hidden-validation and sealed-final are protocol roles only; no payload is committed or evaluated.
- Candidate-supplied native code is not executed, so sandbox escape resistance is not demonstrated.
- The CI workflow is defined but has not been observed on the remote repository in this release.
- Official GitHub actions use major-version tags rather than commit-SHA pins.
- Python vulnerability-service results remain pending as documented above.

## Publication Checklist

- [x] RepoAegis and AegisEvo content remain isolated.
- [x] No credential, private user path, persistent proxy, hidden case, or sealed case finding.
- [x] Tracked and non-ignored files are bounded and reviewed.
- [x] README metrics are generated from committed evidence.
- [x] Commit message scope and staged file list reviewed locally.
- [ ] Remote CI run observed as successful.
- [ ] Python vulnerability query completed in an authorized environment.
