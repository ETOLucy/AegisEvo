# Phase 1B Release Report

Phase 1B extends the deterministic Phase 1A kernel with a PostgreSQL-backed, multi-tenant local
control plane. It adds strict Axum HTTP routes, digest-only local authentication, role checks,
idempotency receipts, immutable evidence tables, fenced worker leases, promotion history, an
outbox, bounded telemetry attributes, operational commands, and a loopback-only Compose profile.

The release remains a development proof. It makes no live model calls, performs no GPU work, does
not execute arbitrary candidate code, and is not a production deployment.

## Verification Scope

- Portable Rust unit and contract tests run on Ubuntu and Windows.
- PostgreSQL 17 integration tests run on Ubuntu and cover migrations, tenant foreign keys,
  append-only facts, durable recovery, lease fencing, outbox delivery, and promotion concurrency.
- Python contract, lint, type, documentation, privacy, and brand checks remain in the release gate.
- JSON contracts are regenerated and byte-compared with `contracts/v1`.
- The dependency audit remains a separate visible CI job.

## Dependency Audit Exception

`RUSTSEC-2023-0071` is ignored only because `rsa` is lockfile-only through the inactive
`sqlx-mysql` dependency path. CI verifies this condition with `cargo tree -i rsa -e normal` before
running the audit; the exception is invalid when that command reports an active inverse dependency
path. Enabling MySQL support requires re-reviewing this exception. Remove the exception when
dependency resolution no longer includes the inactive path.

## Security Boundaries

The development token adapter stores configured SHA-256 digests, compares them in constant time,
and is restricted to loopback. Database URLs and raw bearer tokens are process configuration and
must not appear in evidence or logs. Every tenant-owned relationship includes `tenant_id` in its
foreign key. Workers can evaluate and submit fenced observations but cannot approve or promote.

## Residual Risk

Phase 1B does not provide TLS termination, production identity federation, database backup and
restore automation, multi-region availability, sandboxed target execution, sealed-case brokering,
or a production telemetry exporter. Those omissions prevent a production-readiness claim.
