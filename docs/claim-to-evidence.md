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
| RepoAegis source is not copied or read from mutable main | source is not vendored; `TargetPackV2` and `RepoAegisAdapter` bind an immutable pack and pinned runtime contract | publication, target-pack, and adapter tests | cross-language digest verification plus live runtime adapter evidence | **Verified boundary**; production remote availability is not claimed |
| Official subset candidate changes only one allowed RepoAegis runtime knob | frozen baseline generation config plus `finalize_swebench_candidate.py`; RepoAegis validates the config digest before generation | protocol finalization tests + RepoAegis CLI tests | candidate intentionally remains pending until development evidence exists | **Proven bounded subset contract**; the broader genome-to-runtime mapping is still outside this experiment |

## Isolation and Evaluation Runtime

| Claim | Implementation | Automated test | Runtime evidence | Status / gap |
|---|---|---|---|---|
| Live evaluation is container isolated | `ProcessSandbox` and `RepositorySandbox` execute host processes | sandbox tests | container-run focused tests (2026-08-05) | **Partial**; digest image, non-root, read-only root, offline, cap-drop, resource limits still need a real nested sandbox run via RepoAegis |
| Official benchmark oracle decides correctness | official SWE-bench structured reports are imported by `scripts/import_swebench_report.py`; runtime completion cannot set score | Python importer and comparison tests | 2026-08-07 fixed Verified subset: SWE-bench 4.1.0 completed 4 submitted predictions with 3 resolved, 1 unresolved, and 0 harness errors; 4 generation failures remain in the strict 3/8 denominator | **Verified fixed-subset evidence**; directional only, with no significance or leaderboard claim |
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
| Resolved means explicit official verifier pass | `ReportObservationV1.official_verifier_passed` gates `resolved_rate` and `unresolved_count`; ambiguity is rejected (pass requires positive score and no failure class); CLI conversion requires an explicit `official` verifier result | domain report tests (4 new) + CLI tests | official SWE-bench 4.1.0 fixed-subset report: 3 resolved predictions, strict 3/8 after generation failures | **Verified fixed-subset authority**; broad quality is not inferred |
| Interview subset comparison scope is predeclared | `compare_swebench_subset.py` reports all 8 RepoAegis tasks and a paired 4-task direct-generation baseline subset under the same model, temperature 0, and per-task budget; the generation seed is orchestration metadata because DeepSeek Chat Completions has no provider-seed parameter | paired subset comparison tests | candidate completed at strict 3/8; predeclared direct baseline remains unrun | **Partial experiment**; candidate evidence is real, paired comparison is still pending |
| Promotion binds report and approval evidence | `EvidenceChainV1` and the generic promotion state machine bind larger-run evidence | domain, storage, and CLI tests | fixture/local durable flow | **Proven generic binding contract**; the interview subset explicitly disables automatic promotion |
| Reports include official resolution, pairing, safety, usage, latency, cost, infrastructure invalidations, and failures | official importer plus generic and subset comparison reports | importer, report, subset, and public-evidence tests | redacted 2026-08-07 fixed-subset evidence includes strict resolution, usage, cost, and failure counts | **Verified candidate report**; paired baseline fields remain without live outcomes |

## Real Evaluation and Release Evidence

| Claim | Implementation | Automated test | Runtime evidence | Status / gap |
|---|---|---|---|---|
| Calibration retains two genuine Verified tasks but excludes them from the score | committed public protocol view freezes IDs and `deepseek-v4-flash@2026-08-06`; monetary fields are redacted while the source protocol digest remains published | deterministic protocol and leakage tests | earlier Sphinx calibration is retained as historical evidence under an older protocol and is not mixed into this score | **Verified role separation**; no calibration result is claimed for the current protocol |
| Calibration accounting preserves exact and uncertain evidence | private ledger records date, timezone, model revision, token categories, rates, computed cost, and precision; public evidence publishes token categories only | protocol tests | interrupted-request token usage remains unknown and is not represented as zero; public result accounting uses the provider-reported formal token totals only | **Partial observed evidence**; monetary accounting remains private |
| Frozen candidate uses 8 untouched Verified tasks | the current protocol binds the task IDs, RepoAegis commit `978d24e...95aa`, and target-pack digest `sha256:6034765d...6b14f0` | protocol, importer, subset-comparison, and public-evidence tests | 4/8 predictions generated; official harness resolved 3; all 4 generation failures retained for strict 3/8 | **Observed fixed-subset result**; consumed holdout, directional only |
| Direct-generation baseline uses a predeclared 4-task subset | protocol binds the first four frozen IDs and the same model, temperature 0, and per-task budget used by RepoAegis; its retained generation seed is orchestration metadata, not a provider determinism control | protocol and paired-comparison tests | no baseline outcome exists yet | **Ready, pending run**; baseline does not change the 8-task candidate denominator |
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
