# AegisEvo Architecture

## Current Scope

Phase 1A is an in-memory, deterministic evolution kernel and cross-language contract layer. It
requires no service process, database, model endpoint, network connection, container runtime, or
GPU at runtime.

```text
Operator
   |
   v
aegisevo-cli
   |--------------------------+
   v                          v
aegisevo-domain        aegisevo-protocol
   |                          |
   v                          v
Demo evidence           JSON Schema v1
                              |
                              v
                    aegisevo_evaluator
                    strict Python mirror
```

## Component Ownership

### `aegisevo-domain`

The Rust domain crate owns canonical JSON and candidate IDs, structured patch validation, immutable
lineage, pathology taxonomy, Pareto archive admission, paired bootstrap decisions, Holm correction,
promotion transitions, and deterministic demo orchestration.

### `aegisevo-protocol`

The Rust protocol crate owns generated JSON Schemas and versioned evaluation observation types. Its
fixtures establish the canonical digest shared with Python.

### `aegisevo-cli`

The Rust CLI runs the offline fixture experiment, writes reproducible evidence without silently
overwriting files, and exports only the versioned contract schemas.

### `aegisevo_evaluator`

The Python package mirrors wire contracts with strict, frozen Pydantic models and implements the
same canonical candidate digest. It is a compatibility boundary, not an independent decision
engine.

Rust owns archive admission, statistical gates, and promotion transitions.
Python does not decide archive admission or promotion.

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

## Cross-Language Contract

Contract evolution begins in the Rust schema source, regenerates files under `contracts/v1`, and
then updates the strict Python mirror and compatibility fixtures. CI compares regenerated schemas
byte-for-byte and runs the Rust and Python digest tests.

## External Target Boundary

RepoAegis is not vendored or modified. Phase 1A stores only its public target identifier, contract
version, and pinned commit digest. A future adapter must consume an immutable exported target pack
instead of a mutable RepoAegis working tree, so AegisEvo remains usable even when RepoAegis stops
changing.

## Planned, Not Implemented

Phase 1B plans PostgreSQL persistence, Axum APIs, transactional provenance, idempotent commands,
fenced local workers, an outbox, OpenTelemetry, and a local deployment profile. Phase 1C plans
Temporal and Ray adapters, sealed-test mounting, durable operational evidence, and deployment
hardening. Later phases may add skill and coordination evolution, evaluator challengers, and
optional model-weight training.

None of those services are required by, or represented as complete in, Phase 1A.
They are planned, not implemented.

See the [Phase 1 design](superpowers/specs/2026-07-31-phase-1-evolution-kernel-design.md) and
[research evidence ledger](research/2026-07-31-agent-evolution-foundations.md).
