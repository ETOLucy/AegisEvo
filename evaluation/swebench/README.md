# SWE-bench Verified subset protocol

This directory freezes task identity and cost policy before paid model calls. It does not contain
benchmark answers, generated patches, issue bodies, official grader logs, or a claimed result.

The interview-scale protocol retains 2 calibration tasks and freezes 8 official candidate tasks
from `SWE-bench/SWE-bench_Verified`. Calibration is excluded from the score. A same-model,
temperature-zero, same-per-task-budget direct-generation baseline is predeclared on the first 4
frozen tasks; RepoAegis runs all 8. DeepSeek Chat Completions does not expose a provider seed, so
the retained generation seed is orchestration metadata and does not make generation strictly
deterministic. RepoAegis may read only `instance_id`, `repo`, `base_commit`, and
`problem_statement`. The official `swebench.harness` Docker grader is the sole authority for
`resolved`.

## Frozen boundaries

- Protocol digest: `sha256:e7ac8c0a757f5868bafa3e96ac4b7ac04dc8c4e96e9f590396c087f606b95f25`
- RepoAegis commit: `33dfbc38bcda80bc58677607b877fbb816c6e627`
- RepoAegis target-pack digest:
  `sha256:a14fe5fd1bbdf1a7f89b2906b4ffddb62eb9856213a277c49c72119894c93d6d`
- Hard stop: CNY 20 across calibration, candidate, and baseline calls
- Both arms bind `deepseek-v4-flash@2026-08-06`, temperature 0, `chat-json` transport,
  explicitly non-thinking generation, and CNY 1 per-task ceilings. Generation seed 23 is
  orchestration metadata only because DeepSeek Chat Completions has no provider-seed parameter.

The baseline calls the model directly on its four predeclared tasks; it does not use RepoAegis.
The candidate binds the current RepoAegis generation ceilings and runs all eight frozen tasks.
Comparison reports the candidate's 8-task result plus a paired 4-task directional view. This sample
does not evaluate statistical significance and cannot trigger automatic promotion.

On 2026-08-06, the provider model endpoint returned `deepseek-v4-flash` and a 102-token smoke
request returned the same model name. The official pricing page listed CNY 0.02/1/2 per million
cache-hit input/cache-miss input/output tokens; the protocol binds those rates. This smoke request
proves connectivity and usage shape only, not task quality. Published prices must be reconfirmed
immediately before the two-task calibration because the provider warns that they may change.
If the provider does not expose the bound alias or the projected frozen run exceeds the target,
calibration stops and a new protocol is created. The old protocol remains in history; frozen task
outcomes never determine task substitution.

## Calibration evidence retained

The first official calibration attempt on `sphinx-doc__sphinx-8548` was unresolved:
`FAIL_TO_PASS` was 0/1 while `PASS_TO_PASS` remained 5/5. Its exact provider-reported cost was
CNY 0.03567256. A later exact-edit calibration request on 2026-08-06 22:06:53 Asia/Shanghai used
`deepseek-v4-flash@2026-08-06`, 26,880 cache-hit input, 39,013 cache-miss input, and 5,064 output
tokens at the dated CNY 0.02/1/2 rates, costing CNY 0.04967860; its proposed `old_text` did not
match the source, so no prediction or official grading followed. A second request was interrupted
before usage evidence returned. Its token counts remain unknown; the balance delta supports only an
approximate CNY 0.23032140 cost with about CNY 0.01 uncertainty. The private ledger's total
observed/evidenced spend is approximately CNY 1.32438184. These are calibration and accounting
facts, not a frozen benchmark score.

## Reproduction boundary

Generate this protocol with `scripts/prepare_swebench_protocol.py` from the official Verified test
split. The generated `agent-tasks.jsonl` is intentionally ignored because it includes public issue
text that the final evidence bundle does not need to republish. Prediction generation, official
grading, and report import are separate commands so a runtime completion can never be mistaken for
an official resolution.
