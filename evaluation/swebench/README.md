# SWE-bench Verified subset protocol

This directory freezes task identity and cost policy before paid model calls. It does not contain
benchmark answers, generated patches, issue bodies, official grader logs, or a claimed result.

The current protocol selects 2 calibration, 10 development, and 30 frozen tasks from
`SWE-bench/SWE-bench_Verified` with deterministic repository-stratified sampling. RepoAegis may
read only `instance_id`, `repo`, `base_commit`, and `problem_statement`. The official
`swebench.harness` Docker grader is the sole authority for `resolved`.

## Frozen boundaries

- Protocol digest: `sha256:575bbe474a8fc03b7aff1810692b41bda4ffbcbde4753e12fe1d3c3dd20fd841`
- RepoAegis commit: `c51ddaf7a91d5a31be5368c8a623755ed43f3401`
- RepoAegis target-pack digest:
  `sha256:1d77dc20dbbe7ba8f1ea69e04ab8df215dff5b2cd0a7702f6d5a28daa4c7928a`
- Target spend: CNY 35; hard stop: CNY 50
- Baseline and candidate use the same task IDs, generation seed, model revision, and per-task
  budget.

The selected model alias and published prices must be confirmed during the two-task calibration.
If the provider does not expose the bound alias or the projected frozen run exceeds the target,
calibration stops and a new protocol is created. The old protocol remains in history; frozen task
outcomes never determine task substitution.

## Reproduction boundary

Generate this protocol with `scripts/prepare_swebench_protocol.py` from the official Verified test
split. The generated `agent-tasks.jsonl` is intentionally ignored because it includes public issue
text that the final evidence bundle does not need to republish. Prediction generation, official
grading, and report import are separate commands so a runtime completion can never be mistaken for
an official resolution.
