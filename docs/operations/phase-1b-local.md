# Phase 1B Local Operations

Phase 1B is a local, CPU-only control-plane demonstration. It is not a production deployment and
does not call a live model. PostgreSQL is the only external runtime dependency.

## Start PostgreSQL

Choose a local password in the current shell. Do not put it in a tracked file.

```powershell
$env:AEGISEVO_POSTGRES_PASSWORD = Read-Host "Local database password"
docker compose -f deploy/phase-1b/docker-compose.yml up -d
$env:AEGISEVO_DATABASE_URL = "postgresql://aegisevo:$($env:AEGISEVO_POSTGRES_PASSWORD)@127.0.0.1:5432/aegisevo"
cargo run -p aegisevo-cli -- database migrate
```

The Compose service binds PostgreSQL to loopback only and stores data in a named volume. `docker
compose down` stops the service without deleting that volume. Add `--volumes` only when you
intentionally want to delete the local database.

## Bootstrap A Principal

Generate a SHA-256 digest of a development bearer token and pass only the digest to bootstrap.
Never store the raw token in the repository.

```powershell
cargo run -p aegisevo-cli -- database bootstrap --tenant-id ten_00000000000000000000000000000001 --principal-id prn_00000000000000000000000000000001 --token-digest <64-lowercase-hex-digest> --roles viewer,operator,evaluator,approver,release_manager
```

`api serve` additionally reads `AEGISEVO_LOCAL_AUTH_JSON`, which contains digest-to-principal
bindings. The local authenticator refuses non-loopback bind addresses.

## Run Components

```powershell
cargo run -p aegisevo-cli -- api serve --bind 127.0.0.1:8080
cargo run -p aegisevo-cli -- worker run --tenant-id ten_00000000000000000000000000000001 --worker-id wrk_00000000000000000000000000000001 --once
cargo run -p aegisevo-cli -- outbox drain --consumer local-json --output outbox.json
cargo run -p aegisevo-cli -- durable-demo --output durable-demo.json
```

Every mutating HTTP request requires JSON, bearer authentication, and an `Idempotency-Key`.
Readiness checks database schema compatibility at `/health/ready`; `/health/live` only confirms
that the process is running.

## Recovery

Restarting API or worker processes does not erase experiments, candidates, jobs, observations,
promotions, command receipts, audit facts, or outbox facts. An expired job lease may be reclaimed;
its fencing token increases, so a stale worker cannot commit a result. Outbox events remain until a
consumer acknowledges them.

Do not expose this profile outside the host. Production authentication, TLS, secret management,
backups, monitoring exporters, high availability, and untrusted candidate execution are outside
Phase 1B.
