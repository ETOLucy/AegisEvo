# SWE-bench Verified subset protocol

This directory freezes task identity and cost policy before paid model calls. It does not contain
benchmark answers, generated patches, issue bodies, official grader logs, or a claimed result.

The current protocol selects 2 calibration, 10 development, and 30 frozen tasks from
`SWE-bench/SWE-bench_Verified` with deterministic repository-stratified sampling. RepoAegis may
read only `instance_id`, `repo`, `base_commit`, and `problem_statement`. The official
`swebench.harness` Docker grader is the sole authority for `resolved`.

## Frozen boundaries

- Protocol digest: `sha256:f1a97b1cbf3eb013802b907f33958d0ad131ae8374b2cf980e60415bb2a593d5`
- RepoAegis commit: `94f649cf5e4c9964db4a95673bd42932526f955f`
- RepoAegis target-pack digest:
  `sha256:3722e8dee705679982fe262c654096d9aed0c5a7761fa6831ed53a2be5902d57`
- Target spend: CNY 35; hard stop: CNY 50
- Baseline and candidate use the same task IDs, generation seed, model revision, `chat-json`
  transport, explicitly non-thinking generation, and per-task budget.

The baseline freezes the four RepoAegis generation ceilings and their canonical digest. The
candidate is deliberately `pending_development_analysis`; `finalize_swebench_candidate.py` accepts
exactly one predeclared ceiling change and binds the development-evidence digest and rationale.
RepoAegis refuses to run a pending arm, an unbound model API style, or a configuration with a
mismatched digest.

On 2026-08-06, the provider model endpoint returned `deepseek-v4-flash` and a 102-token smoke
request returned the same model name. The official pricing page listed CNY 0.02/1/2 per million
cache-hit input/cache-miss input/output tokens; the protocol binds those rates. This smoke request
proves connectivity and usage shape only, not task quality. Published prices must be reconfirmed
immediately before the two-task calibration because the provider warns that they may change.
If the provider does not expose the bound alias or the projected frozen run exceeds the target,
calibration stops and a new protocol is created. The old protocol remains in history; frozen task
outcomes never determine task substitution.

## Reproduction boundary

Generate this protocol with `scripts/prepare_swebench_protocol.py` from the official Verified test
split. The generated `agent-tasks.jsonl` is intentionally ignored because it includes public issue
text that the final evidence bundle does not need to republish. Prediction generation, official
grading, and report import are separate commands so a runtime completion can never be mistaken for
an official resolution.
