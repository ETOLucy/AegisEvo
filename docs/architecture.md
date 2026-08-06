# AegisEvo Architecture

## Current Scope

Phase 1B adds a durable, local multi-tenant control plane around the deterministic evolution
kernel. The durable profile requires PostgreSQL 17 and may expose an Axum listener on loopback. The
fixture profile requires no model service or GPU. The optional harness-first profile uses a remote
model through process-only configuration and does not require a local GPU.

```text
Operator
   |
   v
aegisevo-cli -> aegisevo-api ------+
       |             |             |
       v             v             v
aegisevo-worker  aegisevo-control  aegisevo-domain
       |             |             |
       +-------------v-------------+
              aegisevo-storage -> PostgreSQL

aegisevo-protocol -> JSON Schema v1 -> aegisevo_evaluator
```

## Component Ownership

### `aegisevo-domain`

The Rust domain crate owns canonical JSON and candidate IDs, structured patch validation, immutable
lineage, pathology taxonomy, Pareto archive admission, paired bootstrap decisions, Holm correction,
promotion transitions, deterministic demo orchestration, equal-budget arms, pathology-directed
harness search, frozen protocols, and comparative reports.

### `aegisevo-protocol`

The Rust protocol crate owns generated JSON Schemas and versioned evaluation observation types. Its
fixtures establish the canonical digest shared with Python.

### `aegisevo-cli`

The Rust CLI runs the offline fixture experiment, writes reproducible evidence without silently
overwriting files, exports the versioned contract schemas, and generates strict local comparative
reports, freezes reviewed protocols, and runs local harness-first experiments.

Development search accepts equal-size random and pathology-directed structured-patch pools derived
from one seed. The worker gives active candidates in both pools the same development task-seed
schedule and task-level budget, ranks cumulative typed observations after each round, and applies a
hard safety veto before stable score/cost/ID ordering. It exports evidence plus canonical random and
evolution winner genomes. A separate `hidden-validation` run compares those winners with the fixed
baseline before any final protocol is frozen.

For final experiments, `evaluation prepare-freeze` derives arm candidate IDs, the exact sealed-task
manifest digest, the shared tool set, and the arm safety-policy digest from the same inputs consumed
by `evaluation run`. `evaluation freeze` seals the reviewed record. A final run loads that record
once and authorizes the live configuration against it before any sealed task is materialized.

### `aegisevo_evaluator`

The Python package mirrors wire contracts with strict, frozen Pydantic models and implements the
same canonical candidate digest. It is a compatibility boundary, not an independent decision
engine.

Rust owns archive admission, statistical gates, and promotion transitions.
Python does not decide archive admission or promotion.

### Durable control-plane crates

`aegisevo-control` owns validated identifiers, principals, roles, command metadata, lease command
types, and the telemetry allowlist. `aegisevo-storage` owns migrations, composite tenant foreign
keys, immutable facts, receipts, leases, promotion heads, audit records, and outbox delivery.
`aegisevo-api` adapts strict HTTP requests into control commands. `aegisevo-worker` evaluates the
embedded development fixture or an explicitly assigned structured harness case and cannot approve
or promote. Model connection configuration terminates at the gateway boundary.

The implemented interactive boundary is the JSON-over-HTTP `/v1` API used by API clients; this
repository does not contain a Web operations console.

## Experiment Flow

1. Pin a target descriptor to `repoaegis-v1`, contract `repoaegis-harness/v1`, and an immutable
   RepoAegis commit.
2. Hash a complete seed genome into a content-addressed candidate ID.
3. Apply eleven RFC 6902 patches through an allowlist limited to prompts, tool policy, retrieval
   policy, and harness parameters.
4. Insert candidates and parent edges into the append-only lineage DAG.
5. Evaluate twelve genomes against eight explicit development cases spanning four `WHERE x WHY`
   pathology niches.
6. Reject incomplete, drifted, dominated, or unsafe evidence before archive admission.
7. Compare a challenger with the seed through a deterministic 10,000-resample paired bootstrap.
8. Enter challenger, canary, and active states only when the bound statistical decision passes;
   record an approval reference for canary and demonstrate rollback.
9. Serialize a stable evidence report with one final LF.

The fixture is designed to prove orchestration, invariants, and reproducibility. It is not evidence
that an LLM or production agent improved.

## Invariants

- Candidate IDs are SHA-256 digests of recursively canonicalized UTF-8 JSON.
- Candidate and lineage records are append-only after insertion.
- Patch paths are decoded before allowlist checks; root replacement, `move`, and `copy` are denied.
- Target or evaluator digest drift rejects archive evidence.
- A safety finding cannot be traded for task score.
- Promotion evidence binds target, evaluator, approval, and statistical gate identifiers.
- Development, hidden-validation, and sealed-final roles are separate protocol values.
- Hidden and sealed payloads are not stored in this repository.
- One task-level wall-clock timeout covers materialization, model calls, tools, and verification.
- Final authorization binds the model version, every arm candidate, evaluator and benchmark
  digests, exact task-role manifest, call/token/output/time budgets, tools, safety policy, and seeds.

## Cross-Language Contract

Contract evolution begins in the Rust schema source, regenerates files under `contracts/v1`, and
then updates the strict Python mirror and compatibility fixtures. CI compares regenerated schemas
byte-for-byte and runs the Rust and Python digest tests.

## External Target Boundary

RepoAegis is not vendored or modified. `RepoAegisAdapter` drives the pinned runtime through the
versioned `repoaegis-http-v1` contract, while `TargetPackV2` imports and verifies the immutable
`repoaegis-target-pack/v2` digest. The SWE-bench protocol separately binds task IDs, model settings,
budget, RepoAegis commit, and target-pack digest. This keeps AegisEvo independent of a mutable
RepoAegis main checkout.

## Planned, Not Implemented

Phase 1B implements PostgreSQL persistence, Axum APIs, transactional provenance, idempotent
commands, fenced local workers, a transactional outbox, bounded telemetry, and a local deployment
profile. Phase 1C plans Temporal and Ray adapters, sealed-test mounting, broader durable operational
evidence, and deployment hardening. Later phases may add skill and coordination evolution,
evaluator challengers, and optional model-weight training. Those later items are not represented as
implemented by the current repository.
