# AegisEvo Phase 1B Durable Control Plane Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build and prove a CPU-only, PostgreSQL-backed, multi-tenant control-plane core with transactional provenance, idempotent commands, fenced worker leases, governed promotions, a strict Axum API, and deterministic recovery evidence.

**Architecture:** Keep `aegisevo-domain` pure. Add a typed `aegisevo-control` application boundary, a SQLx-backed `aegisevo-storage` adapter, a thin `aegisevo-api`, and a deterministic `aegisevo-worker`; expose them through explicit CLI commands. PostgreSQL is the only durable coordinator, and every accepted mutation commits its state, receipt, audit record, and outbox event in one transaction.

**Tech Stack:** Rust 1.97.1, Axum 0.8.9, SQLx 0.9.0 with PostgreSQL and rustls, Tokio 1.53.1, Tower HTTP 0.7.0, async-trait 0.1.91, Serde, SHA-256, Subtle 2.6.1, UUID 1.24.0, Secrecy 0.10.3, tracing 0.1.44, OpenTelemetry 0.32.x, PostgreSQL 17, Docker Compose, existing Python 3.12 contract checks.

## Global Constraints

- The complete Phase 1B demonstration is CPU-only and requires no GPU, model endpoint, target-repository write, hidden test payload, sealed test payload, or RepoAegis checkout.
- PostgreSQL is the sole durable source of truth; Temporal, Ray, NATS, ClickHouse, OpenSearch, Next.js, executable self-modification, arbitrary WASM/native candidate execution, and live model calls remain excluded.
- `aegisevo-domain` must not depend on Axum, SQLx, Tokio, or OpenTelemetry.
- Every tenant-owned primary and foreign key includes `tenant_id`; repository methods never accept a tenant-owned object ID without `TenantId`.
- Immutable fact tables reject `UPDATE` and `DELETE` in PostgreSQL, not only in Rust.
- Idempotency keys are required for mutations, contain 1-128 visible ASCII characters, and are scoped by `(tenant_id, route_id, key)`.
- JSON request bodies are limited to 1 MiB globally; unknown fields are rejected; error responses never reflect raw bodies, tokens, SQL, connection strings, prompts, patches, genomes, trajectories, hidden data, or sealed data.
- Runtime IDs use operating-system randomness; deterministic IDs and clocks are injected only in tests and evidence generation.
- Ubuntu CI runs PostgreSQL integration and durable evidence tests. Windows continues all portable kernel, contract, documentation, brand, and publication checks.
- Dependency versions above were verified from crates.io on 2026-07-31 after Context7 returned `Monthly quota exceeded`; use the exact locked versions produced by Cargo and review every lockfile change.

---

## File Structure

```text
crates/
  aegisevo-control/      typed identities, principals, authorization, commands, ports, errors
  aegisevo-storage/      SQLx migrations, PostgreSQL repositories, transaction and error mapping
  aegisevo-api/          Axum authentication, request validation, routing, problem responses
  aegisevo-worker/       deterministic evaluator, lease loop, retry classification
  aegisevo-cli/          existing CLI plus migrate, serve, worker, outbox, durable-demo commands
docs/
  evidence/              canonical Phase 1B report after the durable flow exists
  operations/            local PostgreSQL and command runbook
  release/               Phase 1B verification and claim boundary
scripts/
  check_docs.py          new evidence, migration, and publication consistency gates
```

Each new crate keeps source files below one primary responsibility. SQL stays in migrations or the storage crate; HTTP types stay in the API crate; domain decisions stay in `aegisevo-domain`.

---

### Task 1: Typed Control Contracts and Authorization

**Files:**
- Modify: `Cargo.toml`
- Create: `crates/aegisevo-control/Cargo.toml`
- Create: `crates/aegisevo-control/src/lib.rs`
- Create: `crates/aegisevo-control/src/identity.rs`
- Create: `crates/aegisevo-control/src/authz.rs`
- Create: `crates/aegisevo-control/src/command.rs`
- Create: `crates/aegisevo-control/src/error.rs`
- Create: `crates/aegisevo-control/src/ports.rs`
- Test: `crates/aegisevo-control/tests/identity.rs`
- Test: `crates/aegisevo-control/tests/authorization.rs`
- Test: `crates/aegisevo-control/tests/command.rs`

**Interfaces:**
- Produces: `TenantId`, `PrincipalId`, `ExperimentId`, `JobId`, `PromotionId`, `EventId`, `WorkerId`, `CorrelationId`, and `IdempotencyKey` validated newtypes.
- Produces: `Principal { principal_id, tenant_id, roles, token_fingerprint }`, `Role`, and `Principal::require(Role)`.
- Produces: `RequestDigest::for_json<T: Serialize>(&T)`, `Clock::now()`, and `IdSource` methods for every runtime ID type.
- Produces: `ControlError` variants `InvalidArgument`, `Unauthenticated`, `PermissionDenied`, `NotFound`, `VersionConflict`, `IdempotencyConflict`, `LeaseLost`, `Unavailable`, and `Internal`.
- Consumes: existing canonical JSON and SHA-256 behavior from `aegisevo-domain`; do not duplicate candidate identity rules.

- [ ] **Step 1: Add failing identifier and authorization tests**

```rust
#[test]
fn tenant_ids_require_prefix_and_128_bits() {
    assert!(TenantId::parse("ten_00000000000000000000000000000001").is_ok());
    assert_eq!(TenantId::parse("exp_00000000000000000000000000000001"),
               Err(ControlError::InvalidArgument("invalid tenant_id")));
}

#[test]
fn role_check_is_enforced_inside_control_types() {
    let principal = fixtures::principal([Role::Viewer]);
    assert_eq!(principal.require(Role::Operator), Err(ControlError::PermissionDenied));
}
```

- [ ] **Step 2: Run the focused tests and verify RED**

Run: `cargo test -p aegisevo-control --test identity --test authorization`

Expected: FAIL because `aegisevo-control`, `TenantId`, and `Principal` do not exist.

- [ ] **Step 3: Implement typed IDs, principals, roles, errors, clocks, and ID sources**

```rust
#[derive(Clone, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TenantId(String);

impl TenantId {
    pub fn parse(value: impl Into<String>) -> Result<Self, ControlError> {
        parse_runtime_id("tenant_id", "ten_", value.into()).map(Self)
    }
}

pub trait Clock: Send + Sync {
    fn now(&self) -> SystemTime;
}

pub trait IdSource: Send + Sync {
    fn experiment_id(&self) -> ExperimentId;
    fn job_id(&self) -> JobId;
    fn promotion_id(&self) -> PromotionId;
    fn event_id(&self) -> EventId;
    fn correlation_id(&self) -> CorrelationId;
}
```

Use UUID v4 bytes without hyphens after the prefix at runtime. Test sources return fixed sequences and fail when exhausted; they must never silently reuse an ID.

- [ ] **Step 4: Add failing request digest and idempotency tests**

```rust
#[test]
fn equivalent_structures_have_the_same_request_digest() {
    let left = json!({"expected_version": 2, "name": "experiment"});
    let right = json!({"name": "experiment", "expected_version": 2});
    assert_eq!(RequestDigest::for_json(&left).unwrap(), RequestDigest::for_json(&right).unwrap());
}

#[test]
fn idempotency_key_rejects_control_and_non_ascii_characters() {
    assert!(IdempotencyKey::parse("retry-01").is_ok());
    assert!(IdempotencyKey::parse("line\nfeed").is_err());
    assert!(IdempotencyKey::parse("演化").is_err());
}
```

- [ ] **Step 5: Run the digest tests and verify RED**

Run: `cargo test -p aegisevo-control --test command`

Expected: FAIL because canonical request digests and bounded idempotency keys are missing.

- [ ] **Step 6: Implement canonical request digest and command metadata**

```rust
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommandContext {
    pub principal: Principal,
    pub route_id: RouteId,
    pub idempotency_key: IdempotencyKey,
    pub correlation_id: CorrelationId,
    pub request_digest: RequestDigest,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoredCommandResponse {
    pub status: u16,
    pub body: serde_json::Value,
}
```

Canonicalize objects recursively by sorted UTF-8 keys and reject non-finite values before hashing. Cap stored response bodies at 64 KiB.

- [ ] **Step 7: Run all control and existing workspace tests**

Run: `cargo test -p aegisevo-control && cargo test --workspace`

Expected: PASS, including the unchanged Phase 1A test count.

- [ ] **Step 8: Commit Task 1**

```bash
git add Cargo.toml Cargo.lock crates/aegisevo-control
git commit -m "feat: define durable control contracts"
```

---

### Task 2: PostgreSQL Schema and Enforced Invariants

**Files:**
- Modify: `Cargo.toml`
- Create: `crates/aegisevo-storage/Cargo.toml`
- Create: `crates/aegisevo-storage/src/lib.rs`
- Create: `crates/aegisevo-storage/src/migrate.rs`
- Create: `crates/aegisevo-storage/src/error.rs`
- Create: `crates/aegisevo-storage/migrations/0001_phase_1b.sql`
- Create: `crates/aegisevo-storage/migrations/0002_runtime_privileges.sql`
- Create: `crates/aegisevo-storage/tests/common/mod.rs`
- Create: `crates/aegisevo-storage/tests/migrations.rs`
- Create: `crates/aegisevo-storage/tests/invariants.rs`

**Interfaces:**
- Produces: `PgStore::connect(database_url: SecretString)`, `PgStore::migrate()`, and `StorageError` mapped by known SQLSTATE/constraint name.
- Produces: schema version `phase-1b/v1` and SHA-256 migration checksum exposed by `migration_status()`.
- Consumes: all IDs from `aegisevo-control`; SQL never receives unvalidated public strings for identifiers or enum values.

- [ ] **Step 1: Add a PostgreSQL integration feature and failing migration tests**

```rust
#[sqlx::test(migrations = "./migrations")]
async fn empty_database_reaches_exact_schema_version(pool: PgPool) {
    let version: String = sqlx::query_scalar(
        "SELECT schema_version FROM schema_metadata WHERE singleton = TRUE"
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(version, "phase-1b/v1");
}

#[sqlx::test(migrations = "./migrations")]
async fn every_tenant_owned_table_has_tenant_id(pool: PgPool) {
    let missing = tenant_tables_without_tenant_id(&pool).await.unwrap();
    assert!(missing.is_empty(), "missing tenant_id: {missing:?}");
}
```

Gate these tests with feature `postgres-integration`. Require `DATABASE_URL` only when the feature is used.

- [ ] **Step 2: Run migration tests and verify RED**

Run: `cargo test -p aegisevo-storage --features postgres-integration --test migrations`

Expected: FAIL because the crate and migration do not exist.

- [ ] **Step 3: Create all Phase 1B tables with composite tenant keys**

The migration must create exactly these tenant-owned tables: `principals`, `experiments`, `candidates`, `lineage_edges`, `evaluation_observations`, `archive_entries`, `gate_decisions`, `approval_records`, `promotion_heads`, `promotion_transitions`, `evaluation_jobs`, `command_receipts`, `audit_records`, `outbox_events`, and `outbox_deliveries`. `tenants` and `schema_metadata` are global bootstrap tables.

```sql
CREATE TABLE experiments (
    tenant_id text NOT NULL,
    experiment_id text NOT NULL,
    name text NOT NULL CHECK (octet_length(name) BETWEEN 1 AND 200),
    target_id text NOT NULL,
    target_commit char(40) NOT NULL,
    status text NOT NULL CHECK (status IN ('created', 'running', 'closed')),
    version bigint NOT NULL DEFAULT 0 CHECK (version >= 0),
    created_at timestamptz NOT NULL,
    PRIMARY KEY (tenant_id, experiment_id),
    FOREIGN KEY (tenant_id) REFERENCES tenants(tenant_id)
);

CREATE TABLE candidates (
    tenant_id text NOT NULL,
    candidate_id char(69) NOT NULL,
    experiment_id text NOT NULL,
    canonical_genome jsonb NOT NULL CHECK (octet_length(canonical_genome::text) <= 262144),
    genome_digest char(64) NOT NULL,
    created_at timestamptz NOT NULL,
    PRIMARY KEY (tenant_id, candidate_id),
    FOREIGN KEY (tenant_id, experiment_id)
      REFERENCES experiments(tenant_id, experiment_id)
);
```

All foreign keys between tenant-owned tables must repeat `tenant_id`. Add bounded checks for identifiers, JSON, lease duration, attempt count, status enums, and versions.

- [ ] **Step 4: Add failing append-only and cross-tenant tests**

```rust
#[sqlx::test(migrations = "./migrations")]
async fn immutable_rows_reject_update_and_delete(pool: PgPool) {
    let fixture = insert_candidate_fixture(&pool, "ten_00000000000000000000000000000001").await;
    assert_sqlstate(update_candidate(&pool, &fixture).await, "55000");
    assert_sqlstate(delete_candidate(&pool, &fixture).await, "55000");
}

#[sqlx::test(migrations = "./migrations")]
async fn cross_tenant_foreign_key_is_impossible(pool: PgPool) {
    let result = insert_cross_tenant_lineage(&pool).await;
    assert_sqlstate(result, "23503");
}
```

- [ ] **Step 5: Run invariant tests and verify RED**

Run: `cargo test -p aegisevo-storage --features postgres-integration --test invariants`

Expected: FAIL until triggers and composite foreign keys reject the writes.

- [ ] **Step 6: Add append-only triggers and schema compatibility checks**

```sql
CREATE FUNCTION reject_immutable_change() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  RAISE EXCEPTION 'immutable table % rejects %', TG_TABLE_NAME, TG_OP
    USING ERRCODE = '55000';
END;
$$;

CREATE TRIGGER candidates_are_immutable
BEFORE UPDATE OR DELETE ON candidates
FOR EACH ROW EXECUTE FUNCTION reject_immutable_change();
```

Apply equivalent triggers to lineage, observations, gate decisions, approvals, transitions, audits, and immutable outbox events. `PgStore::migrate()` must reject a `schema_metadata` version or checksum it does not recognize.

Create a `NOLOGIN` database role named `aegisevo_runtime`, grant it only the table/sequence operations required by the runtime repositories, and explicitly revoke schema creation, migration-table mutation, trigger alteration, and function replacement. Production deployments grant this role to a separately provisioned login; the repository never stores that login password.

- [ ] **Step 7: Verify migrations and invariants**

Add a `SET ROLE aegisevo_runtime` test proving the runtime can execute repository DML but cannot run `ALTER TABLE`, disable a trigger, mutate `schema_metadata`, update/delete immutable facts, or replace `reject_immutable_change()`.

Run: `cargo test -p aegisevo-storage --features postgres-integration --test migrations --test invariants`

Expected: PASS with real PostgreSQL; a second migration call makes no changes.

- [ ] **Step 8: Commit Task 2**

```bash
git add Cargo.toml Cargo.lock crates/aegisevo-storage
git commit -m "feat: enforce durable storage invariants"
```

---

### Task 3: Transactional Experiments, Candidates, Receipts, Audit, and Outbox

**Files:**
- Modify: `crates/aegisevo-control/src/ports.rs`
- Modify: `crates/aegisevo-control/src/command.rs`
- Create: `crates/aegisevo-control/src/experiment.rs`
- Create: `crates/aegisevo-storage/src/command.rs`
- Create: `crates/aegisevo-storage/src/experiment.rs`
- Create: `crates/aegisevo-storage/src/outbox.rs`
- Test: `crates/aegisevo-control/tests/experiment.rs`
- Test: `crates/aegisevo-storage/tests/commands.rs`
- Test: `crates/aegisevo-storage/tests/concurrency.rs`

**Interfaces:**
- Produces: `CreateExperiment`, `AddCandidate`, `ExperimentView`, and `CandidateView` with `#[serde(deny_unknown_fields)]`.
- Produces: `PgStore::create_experiment`, `PgStore::get_experiment`, `PgStore::add_candidate`, `PgStore::get_candidate`, and bounded lineage queries.
- Produces: `execute_idempotent` transaction wrapper returning either the stored response or one newly committed response.
- Produces: immutable `AuditRecord` and `OutboxEvent` payloads containing bounded IDs, enums, digest, correlation ID, schema version, and timestamps only.

- [ ] **Step 1: Write failing authorization and domain-command tests**

```rust
#[tokio::test]
async fn viewer_cannot_create_experiment() {
    let service = fixture_service();
    let error = service.create_experiment(viewer_context(), fixture_command()).await.unwrap_err();
    assert_eq!(error, ControlError::PermissionDenied);
}

#[test]
fn create_experiment_rejects_mutable_target_descriptors() {
    let command = CreateExperiment { target_commit: "main".into(), ..fixture_command() };
    assert_eq!(command.validate(), Err(ControlError::InvalidArgument("target_commit must be a full SHA-1")));
}
```

- [ ] **Step 2: Run focused control tests and verify RED**

Run: `cargo test -p aegisevo-control --test experiment`

Expected: FAIL because the use case is absent.

- [ ] **Step 3: Implement the control use case and storage port**

```rust
#[async_trait]
pub trait ExperimentRepository: Send + Sync {
    async fn create_experiment(
        &self,
        context: &CommandContext,
        command: &CreateExperiment,
    ) -> Result<CommandResult<ExperimentView>, ControlError>;
    async fn get_experiment(
        &self,
        tenant_id: &TenantId,
        experiment_id: &ExperimentId,
    ) -> Result<ExperimentView, ControlError>;
}
```

The service validates role and request before calling the port. The PostgreSQL adapter owns all transaction and retry semantics.

- [ ] **Step 4: Write failing idempotency and atomicity integration tests**

```rust
#[sqlx::test(migrations = "./migrations")]
async fn identical_retry_returns_original_response(pool: PgPool) {
    let store = seeded_store(pool).await;
    let first = store.create_experiment(&context("same-key"), &command()).await.unwrap();
    let second = store.create_experiment(&context("same-key"), &command()).await.unwrap();
    assert_eq!(first, second);
    assert_eq!(count_experiments(&store).await, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn conflicting_retry_has_no_partial_effects(pool: PgPool) {
    let store = seeded_store(pool).await;
    store.create_experiment(&context("bound-key"), &command()).await.unwrap();
    let error = store.create_experiment(&context("bound-key"), &different_command()).await.unwrap_err();
    assert_eq!(error, ControlError::IdempotencyConflict);
    assert_eq!(counts(&store).await, Counts { experiments: 1, receipts: 1, audits: 1, events: 1 });
}
```

- [ ] **Step 5: Run storage command tests and verify RED**

Run: `cargo test -p aegisevo-storage --features postgres-integration --test commands`

Expected: FAIL because the transaction wrapper and repositories are absent.

- [ ] **Step 6: Implement receipt locking and the mutation transaction**

Use one SQLx transaction. Insert the incomplete receipt with `ON CONFLICT DO NOTHING`, then select it `FOR UPDATE`. Match digest or return `IdempotencyConflict`; if complete, decode the bounded stored response. For a new command, insert state, audit, and outbox, update the receipt response, then commit.

```sql
UPDATE experiments
SET status = $4, version = version + 1
WHERE tenant_id = $1 AND experiment_id = $2 AND version = $3
RETURNING version;
```

When zero rows are returned, perform a same-tenant existence query inside the transaction. Map absent/cross-tenant to identical `NotFound`; map same-tenant stale version to `VersionConflict`.

- [ ] **Step 7: Prove concurrent winners and rollback atomicity**

Add tests in `concurrency.rs` that synchronize two tasks on a barrier. One expected-version mutation wins and one returns `VersionConflict`; one same-key command creates effects and the other returns the stored response. Force a serialization failure before receipt completion and assert zero state/audit/outbox/receipt rows remain.

Run: `cargo test -p aegisevo-storage --features postgres-integration --test commands --test concurrency`

Expected: PASS repeatedly with exactly one winner.

- [ ] **Step 8: Commit Task 3**

```bash
git add crates/aegisevo-control crates/aegisevo-storage
git commit -m "feat: add transactional experiment commands"
```

---

### Task 4: Evaluation Jobs, Fenced Leases, and Outbox Delivery

**Files:**
- Create: `crates/aegisevo-control/src/job.rs`
- Modify: `crates/aegisevo-control/src/ports.rs`
- Create: `crates/aegisevo-storage/src/job.rs`
- Modify: `crates/aegisevo-storage/src/outbox.rs`
- Test: `crates/aegisevo-control/tests/job.rs`
- Test: `crates/aegisevo-storage/tests/leases.rs`
- Test: `crates/aegisevo-storage/tests/outbox.rs`

**Interfaces:**
- Produces: `CreateEvaluationJob`, `ClaimJob`, `RenewLease`, `CompleteJob`, `LeasedJob`, `JobStatus`, and `LeaseToken(u64)`.
- Produces: `PgStore::enqueue_job`, `claim_job`, `renew_lease`, `complete_job`, `claim_outbox`, and `ack_outbox`.
- Guarantees: lease time is read once from PostgreSQL per transaction; completion requires tenant, job, worker, fencing token, expected version, and an unexpired current lease.

- [ ] **Step 1: Add failing lease validation tests**

```rust
#[test]
fn lease_duration_and_attempts_are_bounded() {
    assert!(ClaimJob::new(worker(), Duration::from_secs(30)).is_ok());
    assert!(ClaimJob::new(worker(), Duration::ZERO).is_err());
    assert!(ClaimJob::new(worker(), Duration::from_secs(3_601)).is_err());
}

#[test]
fn fencing_token_overflow_is_rejected() {
    assert_eq!(LeaseToken(u64::MAX).next(), Err(ControlError::LeaseLost));
}
```

- [ ] **Step 2: Run job unit tests and verify RED**

Run: `cargo test -p aegisevo-control --test job`

Expected: FAIL because job and lease types are missing.

- [ ] **Step 3: Implement bounded job commands and states**

Allow `queued`, `leased`, `completed`, and `failed`. Maximum attempts are 1-100; lease duration is 1-3600 seconds. A worker can produce observation evidence but cannot call archive or promotion ports.

- [ ] **Step 4: Add failing concurrent claim, expiry, and stale completion tests**

```rust
#[sqlx::test(migrations = "./migrations")]
async fn two_claimers_receive_distinct_jobs(pool: PgPool) {
    let store = store_with_jobs(pool, 2).await;
    let (left, right) = tokio::join!(store.claim_job(&claim("worker-a")), store.claim_job(&claim("worker-b")));
    assert_ne!(left.unwrap().job_id, right.unwrap().job_id);
}

#[sqlx::test(migrations = "./migrations")]
async fn reclaimed_job_rejects_old_fencing_token(pool: PgPool) {
    let clock = DeterministicDbClock::new();
    let first = claim_fixture(&pool, &clock, "worker-a").await;
    clock.advance(Duration::from_secs(31)).await;
    let second = claim_fixture(&pool, &clock, "worker-b").await;
    assert!(second.fencing_token > first.fencing_token);
    assert_eq!(complete(&pool, first).await.unwrap_err(), ControlError::LeaseLost);
}
```

- [ ] **Step 5: Run lease tests and verify RED**

Run: `cargo test -p aegisevo-storage --features postgres-integration --test leases`

Expected: FAIL until `SKIP LOCKED`, expiry, and fencing predicates exist.

- [ ] **Step 6: Implement claim, renewal, completion, and outbox fencing**

```sql
WITH eligible AS (
  SELECT tenant_id, job_id
  FROM evaluation_jobs
  WHERE tenant_id = $1
    AND attempts < max_attempts
    AND (status = 'queued' OR (status = 'leased' AND lease_expires_at <= transaction_timestamp()))
  ORDER BY created_at, job_id
  FOR UPDATE SKIP LOCKED
  LIMIT 1
)
UPDATE evaluation_jobs AS jobs
SET status = 'leased', worker_id = $2,
    fencing_token = fencing_token + 1,
    lease_expires_at = transaction_timestamp() + $3::interval,
    attempts = attempts + 1, version = version + 1
FROM eligible
WHERE jobs.tenant_id = eligible.tenant_id AND jobs.job_id = eligible.job_id
RETURNING jobs.*;
```

Use equivalent fencing predicates for renew/complete and outbox acknowledgment. PostgreSQL constraints must reject signed overflow before it becomes wraparound.

- [ ] **Step 7: Prove at-least-once outbox recovery**

Add tests that claim, expire, redeliver, and acknowledge one event. Event payload and event ID remain immutable; only delivery attempt, visibility deadline, worker, fence, and acknowledgment state change.

Run: `cargo test -p aegisevo-storage --features postgres-integration --test leases --test outbox`

Expected: PASS, including simulated process restart using a new pool.

- [ ] **Step 8: Commit Task 4**

```bash
git add crates/aegisevo-control crates/aegisevo-storage
git commit -m "feat: add fenced durable work queues"
```

---

### Task 5: Durable Evidence, Archive, Gates, and Governed Promotion

**Files:**
- Create: `crates/aegisevo-control/src/evaluation.rs`
- Create: `crates/aegisevo-control/src/promotion.rs`
- Modify: `crates/aegisevo-control/src/ports.rs`
- Create: `crates/aegisevo-storage/src/evaluation.rs`
- Create: `crates/aegisevo-storage/src/promotion.rs`
- Test: `crates/aegisevo-control/tests/promotion.rs`
- Test: `crates/aegisevo-storage/tests/evidence.rs`
- Test: `crates/aegisevo-storage/tests/promotions.rs`

**Interfaces:**
- Produces: `SubmitObservation`, `MaterializeArchive`, `CreatePromotion`, `ApprovePromotion`, and `TransitionPromotion`.
- Consumes: `EvaluationObservation`, `QualityArchive`, `PairwiseDecision`, and `PromotionRecord` from `aegisevo-domain`; storage never reimplements these decisions in SQL.
- Produces: tenant-scoped immutable observations, gate decisions, approval records, transitions, plus versioned archive and promotion heads.

- [ ] **Step 1: Add failing control tests for role separation and gate binding**

```rust
#[tokio::test]
async fn evaluator_cannot_approve_or_transition_promotion() {
    let service = fixture_service();
    assert_eq!(service.approve(evaluator_context(), approval()).await.unwrap_err(), ControlError::PermissionDenied);
    assert_eq!(service.transition(evaluator_context(), transition()).await.unwrap_err(), ControlError::PermissionDenied);
}

#[test]
fn promotion_command_binds_candidate_target_evaluator_and_gate() {
    let command = create_promotion_fixture().with_gate(other_gate_id());
    assert_eq!(command.validate_against(&decision_fixture()), Err(ControlError::InvalidArgument("gate binding mismatch")));
}
```

- [ ] **Step 2: Run promotion control tests and verify RED**

Run: `cargo test -p aegisevo-control --test promotion`

Expected: FAIL because durable promotion use cases do not exist.

- [ ] **Step 3: Implement control orchestration over pure domain decisions**

The control service loads same-tenant records, validates role and binding, invokes the existing domain archive/statistics/promotion code, then passes immutable facts and the new head to one storage transaction. A failing statistical gate or safety veto never creates challenger/canary/active transitions.

- [ ] **Step 4: Add failing persistence and optimistic-concurrency tests**

```rust
#[sqlx::test(migrations = "./migrations")]
async fn stale_promotion_transition_writes_nothing(pool: PgPool) {
    let store = seeded_promotion_store(pool).await;
    let error = store.transition_promotion(&context("stale"), &transition_with_version(0)).await.unwrap_err();
    assert_eq!(error, ControlError::VersionConflict);
    assert_eq!(transition_count(&store).await, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn update_delete_of_observation_gate_approval_and_transition_is_rejected(pool: PgPool) {
    let store = persisted_flow(pool).await;
    assert_all_immutable_mutations_rejected(&store).await;
}
```

- [ ] **Step 5: Run evidence and promotion storage tests and verify RED**

Run: `cargo test -p aegisevo-storage --features postgres-integration --test evidence --test promotions`

Expected: FAIL until the repositories and transactions exist.

- [ ] **Step 6: Implement immutable evidence and versioned heads**

Persist only schema-versioned bounded metrics, pathology enums, verifier outcomes, safety findings, and content digests. Do not persist raw trajectories, prompts, source, model output, hidden cases, or sealed cases. Archive replacement and promotion transition each update a versioned head and append facts/audit/outbox in the same idempotent transaction.

- [ ] **Step 7: Verify restart, cross-tenant non-disclosure, and deterministic replay**

Create one pool/store, persist the flow, drop it, create a new pool/store, and assert identical bounded views. Querying each ID through another tenant must return `NotFound` and the same serialized API-safe error data as an absent ID.

Run: `cargo test -p aegisevo-storage --features postgres-integration --test evidence --test promotions`

Expected: PASS with promotion history `evaluated -> challenger -> canary -> active -> rolled_back` only for a passing bound gate and approval.

- [ ] **Step 8: Commit Task 5**

```bash
git add crates/aegisevo-control crates/aegisevo-storage
git commit -m "feat: persist governed evolution decisions"
```

---

### Task 6: Strict Axum API and Local Authentication Adapter

**Files:**
- Modify: `Cargo.toml`
- Create: `crates/aegisevo-api/Cargo.toml`
- Create: `crates/aegisevo-api/src/lib.rs`
- Create: `crates/aegisevo-api/src/auth.rs`
- Create: `crates/aegisevo-api/src/problem.rs`
- Create: `crates/aegisevo-api/src/routes.rs`
- Create: `crates/aegisevo-api/src/state.rs`
- Create: `crates/aegisevo-api/src/telemetry.rs`
- Modify: `crates/aegisevo-protocol/src/lib.rs`
- Modify: `crates/aegisevo-protocol/tests/schema.rs`
- Create: `contracts/v1/problem.schema.json`
- Test: `crates/aegisevo-api/tests/auth.rs`
- Test: `crates/aegisevo-api/tests/problems.rs`
- Test: `crates/aegisevo-api/tests/routes.rs`

**Interfaces:**
- Produces: `build_router(ApiState) -> Router`, `LocalTokenAuthenticator`, and `Problem` with content type `application/problem+json`.
- Produces: deterministic `contracts/v1/problem.schema.json` from the Rust `Problem` wire type; schema regeneration remains byte-for-byte checked by CI.
- Consumes: control services and ports; handlers contain no archive, statistical, lease, or promotion policy.
- Exposes: the exact routes listed in the Phase 1B design, plus `/health/live` and `/health/ready`.

- [ ] **Step 1: Add failing authentication and problem-contract tests**

```rust
#[tokio::test]
async fn missing_token_is_bounded_unauthenticated_problem() {
    let response = app().oneshot(request("GET", "/v1/experiments/exp_00000000000000000000000000000001")).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(response.headers()[CONTENT_TYPE], "application/problem+json");
    let body = problem_body(response).await;
    assert_eq!(body.code, "unauthenticated");
    assert!(!body.serialized().contains("token"));
}

#[tokio::test]
async fn cross_tenant_and_absent_objects_have_identical_problems() {
    assert_eq!(problem_for(cross_tenant_request()).await, problem_for(absent_request()).await);
}
```

- [ ] **Step 2: Run API tests and verify RED**

Run: `cargo test -p aegisevo-api --test auth --test problems`

Expected: FAIL because the API crate does not exist.

- [ ] **Step 3: Implement constant-time local token authentication and typed problems**

```rust
#[derive(Clone, Debug, Serialize)]
pub struct Problem {
    pub type_uri: &'static str,
    pub title: &'static str,
    pub status: u16,
    pub code: &'static str,
    pub correlation_id: CorrelationId,
}
```

Configuration accepts only SHA-256 token digests and principal metadata. Compare digests with `subtle::ConstantTimeEq`. Never store or log raw bearer values. Missing auth configuration fails startup unless an explicit development flag is set, and that flag rejects non-loopback bind addresses.

- [ ] **Step 4: Add failing route-limit and idempotency tests**

```rust
#[tokio::test]
async fn mutations_require_json_and_idempotency_key() {
    assert_problem(post_experiment_without_content_type().await, 415, "unsupported_media_type");
    assert_problem(post_experiment_without_key().await, 400, "missing_idempotency_key");
}

#[tokio::test]
async fn oversized_or_unknown_json_is_rejected_without_reflection() {
    assert_problem(post_body(1_048_577).await, 413, "body_too_large");
    let problem = post_json(json!({"name":"x", "unexpected":"secret-value"})).await;
    assert_eq!(problem.code, "invalid_argument");
    assert!(!problem.serialized().contains("secret-value"));
}
```

- [ ] **Step 5: Run route tests and verify RED**

Run: `cargo test -p aegisevo-api --test routes`

Expected: FAIL until body limits, headers, strict DTOs, and route mapping exist.

- [ ] **Step 6: Implement the router and complete route table**

Use `DefaultBodyLimit::max(1_048_576)`, strict Serde DTOs, a correlation middleware, explicit `Idempotency-Key`, bearer auth, and typed control error mapping. Liveness always reports process health; readiness queries migration compatibility and PostgreSQL availability.

Export the problem schema from `aegisevo-protocol` using the same deterministic writer as the existing schemas. The schema requires `type_uri`, `title`, `status`, `code`, and `correlation_id`, denies unknown fields, and contains no stack, SQL, or request-body fields.

- [ ] **Step 7: Run API integration tests with PostgreSQL**

Create two routers backed by independent pools. Race the same expected-version mutation and the same idempotency key through both routers; assert one deterministic state transition and identical stored responses. Race two worker claim requests through separate routers; assert distinct jobs or one `not_found` when only one job exists, never duplicate leases.

Run: `cargo test -p aegisevo-api --features postgres-integration`

Expected: PASS for auth, RBAC, content type, limits, unknown fields, idempotency, versions, cross-tenant non-disclosure, correlation IDs, and live/ready separation.

- [ ] **Step 8: Commit Task 6**

```bash
git add Cargo.toml Cargo.lock crates/aegisevo-api
git commit -m "feat: expose the durable control API"
```

---

### Task 7: Deterministic Worker, CLI Commands, and Durable Demo

**Files:**
- Modify: `Cargo.toml`
- Create: `crates/aegisevo-worker/Cargo.toml`
- Create: `crates/aegisevo-worker/src/lib.rs`
- Create: `crates/aegisevo-worker/src/evaluator.rs`
- Create: `crates/aegisevo-worker/src/runner.rs`
- Modify: `crates/aegisevo-cli/Cargo.toml`
- Modify: `crates/aegisevo-cli/src/main.rs`
- Create: `crates/aegisevo-cli/src/durable.rs`
- Create: `crates/aegisevo-cli/tests/durable_cli.rs`
- Create: `crates/aegisevo-storage/tests/durable_flow.rs`
- Create: `deploy/phase-1b/docker-compose.yml`
- Create: `docs/evidence/phase-1b-durable-demo.json`

**Interfaces:**
- Produces: `DeterministicEvaluator::evaluate(LeasedJob) -> EvaluationObservation` using existing development fixtures only.
- Produces: worker `run_once`, bounded renewal, completion, and retry classification.
- Adds CLI commands: `database migrate`, `database bootstrap`, `api serve`, `worker run`, `outbox drain`, and `durable-demo`.
- Produces: canonical `DurableDemoReport` derived from PostgreSQL queries, not in-memory counters.

- [ ] **Step 1: Add failing worker boundary tests**

```rust
#[tokio::test]
async fn worker_can_submit_observation_but_cannot_promote() {
    let worker = fixture_worker();
    let result = worker.run_once().await.unwrap();
    assert!(matches!(result, WorkerOutcome::Completed { .. }));
    assert_eq!(worker.capabilities(), &[WorkerCapability::EvaluateDevelopmentFixture]);
}

#[test]
fn deterministic_evaluator_reads_no_environment_or_repository() {
    let observation = DeterministicEvaluator::default().evaluate(fixture_job()).unwrap();
    assert_eq!(observation, expected_fixture_observation());
}
```

- [ ] **Step 2: Run worker tests and verify RED**

Run: `cargo test -p aegisevo-worker`

Expected: FAIL because the worker crate is absent.

- [ ] **Step 3: Implement the local evaluator and fenced runner**

The runner claims one job, evaluates only the embedded Phase 1A development fixture contract, renews only when bounded work requires it, and completes with the exact tenant/job/worker/token/version returned by the lease. `LeaseLost` discards the result without retrying completion.

- [ ] **Step 4: Add failing CLI and end-to-end recovery tests**

```rust
#[tokio::test]
async fn durable_demo_survives_restart_and_is_byte_reproducible() {
    let first = run_durable_flow(fresh_database()).await;
    let second = run_durable_flow(fresh_database()).await;
    assert_eq!(first.canonical_bytes(), second.canonical_bytes());
    assert!(first.stale_completion_rejected);
    assert!(first.outbox_redelivery_deduplicated);
    assert_eq!(first.worker_count, 2);
}

#[test]
fn output_refuses_overwrite_without_force() {
    let output = existing_temp_file();
    durable_demo_command(&output).assert().failure();
}
```

- [ ] **Step 5: Run durable flow tests and verify RED**

Run: `cargo test -p aegisevo-storage --features postgres-integration --test durable_flow && cargo test -p aegisevo-cli --test durable_cli`

Expected: FAIL until commands and orchestration are wired.

- [ ] **Step 6: Implement CLI configuration and the complete durable flow**

All database commands require `AEGISEVO_DATABASE_URL` in process environment, immediately wrap it in `secrecy::SecretString`, and never print it. Auth token digests and principal bindings come from a separate bounded JSON process value used only for local/CI evidence. `database bootstrap` inserts tenant/principal/role metadata and token digests idempotently without accepting raw tokens. `api serve` requires explicit bind address and fails closed under missing auth. `outbox drain` requires an explicit output path and uses create-new semantics unless `--force` is supplied.

Add a local Compose profile with PostgreSQL 17 bound only to loopback, a named data volume, a health check, and no committed real credential. The runbook supplies an operator-chosen process-local password and `AEGISEVO_DATABASE_URL`; Compose interpolation fails when the password variable is absent.

- [ ] **Step 7: Generate and byte-compare Phase 1B evidence**

Run twice against fresh databases:

```bash
cargo run -p aegisevo-cli -- durable-demo --output /tmp/phase-1b-a.json
cargo run -p aegisevo-cli -- durable-demo --output /tmp/phase-1b-b.json
cmp /tmp/phase-1b-a.json /tmp/phase-1b-b.json
```

The report records counts and booleans for tenant isolation, idempotent replay, version race, two-worker lease race, stale fence rejection, restart recovery, outbox redelivery, governed promotion, rollback, and bounded telemetry. It records no connection string, token, local path, proxy URL, prompt, source, patch body, raw genome, trajectory, hidden data, sealed data, or model output.

- [ ] **Step 8: Commit Task 7**

```bash
git add Cargo.toml Cargo.lock crates/aegisevo-worker crates/aegisevo-cli crates/aegisevo-storage/tests/durable_flow.rs docs/evidence/phase-1b-durable-demo.json
git commit -m "feat: prove durable CPU-only evolution flow"
```

---

### Task 8: Telemetry, CI, Security Review, and Release Evidence

**Files:**
- Modify: `crates/aegisevo-api/src/telemetry.rs`
- Modify: `crates/aegisevo-worker/src/runner.rs`
- Create: `crates/aegisevo-control/src/telemetry.rs`
- Test: `crates/aegisevo-control/tests/telemetry.rs`
- Test: `crates/aegisevo-api/tests/telemetry.rs`
- Modify: `.github/workflows/ci.yml`
- Modify: `scripts/check_docs.py`
- Modify: `README.md`
- Modify: `docs/architecture.md`
- Modify: `docs/threat-model.md`
- Create: `docs/operations/phase-1b-local.md`
- Create: `docs/release/phase-1b-report.md`

**Interfaces:**
- Produces: `TelemetryEvent` with an explicit attribute allowlist and bounded enum/ID values.
- Produces: deterministic in-memory exporter assertions; runtime exporter remains optional and fail-closed for unsafe configuration.
- Produces: Ubuntu PostgreSQL CI and portable Windows CI with visible job names.

- [ ] **Step 1: Add failing telemetry allowlist tests**

```rust
#[test]
fn telemetry_rejects_forbidden_attribute_names() {
    for name in ["bearer_token", "token_fingerprint", "prompt", "source", "patch", "genome", "trajectory", "model_output", "ground_truth", "database_url", "request_body", "response_body"] {
        assert_eq!(TelemetryAttribute::new(name, "value"), Err(TelemetryError::ForbiddenAttribute));
    }
}

#[tokio::test]
async fn request_span_contains_only_bounded_allowed_attributes() {
    let spans = capture_request_span(valid_request()).await;
    assert_eq!(spans[0].attribute_names(), &["tenant_id", "principal_id", "route_id", "command_outcome"]);
}
```

- [ ] **Step 2: Run telemetry tests and verify RED**

Run: `cargo test -p aegisevo-control --test telemetry && cargo test -p aegisevo-api --test telemetry`

Expected: FAIL until the allowlist and deterministic exporter exist.

- [ ] **Step 3: Implement bounded telemetry at control-plane boundaries**

Allow only: `tenant_id`, `principal_id`, `experiment_id`, `candidate_id`, `job_id`, `promotion_id`, `route_id`, `command_outcome`, `job_status`, `pathology_where`, and `pathology_why`. Cap every value at 128 visible ASCII characters. Do not install SQL statement value capture or request/response body layers.

- [ ] **Step 4: Extend documentation and publication tests before editing claims**

Add tests to `scripts/check_docs.py` that require the Phase 1B evidence keys and reject connection strings, bearer configuration, private proxy endpoints, absolute user paths, hidden/sealed directory payloads, raw trajectories, and oversized reports. The script must report path and finding category only, never matched values.

Run: `python scripts/check_docs.py`

Expected: FAIL because README, architecture, threat model, runbook, release report, and Phase 1B evidence consistency are not yet aligned.

- [ ] **Step 5: Update CI with platform-explicit gates**

Ubuntu job:

```yaml
services:
  postgres:
    image: postgres:17-bookworm
    env:
      POSTGRES_USER: aegisevo_ci
      POSTGRES_PASSWORD: ci-generated-placeholder
      POSTGRES_DB: aegisevo_ci
    options: >-
      --health-cmd "pg_isready -U aegisevo_ci -d aegisevo_ci"
      --health-interval 5s --health-timeout 5s --health-retries 10
env:
  DATABASE_URL: postgresql://aegisevo_ci:ci-generated-placeholder@localhost:5432/aegisevo_ci
```

Pin checkout to `actions/checkout@d23441a48e516b6c34aea4fa41551a30e30af803` and Python setup to `actions/setup-python@ece7cb06caefa5fff74198d8649806c4678c61a1`; retain readable comments naming v6. Run portable workspace tests on both operating systems. Run `--features postgres-integration`, migration tests, API integration, and durable flow only on Ubuntu. Keep Ruff, mypy, contract regeneration, brand validation, documentation, privacy scan, cargo audit, and pip audit gates.

- [ ] **Step 6: Update architecture, operations, threat model, release evidence, and README**

Document only behavior proven by tests and the canonical evidence report. Replace Phase 1A's no-listener assumptions with Phase 1B trust boundaries for the API listener, local token adapter, principals/roles, tenant-scoped PostgreSQL, leases, outbox, telemetry, and dependency surface. Preserve explicit exclusions and the statement that RepoAegis remains an external immutable descriptor.

- [ ] **Step 7: Run the complete release gate**

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
cargo test -p aegisevo-storage --features postgres-integration
cargo test -p aegisevo-api --features postgres-integration
python -m ruff check python scripts
python -m mypy python/aegisevo_evaluator scripts/check_docs.py scripts/build_brand_assets.py scripts/validate_logo_assets.py
python -m pytest python/tests -q
cargo run -p aegisevo-cli -- contracts export --output .generated-contracts
python scripts/validate_logo_assets.py docs/brand
python scripts/check_docs.py --generated-contracts .generated-contracts
python scripts/check_docs.py
cargo audit
python -m pip_audit python --strict --progress-spinner off
```

Expected: all commands exit 0; Phase 1A evidence/contracts remain byte-compatible; Phase 1B report regenerates byte-for-byte; publication scan reports no finding values.

- [ ] **Step 8: Request code review and address all Critical/Important findings**

Review the full range from the plan commit to Phase 1B head. Require explicit assessment of tenant keys, append-only triggers, transaction atomicity, receipt locking, expected versions, lease fencing, cross-tenant non-disclosure, telemetry allowlist, secret handling, CI coverage, and claim accuracy.

- [ ] **Step 9: Commit Task 8**

```bash
git add .github README.md docs scripts crates Cargo.toml Cargo.lock
git commit -m "docs: publish phase 1b verification evidence"
```

---

## Self-Review Checklist

- [ ] Every success criterion in `docs/superpowers/specs/2026-07-31-phase-1b-durable-control-plane-design.md` maps to a task and an executable test.
- [ ] No task introduces Temporal, Ray, NATS, ClickHouse, OpenSearch, Next.js, live model calls, arbitrary candidate execution, hidden payload mounting, sealed payload mounting, or RepoAegis source access.
- [ ] All type and method names consumed by later tasks are defined by an earlier task.
- [ ] Every production behavior begins with a focused failing test and a recorded expected failure reason.
- [ ] Each task ends with an independently reviewable commit and no unrelated refactor.
- [ ] The final claim remains a durable multi-tenant control-plane core, not a production deployment or demonstrated agent-quality improvement.
