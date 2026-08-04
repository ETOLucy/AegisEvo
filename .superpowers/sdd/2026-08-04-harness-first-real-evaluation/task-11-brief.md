# Task 11 brief: frozen protocol and final-set leakage controls

Worktree: `D:\Repos\Agents\AegisEvo\.worktrees\harness-first-real-evaluation`

Implement Task 11 from `docs/superpowers/plans/2026-08-04-harness-first-real-evaluation.md` using strict TDD.

## Required behavior

- Add `FrozenProtocolV1` with canonical content digest.
- Freeze model name/version, incumbent candidate ID, evaluator digest, benchmark digest,
  task-role manifest digest, shared experiment budget and timeout, tools, safety policy digest,
  and declared seeds.
- Every frozen field must influence the digest.
- Reject credentials, connection metadata, endpoint-like keys or values, API domains, base URLs,
  request URLs, proxy addresses, authorization headers, and raw transport errors.
- Sealed-final materialization requires the matching freeze digest.
- Calibration and development callers may receive final identifiers but never final payloads.
- Reopening a frozen protocol creates a new experiment identity.
- Preserve existing benchmark behavior for non-final roles.

## Files

- Create `crates/aegisevo-domain/src/frozen_protocol.rs`.
- Modify `crates/aegisevo-domain/src/lib.rs`.
- Create `crates/aegisevo-domain/tests/frozen_protocol.rs`.
- Modify `crates/aegisevo-worker/src/benchmark.rs` and the concrete manifest adapter as needed.
- Modify `crates/aegisevo-worker/tests/benchmark.rs`.

## Verification

Run focused RED and GREEN commands exactly as specified in the plan. Then run package tests once,
format, self-review, commit as `feat: freeze final evaluation protocols`, and write the detailed
TDD report to `task-11-report.md` beside this brief.

