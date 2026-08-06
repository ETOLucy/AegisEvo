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
| Official subset candidate changes only one allowed RepoAegis runtime knob | frozen baseline generation config plus `finalize_swebench_candidate.py`; RepoAegis validates the config digest before generation | protocol finalization tests + RepoAegis CLI tests | candidate intentionally remains pending until development evidence exists | **Proven bounded subset contract**; the broader genome-to-runtime mapping is still outside this experiment |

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
| `candidate_count` equals candidates actually generated and run | committed strict proposal pools, search scheduler, and CLI integration | search-pool, search-runner, and CLI tests | deterministic fixture run only | **Proven accounting contract**; no live-model search result is claimed |
| Random search generates equal-budget random mutations | equal-budget search scheduler and deterministic proposal pool (commits ba3efe7..c0a59a9) | search-pool, harness-search, search-runner tests | container-run tests (2026-08-05) | **Proven** deterministic generator and lineage evidence |
| Evolution routes mutations from observed pathologies | `harness_search::mutation_target` routes FailurePathologyV1 to allowed genome roots (4ec7dcc) | harness_search tests (13) | container-run tests (2026-08-05) | **Proven** routing; real RepoAegis failures still external |
| Successive halving allocates paired tasks and records eliminations | `harness_search::successive_halving` with equal first-round allocation and stable tie-breaking (4ec7dcc) | harness_search tests | container-run tests (2026-08-05) | **Proven** scheduling; real RepoAegis evaluation wiring still external |
| Baseline qualification runs before every formal search | `BaselineQualificationV1` gates gold validation, genome, and budget checks; `evaluation baseline-qualify` collects gold failures instead of aborting and writes a deterministic `qualified` record | domain tests (6) + CLI tests (2) | container-run `cargo test` 2026-08-06 | **Proven** contract; real gold patches remain external |

## Statistics, Reports, and Promotion

| Claim | Implementation | Automated test | Runtime evidence | Status / gap |
|---|---|---|---|---|
| Resolved means explicit official verifier pass | `ReportObservationV1.official_verifier_passed` gates `resolved_rate` and `unresolved_count`; ambiguity is rejected (pass requires positive score and no failure class); CLI conversion requires an explicit `official` verifier result | domain report tests (4 new) + CLI tests | container-run `cargo test --workspace` 2026-08-06 | **Proven** contract; real benchmark scores remain external |
| Official subset thresholds are predeclared | `compare_swebench_subset.py` binds +3 resolved, no safety regression, no infrastructure increase, and <=1.2x cost/resolved | paired subset comparison tests | no paid result yet | **Proven subset gate contract**; the generic evolution report retains separate thresholds |
| Promotion binds report and approval evidence | `EvidenceChainV1`, promotion state machine, and subset gate decision | domain, storage, CLI, and subset tests | fixture/local durable flow | **Proven evidence-binding contract**; real candidate promotion awaits official reports and human approval |
| Reports include official resolution, pairing, safety, usage, latency, cost, infrastructure invalidations, and failures | official importer plus generic and subset comparison reports | importer, report, and subset tests | deterministic fixtures only | **Proven report contracts**; no real quality result is claimed |

## Real Evaluation and Release Evidence

| Claim | Implementation | Automated test | Runtime evidence | Status / gap |
|---|---|---|---|---|
| Calibration runs two genuine Verified tasks | committed `evaluation/swebench/protocol.json` freezes IDs, model alias, rates, and hard limit | deterministic protocol tests | source checkouts cached; model credentials are absent and API spend is CNY 0 | **Blocked on model credentials**, not reported as a result |
| Development uses 10 unique tasks, disjoint from frozen evaluation | repository-stratified protocol and sanitized Agent task export | protocol and leakage tests | task IDs frozen; no paid generation yet | **Partial**; generation wiring exists in RepoAegis, outcomes pending |
| Hidden validation selects the incumbent without final leakage | committed `evaluation run --stage hidden-validation` role separation and frozen authorization | CLI, role, and documentation tests | deterministic/local evidence only | **Proven control boundary**; the low-cost SWE-bench protocol uses development plus one frozen comparison instead of a separate paid hidden fold |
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

AegisEvo `v0.1` is complete at the local evaluation/governance boundary when immutable experiment
identity, official-report authority, paired comparison, safety/cost gates, evidence binding, and
human approval transitions pass. A paid benchmark result is a separate empirical claim: until it is
run, the project may claim evaluation readiness and deterministic platform evidence, but not real
model-quality improvement. Production scheduling, multi-region availability, and live release
automation remain explicit non-goals.
