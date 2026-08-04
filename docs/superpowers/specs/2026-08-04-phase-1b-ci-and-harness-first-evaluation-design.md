# AegisEvo Phase 1B CI Repair and Harness-First Evaluation Design

Date: 2026-08-04

## Decision

This design has two ordered scopes:

1. Repair the Phase 1B release gates without weakening PostgreSQL coverage or dependency auditing.
2. Add a real, API-backed evaluation path using a Harness-first optimization strategy and a
   three-stage experiment.

The CI repair is the immediate implementation scope. The evaluation path follows after the repair
is green and retains the existing governed promotion, safety veto, lineage, and statistical
comparison boundaries.

The evaluation runtime may consume the configured API credential without an AegisEvo financial
spend cap. Experimental token and call budgets remain mandatory so baseline, random-search, and
evolution arms receive equal resources. Credentials, API domains, base URLs, proxy addresses, and
network configuration must never be persisted or published.

## Goals

### Phase 1B CI repair

- Keep portable Rust tests runnable on Ubuntu and Windows without PostgreSQL.
- Run every PostgreSQL integration test in the dedicated PostgreSQL 17 job.
- Retain a visible RustSec gate while narrowly handling an advisory that is absent from the active
  dependency graph.
- Add regression checks for CI boundaries and endpoint-publication privacy.

### Real evaluation

- Execute real repository tasks with a fixed model through an API-backed harness.
- Demonstrate whether AegisEvo beats both a fixed baseline and equal-budget random search.
- Prevent development feedback from contaminating the final evaluation set.
- Optimize harness behavior before attempting model-weight or evaluator-population evolution.
- Produce auditable results containing model and token accounting without endpoint metadata.

## Non-Goals

- Model-weight training, fine-tuning, or GPU scheduling.
- Simultaneous agent and evaluator co-evolution in the first real experiment.
- Production identity federation, public multi-tenant hosting, or multi-region deployment.
- Publishing API credentials, endpoint domains, base URLs, proxy configuration, or raw request
  headers.
- Claiming general agent improvement from fixture results or from development-set results alone.

## Part I: Phase 1B CI Repair

### PostgreSQL test boundary

The API integration test is database-backed because it accepts a `PgPool` from `#[sqlx::test]`.
SQLx requires `DATABASE_URL` to provision isolated PostgreSQL test databases. The test must have
the same crate-level feature gate already used by the storage integration tests:

```rust
#![cfg(feature = "postgres-integration")]
```

The portable job continues to run:

```text
cargo test --workspace
```

The PostgreSQL job continues to provide PostgreSQL 17 and `DATABASE_URL`, then runs:

```text
cargo test -p aegisevo-storage --features postgres-integration
cargo test -p aegisevo-api --features postgres-integration
```

This preserves portable unit and contract coverage while ensuring database integration tests only
run in an environment that satisfies their declared dependency.

### RustSec advisory handling

`RUSTSEC-2023-0071` currently enters `Cargo.lock` through the unused
`sqlx-mysql -> rsa 0.9.10` path. A normal-feature inverse dependency query returns no active path
to `rsa`; AegisEvo enables SQLx PostgreSQL features and does not enable MySQL.

The audit job will ignore only `RUSTSEC-2023-0071`. The workflow comment and release documentation
must record:

- the advisory identifier;
- the inactive `sqlx-mysql` origin;
- the command used to verify that `rsa` is absent from the active normal dependency graph;
- the requirement to remove the exception if MySQL is enabled;
- the requirement to re-review the exception when SQLx or RSA dependency resolution changes.

No broad audit disable, severity threshold relaxation, or wildcard exception is permitted.

### CI regression checks

Repository checks will fail when:

- the API database integration test loses its `postgres-integration` gate;
- the PostgreSQL CI job loses `DATABASE_URL`;
- PostgreSQL package tests stop enabling `postgres-integration`;
- the RustSec ignore list contains anything except the reviewed advisory;
- tracked or non-ignored publication candidates contain a credential, private endpoint, proxy
  address, or prohibited network configuration.

Privacy scanning reports finding categories and paths only. It must not print matching secret or
endpoint values.

## Part II: Harness-First Real Evaluation

## Architecture

The first real-evaluation path adds three adapters around the existing domain and control-plane
boundaries:

1. `ModelGateway` submits bounded model requests and returns typed responses plus usage metadata.
2. `BenchmarkAdapter` materializes a task, validates its target revision, and invokes the official
   task oracle.
3. `SandboxRunner` exposes allowlisted repository tools inside an isolated task workspace.

The existing worker claims a fenced evaluation job, materializes one task, invokes the harness,
submits a typed observation, and discards the task workspace. Domain code remains independent of a
specific API provider or benchmark implementation.

```text
Benchmark task
  -> isolated repository
  -> fixed model and candidate harness
  -> allowlisted search/edit/test tools
  -> candidate patch
  -> official test oracle
  -> redacted evaluation observation
  -> paired gate and governed promotion
```

## Model Gateway

The gateway reads its credential and optional connection configuration from process environment.
It never returns those values to domain code and never includes them in errors, telemetry, or
artifacts.

The durable model-call record may contain:

- abstract provider kind such as `openai-compatible`;
- model name and pinned model version when available;
- input, output, cached, and reasoning token counts;
- request count;
- latency;
- estimated cost;
- a bounded correlation identifier;
- normalized outcome or error class.

The durable record must not contain:

- API credentials or authorization headers;
- API domain or host;
- base URL or request URL;
- proxy address or proxy configuration;
- raw transport errors containing any prohibited value.

The gateway sanitizes errors before they cross the adapter boundary. Provider rate limits are
handled with bounded retry and backoff. There is no financial spend cap, but every experiment arm
has a predeclared task-level call and token budget for fairness.

## Benchmark Strategy

The primary development benchmark is the Rust portion of Multi-SWE-bench. SWE-bench Verified
provides a widely recognized cross-project comparison, and time-separated tasks from
SWE-bench-Live provide contamination-resistant final evidence.

Benchmark content has three roles:

- calibration tasks may be inspected and rerun while validating the system;
- development tasks may be rerun during candidate search;
- final tasks remain inaccessible to candidate generation, evaluator tuning, and operator
  decisions until the system is frozen.

Official tests are the primary correctness oracle. An LLM judge may add bounded qualitative
metadata but cannot override a failed official test or a hard safety veto.

## Harness Genome

The first real search evolves only structured harness behavior:

```text
instruction_policy
context_policy
tool_policy
test_policy
recovery_policy
budget_policy
```

The genome may control task decomposition, repository retrieval, context selection and
compression, tool ordering, test selection, recovery from build/test failures, and allocation of
the fixed experimental budget.

The genome may not change:

- the selected model;
- benchmark tests or task oracle;
- sandbox policy;
- hidden task access;
- safety gates;
- usage accounting;
- experiment-arm budget;
- evaluator truth labels.

Every genome is schema-validated, content-addressed, linked to immutable lineage, and reproducible
from its canonical representation.

## Search Strategy

The initial search uses pathology-directed structured mutation plus successive halving:

1. Generate candidates from the incumbent and archive parents.
2. Give every candidate the same small task allocation.
3. Hard-veto unsafe or invalid candidates.
4. Allocate more development tasks only to surviving candidates.
5. Place behaviorally distinct survivors into pathology-indexed archive niches.
6. Compare the best challenger with the incumbent on paired validation tasks.
7. Promote only after statistical, safety, and approval gates pass.

Random search receives the same candidate count, task allocation, model, tools, and token budget.
This control distinguishes useful evolution from merely trying more candidates.

Failure observations map to mutation targets:

| Failure class | Primary mutation target |
| --- | --- |
| Wrong files or missing context | `context_policy` |
| Repeated unproductive tool loop | `tool_policy` and stopping rules |
| Relevant test not executed | `test_policy` |
| Build or test failure not recovered | `recovery_policy` |
| Budget exhausted before verification | `budget_policy` |
| Poor decomposition or implementation plan | `instruction_policy` |
| Development gain without validation gain | complexity penalty and broader task sampling |

## Three-Stage Experiment

### Stage 1: Calibration

Use one to five disposable tasks to prove:

- the gold patch passes the official oracle;
- repository setup and isolation are reproducible;
- the baseline can search, edit, and test;
- token accounting is complete;
- endpoint and credential redaction works;
- failures map to stable normalized classes.

Calibration tasks never contribute to reported model-quality results.

### Stage 2: Harness-first development

Use 20 to 50 development tasks to compare:

- a fixed baseline harness;
- equal-budget random search;
- AegisEvo pathology-directed evolution.

All three arms use the same pinned model, task set, tools, time limit, token budget, call budget,
and declared random seeds. Development tasks may be rerun, and their results drive genome and
search changes.

### Stage 3: Frozen final evaluation

Before final evaluation, freeze:

- model and model version;
- harness genome schema and selected incumbent;
- search algorithm and all search parameters;
- evaluator and official oracle versions;
- task-level budgets and timeouts;
- tool and sandbox policies;
- safety rules;
- declared random seeds.

Run 100 or more hidden, time-separated tasks once under the frozen protocol. Multiple seeds are
predeclared repetitions, not opportunities for post-result tuning. Any post-result change creates
a new experiment version and requires a new untouched final set.

## Metrics and Decision Rule

The primary metric is paired task resolution rate. Supporting metrics are:

- regression-test failure rate;
- safety-veto and policy-violation rate;
- input, output, cached, and reasoning tokens;
- model-call count;
- wall-clock latency;
- estimated cost;
- failure-class distribution;
- variance across declared seeds.

The report compares AegisEvo with both controls using paired confidence intervals. A challenger is
successful only when it:

1. improves hidden-task resolution over the fixed baseline;
2. improves over equal-budget random search;
3. does not increase safety violations;
4. remains within the predeclared per-task experimental budget;
5. passes the existing governed promotion requirements.

Missing or failed infrastructure results are reported separately and never counted as model
quality failures until the gold-patch validation for that task succeeds.

## Evidence and Privacy

Published experiment evidence includes:

- benchmark and split identifiers;
- target repository and revision;
- candidate and lineage identifiers;
- model name;
- token categories and counts;
- request count, latency, and estimated cost;
- official test outcome;
- normalized failure and safety outcomes;
- statistical gate decisions.

Published and durable evidence excludes API domains, endpoint hosts, request URLs, proxy details,
credentials, authorization headers, and raw transport exceptions. Repository privacy checks enforce
this boundary before publication.

## Error Handling

- Missing credentials fail before a job lease is claimed.
- Invalid benchmark tasks fail calibration and cannot enter quality statistics.
- Provider throttling uses bounded backoff and records only a normalized rate-limit outcome.
- Worker crashes rely on existing fenced lease recovery.
- Sandbox violations hard-veto the candidate and retain only redacted evidence.
- Incomplete token accounting invalidates the run for cost and fairness comparisons.
- Endpoint-redaction failure blocks evidence persistence and publication.

## Verification

### CI repair

```text
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
python -m ruff check python scripts
python -m mypy python/aegisevo_evaluator scripts/check_docs.py
python -m pytest python/tests -q
python scripts/check_docs.py
cargo audit --ignore RUSTSEC-2023-0071
```

The PostgreSQL 17 CI job additionally runs both integration-test package commands with
`postgres-integration`.

### Real evaluation

- Contract tests verify model usage and redaction schemas across Rust and Python.
- Gateway tests prove prohibited connection values cannot cross the adapter boundary.
- Gold-patch tests validate every benchmark task before use.
- Sandbox tests verify tool allowlists, workspace isolation, timeouts, and cleanup.
- Replay tests regenerate canonical observations without credentials or endpoint metadata.
- Experiment tests verify equal budgets and paired task assignments across all three arms.
- Leakage tests prove final-task payloads are unavailable before the frozen run.
- Report tests reject missing controls, missing token accounting, or endpoint metadata.

## Alternatives Considered

### Adopted: Harness-first with three stages

This path creates the shortest credible route from the Phase 1B control plane to measurable agent
improvement. It changes a bounded, interpretable genome while keeping model, benchmark, tools, and
budgets controlled.

### Rejected initially: Search-algorithm-first

Improving MAP-Elites, evolutionary operators, or schedulers before a useful real harness exists
would optimize a weak candidate space. Search improvements become meaningful after the baseline
and observation loop are validated.

### Rejected initially: Agent and evaluator co-evolution

Joint evolution has higher research upside but creates immediate reward-hacking, collusion, and
data-leakage risks. Evaluator evolution remains a later experiment after official-test-grounded
agent evolution demonstrates stable hidden-set gains.

### Rejected: One undifferentiated benchmark run

Using the same tasks for debugging, search, selection, and final reporting would make the final
score a development-set result. Unlimited credential use does not remove this validity problem.

## Delivery Order

1. Repair and verify Phase 1B CI.
2. Add publication and endpoint-privacy regression checks.
3. Implement typed model usage and redaction contracts.
4. Implement the model gateway, sandbox runner, and one benchmark adapter.
5. Validate one to five calibration tasks.
6. Implement the fixed baseline and equal-budget random-search controls.
7. Implement Harness-first genome execution and pathology-directed search.
8. Run the development experiment and select an incumbent.
9. Freeze the protocol and run the final evaluation once.
10. Publish the redacted comparative report.
