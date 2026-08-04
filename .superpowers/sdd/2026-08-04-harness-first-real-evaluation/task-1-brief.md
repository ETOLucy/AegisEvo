# Task 1: Version the real-evaluation observation contract

Modify Rust and strict frozen Pydantic contracts to add `ModelUsageV1` and `EvaluationFailureV1` and extend `EvaluationObservationV1` with required `model_name`, `usage`, `estimated_cost`, and nullable `failure`. Remove duplicated top-level `model_call_count`, `input_tokens`, and `output_tokens`.

Rust usage fields: `input_tokens: u64`, `output_tokens: u64`, `cached_tokens: u64`, `reasoning_tokens: u64`, `model_call_count: u32`. Failure fields: `class: String`, `retryable: bool`. All structs deny unknown fields. Python models mirror the exact shape, are strict and frozen.

Write Rust schema tests first proving required fields and absence of `base_url`, `request_url`, `proxy_url`, and `authorization`. Write Python tests first validating the new shape and rejecting injected `base_url`. Run both to observe RED, implement minimal types, regenerate `contracts/v1/evaluation-observation.schema.json`, then run focused tests, contract comparison, fmt, Ruff, mypy, and diff check. Commit `feat: version real evaluation observations` and write `task-1-report.md`.

Global constraints: never add or persist connection metadata; keep provider-neutral types; preserve all existing changes.
