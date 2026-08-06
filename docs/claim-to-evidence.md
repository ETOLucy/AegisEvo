# Claim-to-Evidence Matrix

This matrix is the authoritative delivery ledger for AegisEvo and its RepoAegis integration. Unit
tests and deterministic fixtures prove only the stated contracts; they do not prove real agent
improvement or a complete governed promotion.

Status meanings are **Proven**, **Partial**, **Missing**, and **Fixture only**. Uncommitted work is
never treated as proven release evidence.

The initial joint audit was performed on 2026-08-05 from branch
`feat/harness-first-real-evaluation` at commit `e8e78b8`, with a protected dirty worktree containing
search CLI, hidden-validation, and documentation changes.

## Evolution Kernel and Durable Control Plane

| Claim | Implementation | Automated test | Runtime evidence | Status / gap |
|---|---|---|---|---|
| Candidate identity and structured mutation are canonical and allowlisted | `aegisevo-domain` canonical/genome/patch modules | canonical and patch tests | deterministic demo | **Proven** contract |
| Lineage, archive, safety veto, statistics, and promotion state machines exist | domain lineage/archive/statistics/promotion modules | focused domain tests | deterministic demo | **Proven** pure-domain contracts; **Fixture only** as improvement evidence |
| PostgreSQL persistence, tenancy, fencing, receipts, audit, and outbox exist | storage/control/API crates and migrations | portable plus feature-gated integration tests | **Proven** 2026-08-05: fresh PostgreSQL 17 integration (durable_flow, migrations, promotion_flow, api_flow) plus `aegisevo durable-demo` evidence | **Proven** contract |
| Search, report, gate, and durable promotion use one content-addressed evidence set | `EvidenceChainV1` + `evaluation evidence-chain` bind canonical digests of search evidence, report, gate decision, and promotion record into one chain record | domain tests (5) + CLI tests (2) | container-run `cargo test` 2026-08-06 | **Proven** binding contract; end-to-end live promotion remains external |

## RepoAegis Target Boundary

| Claim | Implementation | Automated test | Runtime evidence | Status / gap |
|---|---|---|---|---|
| AegisEvo evaluates immutable RepoAegis target packs | `TargetPackV2` imports `repoaegis-target-pack/v2` and recomputes the content-addressed digest; RepoAegis exports it via `target_pack.build_target_pack` | domain `tests/target_pack.rs` (6 tests) + RepoAegis `test_target_pack.py` (4 tests) + cross-language digest check | container-run Rust tests; Python-generated pack parsed and verified in Rust | **Verified** import/export and digest verification |
| Harness invokes the real pinned RepoAegis runtime | `RepoAegisHarnessRunner` drives the real RepoAegis API through `RepoAegisAdapter` (create task, poll, approve, collect result) instead of a second action loop | `tests/repoaegis_harness.rs` (2 tests) + `tests/repoaegis_adapter.rs` (contract test) | live joint demo drove a real RepoAegis task to runtime `completed` | **Verified runtime adapter boundary**; the historical runtime-to-resolution and full-score mapping was invalidated |
| RepoAegis source is not copied or read from mutable main | source is not vendored | publication checks | none | **Partial**; immutable pack/runtime checkout contract still absent |
| Candidate mapping covers only allowed RepoAegis runtime knobs | candidate genome has broad fields | schema tests | none | **Missing** target-pack candidate mapping validation |

## Isolation and Evaluation Runtime

| Claim | Implementation | Automated test | Runtime evidence | Status / gap |
|---|---|---|---|---|
| Live evaluation is container isolated | `ProcessSandbox` and `RepositorySandbox` execute host processes | sandbox tests | container-run focused tests (2026-08-05) | **Partial**; digest image, non-root, read-only root, offline, cap-drop, resource limits still need a real nested sandbox run via RepoAegis |
| Official benchmark oracle decides correctness | official SWE-bench structured reports are imported by `scripts/import_swebench_report.py`; runtime completion cannot set score | Python importer and comparison tests | official harness package pinned locally; paid predictions and reports pending | **Partial**; authority boundary is proven, real verdicts are not yet available |
| Final payload is inaccessible before frozen authorization | frozen protocol, role checks, and authorization-order regression | frozen/CLI tests | focused local evidence | **Proven** at current adapter boundary |
| Timeout covers materialization, model, tools, and verification | Harness wraps the full evaluation future | timeout tests | focused local evidence | **Proven** for current Harness; must be retained by RepoAegis adapter |
| Published evidence excludes credentials and connection metadata | typed observations, redaction, publication scanners | Rust/Python privacy tests | documentation checks | **Proven** contract, pending final evidence scan |

## Search and Candidate Accounting

| Claim | Implementation | Automated test | Runtime evidence | Status / gap |
|---|---|---|---|---|
| `candidate_count` equals candidates actually generated and run | strict supplied proposal pools and search scheduler exist; CLI integration is uncommitted | search-pool and search-runner tests | no real run | **Partial**; generation is not implemented and uncommitted CLI is not release evidence |
| Random search generates equal-budget random mutations | equal-budget search scheduler and deterministic proposal pool (commits ba3efe7..c0a59a9) | search-pool, harness-search, search-runner tests | container-run tests (2026-08-05) | **Proven** deterministic generator and lineage evidence |
| Evolution routes mutations from observed pathologies | `harness_search::mutation_target` routes FailurePathologyV1 to allowed genome roots (4ec7dcc) | harness_search tests (13) | container-run tests (2026-08-05) | **Proven** routing; real RepoAegis failures still external |
| Successive halving allocates paired tasks and records eliminations | `harness_search::successive_halving` with equal first-round allocation and stable tie-breaking (4ec7dcc) | harness_search tests | container-run tests (2026-08-05) | **Proven** scheduling; real RepoAegis evaluation wiring still external |
| Baseline qualification runs before every formal search | `BaselineQualificationV1` gates gold validation, genome, and budget checks; `evaluation baseline-qualify` collects gold failures instead of aborting and writes a deterministic `qualified` record | domain tests (6) + CLI tests (2) | container-run `cargo test` 2026-08-06 | **Proven** contract; real gold patches remain external |

## Statistics, Reports, and Promotion

| Claim | Implementation | Automated test | Runtime evidence | Status / gap |
|---|---|---|---|---|
| Resolved means explicit official verifier pass | `ReportObservationV1.official_verifier_passed` gates `resolved_rate` and `unresolved_count`; ambiguity is rejected (pass requires positive score and no failure class); CLI conversion requires an explicit `official` verifier result | domain report tests (4 new) + CLI tests | container-run `cargo test --workspace` 2026-08-06 | **Proven** contract; real benchmark scores remain external |
| Minimum effect and absolute quality/cost/latency/infrastructure thresholds are predeclared | pairwise config supports minimum effect; report hardcodes `0.0` | statistics tests | fixture | **Missing** protocol-bound threshold record |
| Promotion requires absolute quality, zero safety regression, baseline significance, random support, pairing, no drift, and approval | promotion checks gate and approval references | domain/storage tests | fixture/local durable flow | **Missing** combined release gate and evidence binding |
| Reports include paired uncertainty, safety, usage, latency, cost, infrastructure invalidations, and failures | comparative report aggregates most fields | report tests | no real report | **Partial**; resolved and threshold semantics need repair |

## Real Evaluation and Release Evidence

| Claim | Implementation | Automated test | Runtime evidence | Status / gap |
|---|---|---|---|---|
| Calibration runs two genuine Verified tasks | committed `evaluation/swebench/protocol.json` freezes IDs, model alias, rates, and hard limit | deterministic protocol tests | source checkouts cached; model credentials are absent and API spend is CNY 0 | **Blocked on model credentials**, not reported as a result |
| Development uses 10 unique tasks, disjoint from frozen evaluation | repository-stratified protocol and sanitized Agent task export | protocol and leakage tests | task IDs frozen; no paid generation yet | **Partial**; generation wiring exists in RepoAegis, outcomes pending |
| Hidden validation selects the incumbent without final leakage | hidden-validation CLI work is currently uncommitted | help/documentation tests in progress | none | **Partial / uncommitted** |
| Frozen final uses 30 untouched Verified tasks, with a cost-triggered floor of 20 | protocol digest `sha256:575bbe...fd841` freezes 30 IDs before paid calls; comparison counts the exact denominator | protocol, importer, and subset-comparison tests | no frozen outcome exists yet | **Partial**; intentionally a directional fixed-subset result, not a leaderboard score or significance claim |
| Deterministic fixture is clearly separated from quality evidence | README labels fixture limitations | documentation tests | committed fixture report | **Proven** documentation boundary |

## Repository Identity and Release

| Claim | Implementation | Automated test | Runtime evidence | Status / gap |
|---|---|---|---|---|
| README is a complete, accurate open-source entry point and links RepoAegis | README.md + README.zh-CN.md with logo, CI/Rust/License badges, joint governance flow, and version compatibility matrix | documentation checks + relative-link checks | published README pair | **Verified** documentation boundary |
| Badges have current public data sources | CI (`ETOLucy/AegisEvo` workflow), Rust 1.97, and Apache-2.0 badges point to real sources; no fabricated quality badge; release badge absent | link checks | public CI source exists | **Partial** until release preparation |
| Local SemVer, changelog, annotated tag proposal, release notes, and compatibility matrix are ready | package is `0.1.0`; no final release bundle | none | none | **Missing** |
| Remote metadata, tags, and Release are updated | intentionally not authorized unattended | none | none | **Blocked by user approval after local proposal** |

Data strategy, required inventory, and pollution limits are recorded in
[docs/operations/benchmark-data.md](operations/benchmark-data.md).

## Completion Rule

AegisEvo is not interview-ready until reasonable **Partial** and **Missing** items have code, tests,
and runtime evidence, and the joint flow proves it evolves pinned RepoAegis rather than a private
agent implementation. Missing benchmark data may block real scores, but it does not excuse missing
runtime, isolation, baseline, statistics, promotion, documentation, or local release work.
