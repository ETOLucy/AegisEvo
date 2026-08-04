# Task 1 report

## RED

- Rust schema test: 4 passed, 1 failed because required observation fields were absent.
- Python contract tests: collection failed because `EvaluationObservationV1` did not exist.

## Implementation

- Added strict Rust and Pydantic usage/failure types.
- Replaced duplicated top-level call/token counters with nested usage.
- Added required model, usage, cost, and nullable failure fields.
- Used Schemars `required` plus a nullable schema override so `failure` must be present but may be null.
- Regenerated the committed observation schema.

## Verification

- Python contracts: 4 passed.
- Rust protocol tests compile; execution is blocked by Windows application control (os error 4551), including outside-sandbox retry.
- Exported schema assertions pass for required fields, nullability, and forbidden connection names.
- `cargo check -p aegisevo-protocol --tests`: passed.
- Rust formatting, Ruff, mypy, and `git diff --check`: passed.
