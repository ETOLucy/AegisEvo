# AegisEvo Phase 1B Durable Control Plane Design

Date: 2026-07-31

## Decision

Phase 1B builds a CPU-only durable control-plane core around the Phase 1A evolution kernel:

- PostgreSQL is the single source of truth.
- Axum exposes a thin, versioned JSON API.
- SQL transactions enforce tenant isolation, immutability, optimistic concurrency, idempotency,
  worker lease fencing, and transactional outbox delivery.
- A local evaluator worker uses durable commands but does not execute candidate-supplied native
  code.
- OpenTelemetry records bounded identifiers and outcomes, never prompts, source, credentials,
  hidden data, or raw trajectories.

Temporal, Ray, NATS, ClickHouse, OpenSearch, a web console, executable self-modification, and live
model calls remain outside this phase. The durable command and worker boundaries are designed so
those systems can be added later without moving domain decisions out of Rust.

## Alternatives Considered

### Adopted: PostgreSQL-first modular control plane

The API, storage, and worker boundaries are separate Rust crates, but PostgreSQL provides the only
durable coordination mechanism. Database transactions make recovery and concurrency properties
observable in integration tests without requiring a distributed runtime.

This option produces the strongest Phase 1B evidence per unit of infrastructure: immutable
lineage, atomic state and event writes, idempotent retries, stale-worker rejection, tenant
isolation, and restart recovery.

### Rejected for Phase 1B: Temporal and Ray from the start

Temporal and Ray are appropriate later, but introducing both now would add workflow and worker
runtimes before the database invariants are independently proven. Failures would be harder to
attribute, local setup would be heavier, and the control-plane contract would be shaped by adapters
instead of the domain.

### Rejected: in-memory API before persistence

An in-memory Axum facade would be easy to demonstrate but would repeat Phase 1A properties. It
would not prove durable recovery, transactionality, multi-process coordination, or replay safety.

## Goal

An operator must be able to create and inspect a tenant-scoped experiment, persist immutable
candidates and lineage, submit immutable evaluation evidence, materialize an archive decision,
run a statistically and manually governed promotion transition, coordinate a local worker through
fenced leases, and consume the resulting outbox after process restart.

The entire demonstration must run without a GPU, model endpoint, target-repository write, hidden
test payload, or RepoAegis checkout.

## Success Criteria

Phase 1B is complete when:

- migrations apply to an empty supported PostgreSQL instance and reject incompatible schema state;
- every tenant-owned table includes `tenant_id`, and all repository lookups require it;
- unknown and cross-tenant identifiers are indistinguishable at the API boundary;
- candidates, lineage edges, evaluation observations, gate decisions, approvals, and transition
  history are append-only through both API and database permissions or triggers;
- experiment and promotion mutations use explicit expected versions and return a typed conflict;
- retrying a command with the same tenant, route, and idempotency key returns the original response;
- reusing an idempotency key with a different request digest is rejected;
- each accepted mutation commits its state, command receipt, audit record, and outbox event in one
  transaction;
- a worker with an expired or superseded fencing token cannot complete or mutate a job;
- a claimed job becomes reclaimable after its lease expires;
- at least two API instances can race on the same version, command, and lease in integration tests
  with one deterministic winner;
- a process restart preserves experiments, lineage, observations, promotions, command receipts,
  leases, and undelivered outbox events;
- OpenTelemetry tests prove allowed attributes are present and forbidden payload fields are absent;
- the Phase 1A deterministic demo and cross-language contracts remain byte-compatible;
- Ubuntu CI runs unit tests and PostgreSQL integration tests, while Windows continues to run the
  portable kernel, contract, documentation, and publication gates;
- generated evidence supports exact, non-marketing README and resume claims.

## Scope

### Included

- tenant, principal, experiment, candidate, lineage, observation, archive, gate, approval,
  promotion, job, lease, idempotency, audit, and outbox persistence;
- a repository layer whose transaction methods correspond to domain commands;
- an Axum router with strict request limits, JSON validation, authentication, tenant authorization,
  request correlation, idempotency, and typed problem responses;
- a credential-free local bearer-token authenticator used for local and CI evidence;
- a local evaluator worker contract and deterministic fixture handler;
- bounded OpenTelemetry spans and a deterministic test exporter;
- migrations, Docker-based PostgreSQL integration tests, schema checks, recovery tests, and
  security/publication checks.

### Excluded

- model calls, prompt optimization, GEPA execution, or model-weight training;
- Temporal server integration, Ray, NATS, ClickHouse, OpenSearch, and Next.js;
- OIDC/JWKS integration or public Internet deployment;
- API-key issuance and rotation endpoints;
- arbitrary target repositories, RepoAegis source access, or mutable target working trees;
- arbitrary WASM or native candidate execution;
- hidden-validation or sealed-final payload mounting;
- evaluator population evolution, Red-Queen epochs, or collusion experiments;
- production backup, disaster recovery, high availability, and regional replication.

These exclusions are explicit claim boundaries, not implied future behavior.

## Architecture

```text
Client
  |
  | bearer token + tenant-bound principal + idempotency key
  v
aegisevo-api (Axum)
  |
  | typed application commands
  v
aegisevo-control
  |                    \
  | domain decisions    \ telemetry interface
  v                      v
aegisevo-storage      OpenTelemetry
  |
  | one transaction per accepted command
  v
PostgreSQL
  |-- immutable evidence and lineage
  |-- versioned mutable heads
  |-- command receipts
  |-- worker jobs and fenced leases
  `-- transactional outbox
          |
          v
  local worker / outbox poller
```

### Component Ownership

`aegisevo-domain` remains pure and owns candidate identity, structured patch validation, lineage
rules, archive admission, pairwise gates, and promotion legality. It does not depend on Axum,
SQLx, Tokio, or OpenTelemetry.

`aegisevo-control` owns use cases, command and query types, authorization requirements, clock and
ID interfaces, idempotency semantics, and mapping repository records into domain decisions. It
depends on domain and protocol types, not on Axum or SQLx.

`aegisevo-storage` owns PostgreSQL migrations, SQLx repositories, transaction boundaries,
immutability enforcement, row decoding, optimistic updates, advisory-free lease claims, command
receipts, audits, and outbox rows. SQL is not exposed to the API crate.

`aegisevo-api` owns HTTP parsing, authentication, tenant context, body limits, content type,
correlation IDs, idempotency headers, status codes, and problem responses. Route handlers contain
no archive, statistics, or promotion logic.

`aegisevo-worker` owns polling, lease renewal, fenced completion, deterministic local evaluation,
and retry classification. It returns observations; it cannot admit archive entries or promote a
candidate.

`aegisevo-cli` gains explicit database migration, API serve, local worker, outbox drain, and
durable-demo commands. Commands fail closed when required configuration is absent.

## Identity and Tenancy

Opaque identifiers carry a type prefix and 128 bits of random data, represented as lowercase
ASCII. Examples are `ten_`, `exp_`, `job_`, `prom_`, and `evt_`. Existing content-addressed
candidate and gate IDs retain their Phase 1A digest formats.

Runtime IDs come from an operating-system random source. Tests inject a deterministic ID source so
evidence generation remains byte-stable without weakening runtime identity.

Every tenant-owned primary key is composite:

```text
(tenant_id, object_id)
```

Foreign keys include `tenant_id`, so a cross-tenant relationship is invalid at the database level.
Repository methods never accept an object ID without a `TenantId`. API responses do not reveal
whether an object exists in another tenant.

Authentication produces:

```text
Principal {
  principal_id,
  tenant_id,
  roles,
  token_fingerprint
}
```

The local/CI authenticator receives token digests through process configuration. Raw bearer tokens
are never stored, logged, returned, committed, or added to span attributes. Constant-time digest
comparison is required. This adapter is not presented as production identity; a future OIDC
adapter must produce the same `Principal` contract.

Roles are intentionally small:

- `viewer`: read tenant state;
- `operator`: create experiments, candidates, and evaluation jobs;
- `evaluator`: lease jobs and submit observations;
- `approver`: create approval records;
- `release_manager`: request promotion transitions.

The control layer, not only route middleware, enforces the required role for each command.

## Data Model

### Immutable records

The following records permit insert and select only:

- `candidates`;
- `lineage_edges`;
- `evaluation_observations`;
- `gate_decisions`;
- `approval_records`;
- `promotion_transitions`;
- `audit_records`.

Database triggers reject update and delete operations. Content-addressed rows additionally reject
an existing ID with different canonical bytes.

### Versioned heads

`experiments`, `archive_entries`, `promotion_heads`, and `evaluation_jobs` are current-state heads.
Each contains a non-negative `version`. Updates use:

```sql
... WHERE tenant_id = $tenant_id
      AND object_id = $object_id
      AND version = $expected_version
```

No affected row maps to `not_found` only after a same-tenant existence check; otherwise it maps to
`version_conflict` without exposing another tenant.

### Tables

The Phase 1B migration creates:

- `tenants`;
- `principals`;
- `experiments`;
- `candidates`;
- `lineage_edges`;
- `evaluation_observations`;
- `archive_entries`;
- `gate_decisions`;
- `approval_records`;
- `promotion_heads`;
- `promotion_transitions`;
- `evaluation_jobs`;
- `command_receipts`;
- `audit_records`;
- `outbox_events`;
- `outbox_deliveries`;
- `schema_metadata`.

Large or unbounded trajectory bodies are not stored. Observation rows contain normalized bounded
metrics and content digests only. JSON columns have schema versions, byte limits, and application
validation before insertion.

## Transaction and Command Semantics

Every externally visible mutation follows one transaction:

1. authenticate and authorize the principal;
2. normalize the route command and calculate a canonical request digest;
3. insert or lock the command receipt identified by
   `(tenant_id, route_id, idempotency_key)`;
4. return the stored response if the receipt is complete and the digest matches;
5. reject the key if the stored digest differs;
6. load required same-tenant state;
7. run the pure domain decision;
8. insert immutable facts and update versioned heads;
9. append a redacted audit record;
10. append one or more outbox events;
11. persist the bounded response status and body in the receipt;
12. commit.

An interrupted transaction leaves none of these effects. A retry after commit receives the stored
response. Idempotency keys are required for mutation routes, are at most 128 visible ASCII
characters, and are never reused across route identifiers.

Outbox event IDs and payloads are immutable. Pollers claim mutable `outbox_deliveries` rows with
`FOR UPDATE SKIP LOCKED`, record attempts and visibility deadlines there, and acknowledge delivery
with a fencing value. Delivery is at least once; consumers use the immutable event ID as their
idempotency key. Phase 1B includes a stdout/file-free deterministic sink for tests and a CLI JSON
sink that requires an explicit output path and no-overwrite behavior.

## Worker Lease and Fencing Protocol

An evaluation job has `queued`, `leased`, `completed`, or `failed` status. A claim transaction:

1. selects an eligible same-tenant job with `FOR UPDATE SKIP LOCKED`;
2. increments `fencing_token` using checked database arithmetic;
3. records `worker_id`, `lease_expires_at`, attempt count, and version;
4. emits a `job.leased.v1` outbox event;
5. returns the job plus the new token.

Renewal and completion require tenant, job ID, worker ID, fencing token, and expected version. They
succeed only while the lease is current. Once a lease expires and another worker claims the job,
the older token can never write a completion, even if its original process resumes.

Domain outcomes such as invalid evidence or policy denial are terminal job results. Transient
storage or worker-process failures leave the job reclaimable subject to an experiment-defined
attempt limit. Time is read once per transaction from an injected clock in tests or PostgreSQL in
runtime; workers do not decide lease validity from their local clocks.

## API

Phase 1B exposes only routes needed to demonstrate the durable core:

```text
POST /v1/experiments
GET  /v1/experiments/{experiment_id}
POST /v1/experiments/{experiment_id}/candidates
GET  /v1/experiments/{experiment_id}/candidates/{candidate_id}
GET  /v1/experiments/{experiment_id}/candidates/{candidate_id}/lineage
POST /v1/experiments/{experiment_id}/evaluation-jobs
POST /v1/worker/jobs/claim
POST /v1/worker/jobs/{job_id}/renew
POST /v1/worker/jobs/{job_id}/complete
GET  /v1/experiments/{experiment_id}/archive
POST /v1/experiments/{experiment_id}/promotions
POST /v1/promotions/{promotion_id}/approvals
POST /v1/promotions/{promotion_id}/transitions
GET  /health/live
GET  /health/ready
```

Mutations require `Idempotency-Key`. Versioned mutations also require the expected version in the
JSON body. JSON bodies are limited to 1 MiB globally and to smaller type-specific bounds where
applicable. Unknown fields are rejected. Unsupported media types, malformed JSON, validation
errors, authentication failure, authorization failure, missing objects, conflicts, rate or size
limits, and internal failures use a stable `application/problem+json` contract.

Problem responses include a machine code and correlation ID but never SQL, stack traces, token
fingerprints, another tenant's IDs, raw request bodies, or sealed data. Readiness fails when
migrations are incompatible or PostgreSQL is unavailable; liveness does not depend on PostgreSQL.

## Durable Experiment Flow

The credential-free Phase 1B evidence flow is:

1. migrate an empty PostgreSQL database;
2. bootstrap one test tenant and role-separated principals from non-committed process inputs;
3. create an experiment pinned to the same public RepoAegis descriptor used in Phase 1A;
4. submit the Phase 1A seed and structured candidate records with immutable lineage;
5. enqueue deterministic development evaluation jobs;
6. run at least two local worker processes that race on jobs;
7. persist observations and reject one stale fenced completion;
8. materialize archive decisions using the Phase 1A domain kernel;
9. create a pairwise gate and promotion;
10. persist approval, canary, active, and rollback transitions;
11. restart the API and worker processes;
12. read the same state and drain the remaining outbox with an idempotent sink, including a
    simulated redelivery;
13. emit a bounded evidence report derived from database queries.

The report proves control-plane behavior. It does not claim model-quality improvement or
production availability.

## Error Handling and Recovery

Errors are classified as:

- `invalid_argument`: deterministic contract or domain rejection, never retried automatically;
- `unauthenticated` or `permission_denied`: no object information disclosed;
- `not_found`: same response for absent and cross-tenant objects;
- `version_conflict`: caller must reload the current same-tenant resource;
- `idempotency_conflict`: key was bound to another request digest;
- `lease_lost`: worker must discard its result;
- `unavailable`: transient storage failure, safe to retry with the same idempotency key;
- `internal`: redacted unexpected failure with correlation ID.

SQL constraint names are mapped to typed storage errors in one module. Route handlers never inspect
database error strings. Serialization failures before commit abort the transaction. Panics are not
converted into successful receipts.

## Observability and Audit

Trace context may cross API, control, storage, worker, and outbox boundaries. Allowed span
attributes are bounded identifiers and enums:

```text
tenant_id
principal_id
experiment_id
candidate_id
job_id
promotion_id
route_id
command_outcome
job_status
pathology_where
pathology_why
```

Forbidden attributes include bearer tokens, token fingerprints, prompts, source code, patches,
raw genomes, trajectories, model output, ground truth, hidden or sealed manifests, SQL statements
with values, request or response bodies, and database connection strings.

Audit records contain actor, tenant, action, object type and ID, outcome, correlation ID, request
digest, workflow timestamp, and schema version. They do not duplicate sensitive payloads.

## Security Properties

- Default startup fails if authentication configuration is absent, unless an explicit
  loopback-only development flag is supplied.
- The development flag refuses non-loopback bind addresses.
- Database roles are separated for migration and runtime; the runtime role cannot alter schema or
  disable immutability triggers.
- All SQL values are bound parameters. Dynamic sort or table names are allowlisted enums.
- Tenant IDs are present in keys, foreign keys, unique constraints, and every repository method.
- Mutation body, collection page, JSON field, identifier, lease duration, and retry-attempt bounds
  are explicit.
- Candidate code and target repositories are never executed or mounted in Phase 1B.
- Workers receive development fixtures and digests only; hidden and sealed content remains absent.
- Outbox and audit payloads are versioned, bounded, and redacted.
- CI services use generated credentials that are not printed or committed.
- The publication scanner continues to inspect tracked and non-ignored files without printing
  matched secret values.

The threat model must be revised before Phase 1B is called a release candidate. It must cover the
new listener, authentication adapter, tenancy, PostgreSQL, jobs, leases, outbox, telemetry, and
dependency surfaces.

## Testing Strategy

### Pure unit and property tests

- tenant and typed ID validation;
- command request canonicalization and digest stability;
- role authorization matrices;
- error and problem mapping without secret reflection;
- lease state transitions and overflow bounds;
- telemetry allowlist and redaction;
- continued Phase 1A domain and protocol properties.

### PostgreSQL integration tests

Tests run against an ephemeral database and apply real migrations. They cover:

- empty-schema migration and migration idempotence;
- composite tenant foreign keys and cross-tenant denial;
- append-only update/delete rejection;
- content-address collision rejection;
- optimistic update races;
- identical and conflicting idempotent retries;
- atomic state, receipt, audit, and outbox commit;
- concurrent `SKIP LOCKED` job claims;
- lease expiry, reclaim, renewal, and stale-token rejection;
- restart recovery and pending outbox recovery;
- bounded query behavior for lineage and archive reads.

### Axum integration tests

Router tests use the real control layer and PostgreSQL repository. They cover:

- missing, invalid, and role-inappropriate bearer tokens;
- cross-tenant non-disclosure;
- content type, JSON/body limits, unknown fields, and identifier validation;
- required idempotency and expected-version inputs;
- stable status and problem mappings;
- liveness/readiness separation;
- correlation and trace propagation without forbidden attributes.

### End-to-end evidence

A deterministic orchestration test runs API, two local workers, process restart, promotion, rollback,
and outbox drain. It writes a canonical report twice and compares the bytes and digest.

## CI and Verification

Ubuntu CI adds a PostgreSQL service and runs migrations, Rust unit/integration tests, the durable
evidence test, format, Clippy with warnings denied, documentation consistency, dependency audit,
and publication scanning.

Windows CI continues to run all platform-independent crates and checks. PostgreSQL integration
tests may remain Ubuntu-only when Windows service orchestration would add no distinct invariant.
That difference must be visible in workflow names and the release report.

Generated or checked artifacts include:

- migration checksum manifest;
- versioned problem schema;
- deterministic Phase 1B evidence report;
- OpenAPI only if it is generated from the same route and request types without duplicating
  hand-written truth.

No generated artifact may contain a connection string, token, local absolute path, proxy URL,
hidden or sealed payload, raw trajectory, or model output.

## Delivery Sequence

1. Define typed control contracts, principal authorization, command outcomes, and storage ports.
2. Add PostgreSQL migrations and prove tenant, append-only, and version invariants.
3. Implement transactional experiments, candidates, lineage, receipts, audits, and outbox.
4. Implement jobs, leases, fencing, deterministic local worker, and recovery.
5. Persist observations, archive decisions, gates, approvals, and promotion transitions.
6. Expose the strict Axum API and local authentication adapter.
7. Add telemetry, durable evidence, CI, documentation, and an updated threat model.

Each sequence item must end with focused tests and a reviewable commit. Later items may depend on
earlier interfaces, but no item may weaken a database invariant to make a demo pass.

## Claim Boundary

On successful completion, AegisEvo may be described as having an implemented durable,
multi-tenant control-plane core with transactional provenance, idempotent commands, fenced worker
leases, governed promotions, deterministic recovery evidence, and a CPU-only evaluator path.

It may not be described as a production deployment, a distributed Temporal/Ray platform, a secure
arbitrary-code sandbox, a live LLM optimizer, evaluator co-evolution, or demonstrated agent-quality
improvement.
