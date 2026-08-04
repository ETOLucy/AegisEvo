# SDD ledger - plan: docs/superpowers/plans/2026-08-04-harness-first-real-evaluation.md

Baseline: protocol schema tests 4 passed; Python contract tests 2 passed. Branch starts at 61e0ef4 with Phase 1B CI fixes.
Task 1: implementation complete (commits 61e0ef4..8402cef; independent review pending because collaboration dispatch is unavailable; package recorded)
Task 2: implementation complete (commits 8402cef..57beb02; independent review pending because collaboration dispatch is unavailable)
Task 3: implementation complete (commits 57beb02..5dff5a0; independent review pending because collaboration dispatch is unavailable)
Task 4: implementation complete (commits 5dff5a0..ffd8be6; independent review pending because collaboration dispatch is unavailable)
Task 5: implementation complete (commits ffd8be6..6315681; independent review pending because collaboration dispatch is unavailable)
Task 6: implementation complete; independent review found dirty-checkout, role-boundary, setup-action, semantic-validation, and patch-cleanup gaps; all resolved with regression coverage (commit pending)
Task 6: committed as d59921c
Task 7: implementation complete; independent review findings resolved with 13 focused tests; final executable rerun blocked by Windows application control 4551 after 12 PASS / 1 expected RED, while cargo check and all-target Clippy pass
Task 7: committed as 1e5be35; subsequent Task 8 run executed all 14 harness tests successfully
Task 8: implementation complete; typed fenced observations, pre-transaction validation, typed API completion, and assignment-backed HarnessRunner EvaluationEngine implemented; PostgreSQL integration unavailable because DATABASE_URL is absent
Task 8: committed as 85fdb33
Task 9: implementation complete; shared equal budget, paired assignments, shared mutable fields, calibration exclusion, and frozen-final role/digest enforcement

Task 10: implementation complete and committed as 4ec7dcc (pathology-directed harness search with successive halving); independent review findings resolved in 0eb488c
Task 11: implementation complete and committed as f678eb8 (canonical FrozenProtocolV1, freeze digest, sealed-final authorization, identifier-only discovery)
Task 12: implementation complete and committed as 4a8f50b (strict three-arm paired report aggregation and local `aegisevo report` command)
Follow-up commits through HEAD c0a59a9: b6639c4 (run local harness-first evaluations), 88a047d (freeze runnable real evaluations), e14847b (plan equal-budget orchestration), a48aa03 (validate structured search candidate pools), e8e78b8 (run equal-budget harness searches), c0a59a9 (add equal-budget search validation)

2026-08-05 container verification (rust:1.97.1-bookworm, Linux): cargo fmt --check pass; cargo clippy --workspace --all-targets --all-features -- -D warnings pass; cargo test --workspace --all-features pass (49 suites, 0 failures) against PostgreSQL 17 (phase-1b compose). This unblocks the Windows application control 4551 limitation recorded in Tasks 7, 10, and 11. Python: ruff, mypy, and 29 pytest tests pass.
Runtime evidence written: `aegisevo demo --seed 17` (12 candidates, 8 cases, 4 niches, pairwise decision with 10000 resamples, 1 safety veto); `aegisevo durable-demo` verified tenant isolation, idempotent replay, restart recovery, worker lease fencing, transactional outbox, governed promotion (live_model_calls=0).
Still open (per claim-to-evidence): real pinned RepoAegis runtime invocation, BaselineQualification, genuine task manifests/pinned checkouts, and untouched final set are external-data/runtime gaps requiring user-provided assets or authorization.