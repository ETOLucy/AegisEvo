# Harness-First Real Evaluation

> This is the research-scale three-arm protocol. For the interview-budget run (2 unscored
> calibration tasks, 8 frozen RepoAegis tasks, and a direct-generation baseline on a predeclared
> 4-task subset with a predeclared spending stop), use
> [`evaluation/swebench/README.md`](../../evaluation/swebench/README.md). The two protocols answer
> different questions and their task counts or claims are not interchangeable. The interview run
> is directional evidence only; it has no significance claim or automatic promotion decision.

This protocol compares three equal-budget arms: a fixed `baseline`, equal-budget `random search`,
and `AegisEvo` pathology-directed search. Calibration is not a quality result. It checks only that
manifest validation, model calls, sandbox actions, scoring, usage accounting, and redaction form a
working end-to-end path.

## Claim Stages

1. Calibration uses one to five disposable development tasks and is excluded from quality statistics.
2. Development uses 20 to 50 genuine tasks with identical task-seed pairs and shared model, call,
   token, output-token, wall-clock, tool, and candidate budgets across all three arms.
3. Final evaluation uses 100 or more untouched sealed tasks. The model and version, all three
   candidate IDs, evaluator, benchmark, exact task-role manifest, budgets, tools, safety policy,
   and seeds are bound by one frozen protocol digest before any final payload is materialized.
4. Reopening a frozen protocol creates a new experiment identity. A valid final result is run once
   after the protocol is reviewed and sealed.

## Prerequisites And Layout

Use Rust 1.97.1, Python 3.12, Git, Cargo, and ripgrep. Run a manifest only on its declared platform.
The operator supplies genuine benchmark exports and immutable local source checkouts; this process
does not download benchmark repositories. The required inventory, the chosen public-benchmark
strategy (arms A + B), and the pollution declaration are recorded in
[docs/operations/benchmark-data.md](benchmark-data.md).

```text
eval-root/
  manifests/
    calibration.json
    development.json
    hidden-validation.json
    final.json
  genomes/
    baseline.json
    random.json
    evolution.json
  sources/
    organization/
      repository/       # clean checkout containing the declared commit
  tasks/                # empty before a run; disposable materializations
  evidence/             # observations, frozen records, and reports
```

Set `OPENAI_API_KEY`, `OPENAI_MODEL`, and `OPENAI_MODEL_VERSION` in the process environment.
`OPENAI_MODEL_VERSION` is an operator-declared immutable provider/model revision label; use the same
value for freeze preparation and final execution. Connection configuration is process-only and must
not appear in manifests, observations, reports, logs, shell history committed to the repository, or
published evidence. Never place environment values in a command or documentation.

Resolve the executable paths once:

```powershell
$git = (Get-Command git).Source
$cargo = (Get-Command cargo).Source
$rg = (Get-Command rg).Source
```

## Prepare Genuine Manifests

Inspect the local importer interface, then convert each source export with its intended role:

```powershell
python scripts/import_multi_swe_bench.py --help
python scripts/import_multi_swe_bench.py --input calibration.jsonl --output eval-root/manifests/calibration.json --role development
python scripts/import_multi_swe_bench.py --input development.jsonl --output eval-root/manifests/development.json --role development
python scripts/import_multi_swe_bench.py --input hidden-validation.jsonl --output eval-root/manifests/hidden-validation.json --role hidden_validation
python scripts/import_multi_swe_bench.py --input final.jsonl --output eval-root/manifests/final.json --role sealed_final
```

Do not duplicate cases, synthesize tasks, or relabel previously observed tasks to meet a count.
Calibration and development may share the `development` protocol role only when their case IDs are
disjoint. Hidden-validation cases must also be disjoint and use their dedicated role. Final cases
must never be used for calibration, debugging, development, genome selection, or evaluator tuning.

For each manifest, verify that every source checkout is clean and contains its declared immutable
commit. The runner copies the checkout into a fresh task directory, applies the benchmark test patch,
then applies the gold patch and runs the official test. All gold validations finish before the first
model call. A gold failure is an infrastructure invalidation, not an unresolved agent task.

Compute and independently record two content identities:

- `--benchmark-digest` identifies the exact benchmark release/export and pinned source inventory.
- `--evaluator-digest` identifies the exact evaluator and harness implementation being executed.

Both values must use canonical `sha256:` followed by 64 lowercase hexadecimal characters. Generate
them from reviewed local artifacts with an auditable hashing process, not from a descriptive label.
The same values must be used in development, `prepare-freeze`, and final execution. The CLI computes
candidate, task-role manifest, tool, and safety-policy digests itself.

```powershell
$evaluatorDigest = "sha256:<64-lowercase-hex>"
$benchmarkDigest = "sha256:<64-lowercase-hex>"
$developmentDigest = "sha256:<64-lowercase-hex>"
```

The last value is only a development-run identity. It does not authorize final-task access.

## Run Calibration

Calibration accepts one to five cases and runs only the baseline. Supplying the baseline genome for
the two unused arm arguments makes the intent explicit.

```powershell
cargo run -p aegisevo-cli -- evaluation run --stage calibration --manifest eval-root/manifests/calibration.json `
  --baseline-genome eval-root/genomes/baseline.json --random-genome eval-root/genomes/baseline.json `
  --evolution-genome eval-root/genomes/baseline.json --sandbox-root eval-root `
  --source-cache eval-root/sources --task-root eval-root/tasks/calibration `
  --git $git --cargo $cargo --rg $rg --seeds 7 --bootstrap-seed 17 `
  --protocol-digest $developmentDigest --evaluator-digest $evaluatorDigest `
  --benchmark-digest $benchmarkDigest --max-model-calls 8 --max-total-tokens 20000 `
  --max-output-tokens 2000 --time-limit-ms 120000 `
  --output eval-root/evidence/calibration-observations.json
```

Confirm the output has bounded failures, correct token categories and model-call counts, sensible
latency, no task payloads, and no connection metadata. Fix only execution or accounting defects.
Do not cite calibration scores as model-quality evidence.

## Run Baseline Qualification

Before every formal development search, confirm the data and configuration are usable without
spending model budget. This gate collects gold failures instead of aborting, so a partial dataset
produces a deterministic qualification record rather than a half-run:

```powershell
cargo run -p aegisevo-cli -- evaluation baseline-qualify --experiment-id development-001 `
  --manifest eval-root/manifests/development.json --baseline-genome eval-root/genomes/baseline.json `
  --sandbox-root eval-root --source-cache eval-root/sources --task-root eval-root/tasks/qualify `
  --git $git --cargo $cargo --rg $rg --seeds 7 `
  --evaluator-digest $evaluatorDigest --benchmark-digest $benchmarkDigest `
  --max-model-calls 8 --max-total-tokens 20000 --max-output-tokens 2000 --time-limit-ms 120000 `
  --output eval-root/evidence/baseline-qualification.json
```

The record binds the baseline candidate, both digests, the development stage, gold-validated and
gold-failure case counts, and the genome/budget checks. `qualified` is true only when every gold
patch validates, the baseline genome is well formed, and the budget inputs are valid. A
disqualification is an infrastructure invalidation: repair the dataset or configuration before any
model calls and rerun with a new task root.
## Run Development Search

Development search accepts 20 to 50 disjoint genuine cases. It compares equal-size random and
evolution candidate pools, not two manually selected genomes. Create a strict `search-pool/v1` JSON
record with these fields:

- `schema_version`: exactly `search-pool/v1`;
- `seed_genome`: the complete baseline `candidate-genome/v1` object;
- `random_search`: exactly `--candidate-count` structured proposals with `pathology: null`;
- `evolution`: the same number of proposals, each with one development-only failure pathology.

Every proposal contains `proposal_id`, `patch`, and `pathology`. The patch is a
`structured-patch/v1` mutation whose single `parent_candidate_ids` entry is the canonical ID of
`seed_genome`. It also includes proposer identity/version, deterministic seed, bounded rationale,
expected pathology, estimated token/cost fields, and RFC 6902 `operations`. Random proposals may
touch only the declared mutable fields. Evolution proposals must additionally match the field routed
by their pathology: context loss routes to context/retrieval, execution failure to harness recovery,
tool misuse or policy denial to tool policy, knowledge gap to prompts, and evaluator disagreement to
coordination protocol. Pathology evidence references are canonical content digests, never task
payloads or trajectories.

Run both pools with the same candidate count, mutable fields, task-seed sequence, task-level budgets,
and successive-halving rounds:

```powershell
cargo run -p aegisevo-cli -- evaluation search --experiment-id development-search-001 `
  --candidate-pool eval-root/genomes/search-pool.json --manifest eval-root/manifests/development.json `
  --sandbox-root eval-root --source-cache eval-root/sources --task-root eval-root/tasks/search `
  --git $git --cargo $cargo --rg $rg --seeds 7,11 --rounds 3 --candidate-count 4 `
  --mutable-genome-fields prompts,context_modules,tool_policy,retrieval_policy,harness_parameters,coordination_protocol `
  --evaluator-digest $evaluatorDigest --benchmark-digest $benchmarkDigest `
  --max-model-calls 8 --max-total-tokens 20000 --max-output-tokens 2000 `
  --time-limit-ms 120000 --evidence-output eval-root/evidence/search.json `
  --random-winner-output eval-root/genomes/random-winner.json `
  --evolution-winner-output eval-root/genomes/evolution-winner.json
```

The evidence records every candidate/patch digest, round allocation, safety elimination, winner,
typed observation, token category, call, latency, cost, and normalized failure. A safety-vetoed
candidate never advances; its unused budget is reported rather than spent. The random winner and
evolution winner files are reconstructed genomes whose canonical IDs must match the evidence.

## Run Hidden Validation

Use 20 to 50 genuine `hidden_validation` cases that were not used to create proposals or run search.
This stage compares baseline, random winner, and evolution winner over the same task-seed pairs.
Keep the model and every task-level budget flag identical across all arms.

```powershell
cargo run -p aegisevo-cli -- evaluation run --stage hidden-validation --manifest eval-root/manifests/hidden-validation.json `
  --baseline-genome eval-root/genomes/baseline.json --random-genome eval-root/genomes/random-winner.json `
  --evolution-genome eval-root/genomes/evolution-winner.json --sandbox-root eval-root `
  --source-cache eval-root/sources --task-root eval-root/tasks/hidden-validation `
  --git $git --cargo $cargo --rg $rg --seeds 7,11 --bootstrap-seed 17 `
  --protocol-digest $developmentDigest --evaluator-digest $evaluatorDigest `
  --benchmark-digest $benchmarkDigest --max-model-calls 8 --max-total-tokens 20000 `
  --max-output-tokens 2000 --time-limit-ms 120000 `
  --output eval-root/evidence/hidden-validation-observations.json
```

Generate the comparison, inspect paired differences and uncertainty, and choose the incumbent
without final-set access:

```powershell
cargo run -p aegisevo-cli -- report --input eval-root/evidence/hidden-validation-observations.json `
  --output eval-root/evidence/hidden-validation-comparison.json
```

If AegisEvo is not better, classify the dominant failures and change only the corresponding allowed
genome fields. Re-run under a new development experiment identity. Any next validation must use a
predeclared, previously unobserved hidden-validation fold; repeatedly tuning against one fold turns
it into development data. Stop optimization after success or two scoped development iterations
without improvement. Never inspect or reuse final payloads to guide an iteration.

## Freeze The Final Protocol

### Prepare the freeze input

`prepare-freeze` reads the exact final manifest and all three selected genomes and derives the same
candidate, task-role manifest, tool, and safety digests later checked by final authorization. It does
not need the API credential.

```powershell
cargo run -p aegisevo-cli -- evaluation prepare-freeze --experiment-id final-001 `
  --manifest eval-root/manifests/final.json --baseline-genome eval-root/genomes/baseline.json `
  --random-genome eval-root/genomes/random.json --evolution-genome eval-root/genomes/evolution.json `
  --evaluator-digest $evaluatorDigest --benchmark-digest $benchmarkDigest `
  --max-model-calls 8 --max-total-tokens 20000 --max-output-tokens 2000 `
  --time-limit-ms 120000 --mutable-genome-fields prompts,context_modules,tool_policy,retrieval_policy,harness_parameters,coordination_protocol `
  --candidate-count 4 --seeds 7,11 --output eval-root/evidence/frozen-input.json
```

### Review the freeze input

Review `frozen-input.json` before sealing. Confirm the experiment identity, model and version, three
distinct arm candidate IDs, evaluator and benchmark digests, final task-role manifest digest, call,
token, output-token and time budgets, exact tool set, mutable fields, candidate count, safety digest,
and seeds. Do not edit derived hashes by hand. If anything is wrong, fix the source input and rerun
`prepare-freeze` under the intended experiment identity.

### Seal the reviewed input

```powershell
cargo run -p aegisevo-cli -- evaluation freeze --input eval-root/evidence/frozen-input.json `
  --output eval-root/evidence/frozen.json
```

The command writes a canonical digest and refuses overwrite unless `--force` is supplied. Treat the
sealed file as immutable.

## Final Evaluation

### Run the untouched final set

Final execution accepts 100 or more `sealed_final` cases. It loads the frozen record once, validates
its stored digest, and authorizes the live model, candidates, manifest, budgets, tools, policy, and
seeds against that same in-memory record before model evaluation.

```powershell
cargo run -p aegisevo-cli -- evaluation run --stage final --manifest eval-root/manifests/final.json `
  --baseline-genome eval-root/genomes/baseline.json --random-genome eval-root/genomes/random.json `
  --evolution-genome eval-root/genomes/evolution.json --sandbox-root eval-root `
  --source-cache eval-root/sources --task-root eval-root/tasks/final `
  --git $git --cargo $cargo --rg $rg --seeds 7,11 --bootstrap-seed 17 `
  --frozen-protocol eval-root/evidence/frozen.json --evaluator-digest $evaluatorDigest `
  --benchmark-digest $benchmarkDigest --max-model-calls 8 --max-total-tokens 20000 `
  --max-output-tokens 2000 --time-limit-ms 120000 `
  --output eval-root/evidence/final-observations.json
```

Do not tune after seeing a valid final result. A model or agent failure is part of the result. An
infrastructure invalidation may be repaired only under a new experiment version and with a new
untouched final set; the observed final set cannot become another final attempt.

### Generate the comparison

```powershell
cargo run -p aegisevo-cli -- report --input eval-root/evidence/final-observations.json `
  --output eval-root/evidence/final-comparison.json
```

The report must contain all three arms, identical paired task-seed coverage, resolved rate, paired
differences, bootstrap uncertainty, safety counts, input/output/cached/reasoning tokens, model-call
counts, latency, estimated cost, and normalized failures. Infrastructure invalidations remain
separate from task-quality failures.

`Resolved` means the official verifier explicitly passed (`official_verifier_passed`) on a
non-infrastructure observation. A partial score without an official pass is not resolved, and an
observation that claims an official pass with a zero score or a failure class is rejected as
ambiguous before statistics are computed.

## Bind The Evidence Chain

After a report is generated and before any promotion gate is approved, bind the search evidence,
report, gate decision, and promotion record into one content-addressed chain so every downstream
stage can be audited against the exact inputs that produced it:

```powershell
cargo run -p aegisevo-cli -- evaluation evidence-chain --experiment-id development-001 `
  --search-evidence eval-root/evidence/search.json `
  --report eval-root/evidence/development-comparison.json `
  --gate-decision eval-root/evidence/gate-decision.json `
  --promotion-record eval-root/evidence/promotion-record.json `
  --output eval-root/evidence/evidence-chain.json
```

The chain record stores the canonical SHA-256 digest of each component and a `chain_digest` that
identifies the whole set. A changed search evidence, report, gate decision, or promotion record
produces a different chain digest, so a promotion approval can always be traced back to the exact
evidence set that authorized it.
## Failure And Rerun Rules

- `evaluation_timeout`, budget exhaustion, tool misuse, and model failures are observed outcomes;
  do not silently rerun only the losing arm.
- A failed gold patch, missing pinned checkout, target revision mismatch, or broken official test is
  an infrastructure invalidation. Repair the dataset before any model calls and use a new task root.
- An interrupted calibration or development run may restart with a clean task root and a new output
  file while preserving its declared inputs; document the interruption.
- Any frozen-field change requires a new freeze and experiment identity.
- Any final-set exposure followed by a protocol or implementation change requires a new untouched final set.
- Outputs refuse overwrite by default. Use `--force` only for disposable pre-result files, never to
  replace published evidence.

## Publication Checklist

Before committing evidence, run:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
python -m pytest python/tests -q
python scripts/check_docs.py
```

Reports may contain model names, token categories and counts, model-call counts, latency, estimated
cost, safety counts, failure classes, and content digests. They must not contain credentials,
connection metadata, request locations, proxy addresses, authorization headers, raw transport
errors, raw trajectories, source patches, or task payloads.

## Local Data Status

This checkout contains one schema example only. It does not contain a matching source checkout, a
validated calibration set, 20 to 50 development tasks, or 100 or more sealed tasks. No real score can
be produced from the current checkout. Do not duplicate examples, synthesize tasks, or relabel
development data to create a score.
