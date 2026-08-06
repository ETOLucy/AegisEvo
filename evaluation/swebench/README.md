# SWE-bench Verified fixed-subset evidence

This directory binds the task identity, RepoAegis revision, model configuration, and usage policy
used for the 2026-08-07 interview-scale evaluation. It contains no benchmark answers, issue bodies,
generated patches, or official grader logs.

## Frozen boundary

- Dataset: `SWE-bench/SWE-bench_Verified`, test split
- Frozen candidate tasks: 8; calibration tasks: 2 and excluded from the score
- Protocol digest: `sha256:6b388c25f96b06662dff7bdb0c015f7f3b3ae4eca7ecc2174727ea38d69b168e`
- RepoAegis commit: `978d24e98ae9e55485646435f056aecad8e495aa`
- Target-pack digest: `sha256:6034765d2dc9c1097ff06c9f550df928d69fff2f72555ae980fe2732616b14f0`
- Model revision: `deepseek-v4-flash@2026-08-06`
- Transport and sampling: `chat-json`, temperature 0; DeepSeek exposes no provider seed
- Public protocol view: monetary caps and rates are redacted; the source digest remains published

The stored generation seed is orchestration metadata. It does not imply deterministic provider
sampling. RepoAegis received only `instance_id`, `repo`, `base_commit`, and `problem_statement`.
The official SWE-bench Docker harness is the sole authority for `resolved`.

## Result

RepoAegis generated predictions for 4 of 8 frozen tasks. The other 4 reached terminal generation
failures and remain in the denominator. SWE-bench 4.1.0 completed all 4 submitted predictions with
3 resolved, 1 unresolved, and no harness errors. The strict result is therefore **3/8 (37.5%)**.
Reporting 3/4 would describe submitted-prediction precision and would overstate the frozen-task
result.

Formal holdout generation used 179,328 cache-hit input tokens, 184,636 cache-miss input tokens, and
23,811 output tokens, for 387,775 total model tokens.

The redacted machine-readable result is
[`docs/evidence/swebench/holdout-v2-summary.json`](../../docs/evidence/swebench/holdout-v2-summary.json).

## Interpretation

This is a fixed eight-task subset that was kept out of development, not an official leaderboard
submission. It
demonstrates an end-to-end auditable path from frozen task selection through paid generation and
official Docker grading. The sample is too small for statistical-significance or broad model-quality
claims, and automatic promotion is disabled.

The predeclared portfolio stop line was 3/8, so paid optimization stops here. These observed tasks
may be used for diagnosis but cannot be presented as unseen again. A future improvement claim must
change a general mechanism using development evidence, freeze a new revision, and evaluate it on a
new disjoint holdout. Results from different revisions or task sets must not be spliced together.

## Reproduction boundary

`scripts/prepare_swebench_protocol.py` generates the protocol and sanitized task file from the
official Verified metadata. Prediction generation, official grading, and report import remain
separate commands so runtime completion can never be mistaken for official resolution. Public
artifacts retain aggregate counts, dated token usage, and content digests while excluding prompts,
patches, task payloads, credentials, connection metadata, and grader logs.
