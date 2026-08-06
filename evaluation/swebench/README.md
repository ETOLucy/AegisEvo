# SWE-bench Verified subset protocol

This directory freezes task identity and cost policy before paid model calls. It does not contain
benchmark answers, generated patches, issue bodies, official grader logs, or a claimed result.

The current protocol selects 2 calibration, 10 development, and 30 frozen tasks from
`SWE-bench/SWE-bench_Verified` with deterministic repository-stratified sampling. RepoAegis may
read only `instance_id`, `repo`, `base_commit`, and `problem_statement`. The official
`swebench.harness` Docker grader is the sole authority for `resolved`.

## Frozen boundaries

- Protocol digest: `sha256:062f20a3c310abd58a3bc7077462c1dceed19fd5b696bf31cada287eda44ae68`
- RepoAegis commit: `0a36ba2a41fd01a46895503bf6eb2211def3b264`
- RepoAegis target-pack digest:
  `sha256:65b7739ef249ebdbc7fc382652cd570d38eb57fb89d2e559beeb7a20671c57f0`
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
