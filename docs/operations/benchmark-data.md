# Benchmark Data Acquisition And Pollution Declaration

This document is part of the honest accounting ledger for the formal evaluation. It records the
decided data strategy, the exact data inventory still required, and the known pollution limits.
Nothing here claims that evaluation is complete before real data exists.

## Decision: Public Benchmarks Only (Arms A + B)

Formal evaluation uses public benchmark data only:

- **Arm A (data source):** genuine public-benchmark tasks (for example SWE-bench style exports)
  supplied by the operator as manifests plus pinned immutable source checkouts.
- **Arm B (authority):** the same public tasks, but resolved status is decided by the benchmark's
  official verifier (declared `official_test`) through the explicit `official_verifier_passed`
  signal, not by a loose `task_score > 0` heuristic.

Synthetic, self-authored, or "clean final" subsets (arms C/D) were evaluated and rejected: C does
not add authority, and D requires a real bug-fix history that candidate repositories do not provide.

## Required Data Inventory

| Role | Count | Purpose |
|---|---|---|
| Calibration | 1-5 genuine tasks | disposable smoke; never quality evidence |
| Development | 20-50 genuine tasks | equal-budget three-arm search |
| Hidden validation | 20-50 disjoint genuine tasks | incumbent selection without final leakage |
| Sealed final | 100+ untouched tasks | one frozen run after protocol review |

Each case must include:

- `benchmark-case/v1` manifest: `source` (org/repo/pull), `target_commit`, `setup_actions`,
  `official_test`, `test_patch`, `gold_patch`, and content digests;
- a pinned immutable source checkout containing the declared commit;
- the official test command that defines resolved.

Importer today supports Rust (`cargo`) cases via `scripts/import_multi_swe_bench.py`. Other
languages need an importer extension before their tasks can enter a manifest.

## Acquisition Model

The operator supplies genuine benchmark exports and immutable local source checkouts. This process
does not download benchmark repositories at run time, and it does not fabricate, relabel, or reuse
previously observed tasks to reach a count. Calibration and development are disjoint; hidden
validation and final sets are each disjoint from every earlier stage.

## Pollution Declaration

Public benchmark content may appear in model pretraining data. This has concrete consequences:

- **A does not remove pollution.** A model may have seen the issue, diff, tests, or even the fix,
  so an absolute resolve rate can be optimistic.
- **B makes pass/fail authoritative but does not remove pollution.** The official verifier decides
  whether the agent's patch really passes the benchmark tests; it cannot undo pretraining exposure.
- **Relative comparisons remain meaningful.** All three arms (baseline, random search, evolution)
  run the same public tasks with the same model and the same budgets, so pretraining exposure
  affects the arms roughly equally. The evolution claim is a *relative improvement over baseline on
  identical tasks*, not an absolute capability score.
- **Reporting discipline.** Public docs state the pollution risk, keep absolute scores in context,
  and never present a public-benchmark resolve rate as a general coding-capability claim.

## Status

**Blocked on genuine data.** No formal calibration, development search, hidden validation, or final
run may start before real manifests, pinned source checkouts, and an untouched final set exist.
Missing data is an external input, not an implementation gap; all data-independent orchestration
(qualification gate, official-verifier semantics, content-addressed evidence chain) is implemented
and documented separately.