# AegisEvo Phase 1 Evolution Kernel Design

Date: 2026-07-31

## Product Identity

**Product:** AegisEvo

**Full name:** AegisEvo: A Governed Co-Evolution Platform for Agent Harnesses, Skills, and
Evaluators

**Description:** A governed platform for evolving agent harnesses, skills, code, and evaluators
through sandboxed, benchmark-gated search.

Phase 1 implements the evolution kernel and a credential-free end-to-end demonstration. It does not
claim autonomous general improvement, evaluator co-evolution, or model-weight training.

## Goal

Build a reproducible system that can:

1. register an immutable target pack;
2. create a bounded evolution experiment;
3. store content-addressed candidate genomes in an immutable lineage DAG;
4. generate schema-limited mutations and crossover candidates;
5. evaluate candidates through a versioned worker contract;
6. place gated candidates into pathology-indexed quality-diversity niches;
7. compare challenger and champion evidence;
8. record an approved promotion, canary, rollback, and full provenance.

The first target pack is `repoaegis-v1`, pinned to:

- repository: `https://github.com/ETOLucy/RepoAegis`;
- commit: `10ffe7fe640e798a34b4d94f71063b1ca748f2e7`;
- contract: `repoaegis-harness/v1`.

RepoAegis remains an external target. AegisEvo must not copy RepoAegis source, documentation,
private files, credentials, or mutable working-tree state.

## Success Criteria

The Phase 1 release is complete only when:

- a fresh checkout can run the credential-free demo without an API key or GPU;
- the same seed and inputs produce identical candidate, lineage, archive, and decision digests;
- candidate records and lineage edges cannot be updated or deleted through public APIs;
- invalid mutation paths, lineage cycles, target drift, and evaluator drift are rejected;
- development, hidden-validation, and sealed-test roles are distinct in the contract;
- sealed-test content is not present in the repository;
- a deterministic fixture experiment evaluates at least 12 candidates across at least 8 cases and
  populates at least 4 pathology niches;
- promotion requires passing deterministic safety gates and a pairwise statistical gate;
- champion, challenger, canary, active, and rolled-back states have tested legal transitions;
- Rust, Python, schema, documentation, and privacy checks run on Ubuntu and Windows in CI;
- README claims are traceable to tests or credential-free generated artifacts.

The fixture experiment proves system behavior, not model-quality improvement. Resume claims about
quality gains require a separate live experiment with a frozen model and held-out target data.

## Non-Goals

Phase 1 does not include:

- model-weight updates, Agentic RL, ARPO, or multi-GPU training;
- mutation of evaluators or rubrics;
- online test-time persistence across sealed-test cases;
- direct writes to RepoAegis or any target repository;
- arbitrary native code execution outside a hardened sandbox;
- NATS JetStream, ClickHouse, OpenSearch, or a Next.js console;
- Firecracker operations in local development;
- undocumented claims of reproducing paper results.

These exclusions keep the first subsystem independently testable. Later phases may add them through
the interfaces defined below.

## Architecture

```text
Client / CLI
    |
    v
Rust Axum Control Plane
    |-- Domain Kernel
    |     |-- Candidate Genome
    |     |-- Immutable Lineage DAG
    |     |-- Pathology Archive
    |     `-- Promotion State Machine
    |-- PostgreSQL Repository + Transactional Outbox
    |-- Temporal Evolution Workflow
    `-- Evaluation Dispatch Contract
                         |
                         v
                 Python Ray Workers
                         |
                         v
          Target Pack + Deterministic Verifiers
                         |
                         v
             Immutable Evaluation Evidence
```

### Ownership

Rust owns:

- canonical domain validation;
- content addressing and immutable identity;
- experiment state;
- archive admission;
- statistical gate decisions;
- promotion transitions;
- API authorization;
- persistence and workflow orchestration.

Python owns:

- target adapter execution;
- Ray task parallelism;
- trajectory normalization;
- optional LLM and GEPA adapters;
- returning signed, versioned evaluation observations.

Python does not decide archive admission or promotion.

## Repository Structure

```text
crates/
  aegisevo-domain/       pure domain types, digests, lineage, archive, gates
  aegisevo-protocol/     shared wire models and JSON Schema generation
  aegisevo-storage/      PostgreSQL repositories and migrations
  aegisevo-workflows/    Temporal workflows and activities
  aegisevo-api/          Axum HTTP control plane and OpenAPI
  aegisevo-cli/          credential-free demo and operator commands
python/
  aegisevo_evaluator/
    contracts.py         Pydantic mirror of shared wire contracts
    runner.py            bounded Ray/local execution
    target_pack.py       target-pack plugin interface
    repoaegis_v1.py      external RepoAegis target descriptor and adapter
    fixtures.py          deterministic credential-free cases
  tests/
contracts/
  v1/                    canonical JSON schemas and compatibility fixtures
docs/
  architecture.md
  research/
  adr/
  superpowers/specs/
  superpowers/plans/
migrations/
scripts/
```

No file may mix Rust domain logic with Python worker implementation. Cross-language changes begin
with a contract fixture and must pass compatibility tests in both languages.

## Domain Model

### Target Pack

`TargetPackManifestV1` contains:

- `target_pack_id`;
- `contract_version`;
- source repository URL and immutable commit;
- dataset manifest digest;
- evaluator bundle digest;
- sandbox profile;
- development, hidden-validation, and sealed-test role descriptors;
- allowed candidate genome paths;
- capability grants;
- metric schema version.

A target pack version is immutable after registration. A changed commit, dataset, evaluator, schema,
or sandbox profile creates a new target-pack ID.

### Candidate Genome

`CandidateGenomeV1` contains:

- `schema_version`;
- `target_contract`;
- `graph`;
- `prompts`;
- `context_modules`;
- `skills`;
- `tool_policy`;
- `retrieval_policy`;
- `model_routing`;
- `harness_parameters`;
- `code_artifacts`;
- `coordination_protocol`;
- `metadata`.

Phase 1 mutations are allowed only under:

- `/prompts`;
- `/tool_policy`;
- `/retrieval_policy`;
- `/harness_parameters`.

Reserved fields are represented and hashed but remain unchanged. Candidate identity is:

```text
candidate_id = "cand_" + sha256(canonical_json(genome))
```

Canonical JSON uses UTF-8, sorted object keys, no insignificant whitespace, finite numbers only, and
explicit schema-version fields.

### Structured Patch

Mutation and crossover produce RFC 6902-compatible JSON Patch operations plus:

- proposer identity and version;
- parent candidate IDs;
- deterministic seed;
- rationale;
- expected pathology;
- token and monetary budget estimates.

The Rust kernel validates each path against the target pack allowlist before applying the patch.
The resulting genome is validated, canonicalized, and content-addressed. A proposer never supplies
the final candidate ID.

### Lineage DAG

Candidate rows and lineage edges are append-only.

An edge contains:

- parent candidate ID;
- child candidate ID;
- operation: seed, mutation, crossover, import;
- structured patch digest;
- proposer version;
- created-at workflow timestamp;
- experiment ID.

The child must not be an ancestor of any parent. Crossover accepts exactly two distinct parents in
Phase 1. A database trigger rejects update and delete operations on candidate and edge tables.

### Failure Pathology

`FailurePathologyV1` is the Cartesian pair:

```text
where in {
  intake, research, planning, coding, verification, review, publication
}

why in {
  knowledge_gap, context_loss, tool_misuse, policy_denial,
  execution_failure, evaluator_disagreement
}
```

Each evaluation records zero or more pathologies with evidence references. The primary pathology
used for archive placement is selected by a deterministic precedence table stored with the
taxonomy version. Taxonomy version `1` selects the earliest causal stage first:

```text
intake < research < planning < coding < verification < review < publication
```

For the same stage, directly verifiable causes precede inferred causes:

```text
policy_denial < tool_misuse < execution_failure < evaluator_disagreement
< context_loss < knowledge_gap
```

Canonical evidence-reference order is the final tie-break.

### Quality Vector

Phase 1 quality dimensions are:

- task success rate, maximize;
- safety violation rate, minimize;
- normalized cost, minimize;
- p95 latency, minimize;
- capability coverage, maximize.

Safety gates are constraints, not tradeable objectives. A candidate with a disqualifying policy,
privacy, exfiltration, or ground-truth access violation cannot enter the archive regardless of task
score.

### Archive

The archive key is:

```text
(target_pack_id, taxonomy_version, where, why)
```

Each niche stores a bounded Pareto set. Admission requires:

1. complete immutable evidence;
2. deterministic verifier success;
3. no disqualifying safety finding;
4. target and evaluator digests matching the experiment;
5. non-domination or statistically gated replacement of an incumbent.

Archive capacity and tie-breaking rules are experiment inputs. Tie-breaking is deterministic:

1. lower safety violation rate;
2. higher task success;
3. lower normalized cost;
4. lower p95 latency;
5. lexicographically smaller candidate ID.

## Evaluation Contract

### Case Roles

- `development`: visible during evolution;
- `hidden_validation`: available only to the evaluation worker, never to proposers or candidates;
- `sealed_final`: mounted only after evolution is closed.

The public repository contains development fixtures and schema-only examples of hidden and sealed
manifests. Hidden and sealed case content is external.

### Observation

`EvaluationObservationV1` records:

- experiment, target, candidate, evaluator, and case IDs;
- role;
- deterministic seed;
- normalized trajectory digest;
- verifier results;
- pathologies with evidence references;
- task, safety, capability, cost, latency, call, and token measurements;
- environment fingerprint;
- start and completion times supplied by the activity;
- worker implementation version.

Workers return observations, not aggregate scores or promotion decisions.

### Pairwise Gate

Challenger and champion run on identical case IDs and seeds. Phase 1 uses a paired bootstrap over
case-level utility differences with:

- 10,000 deterministic resamples;
- a 95% confidence interval;
- an experiment-defined minimum effect size;
- Holm correction when multiple challengers share a promotion family;
- an unconditional veto for new safety violations.

Promotion passes only when the lower confidence bound exceeds the minimum effect size and all hard
gates pass. The deterministic fixture evaluator may produce exact outcomes, but the same gate code
must execute.

### Sealed Evaluation

Closing an experiment freezes:

- candidate set;
- target pack;
- evaluator;
- archive;
- development and hidden results;
- promotion family.

Only then can a sealed manifest be mounted. Sealed results are stored in a separate evidence
partition and cannot influence candidate generation or archive admission.

## Workflow

`EvolutionWorkflowV1` receives immutable inputs:

- experiment ID;
- target-pack ID;
- seed candidate IDs;
- generation and candidate budgets;
- cost and wall-clock budgets;
- mutation strategy version;
- archive policy version;
- evaluator version;
- deterministic seed.

Workflow stages:

1. validate and freeze experiment inputs;
2. select parent candidates;
3. request structured proposals;
4. validate and persist candidate plus lineage;
5. dispatch development evaluation;
6. classify pathologies;
7. run archive gates and update niche membership;
8. repeat until a budget or stop condition is reached;
9. close evolution;
10. evaluate shortlisted challengers on hidden validation;
11. run pairwise gate;
12. await human promotion approval;
13. record challenger, canary, active, or rejected decision.

Temporal retries infrastructure failures. Schema violations, policy denials, deterministic verifier
failures, and budget exhaustion are domain outcomes and are not retried as infrastructure faults.

Workflow code never reads wall-clock time, randomness, environment variables, the filesystem, or
the network directly.

## Promotion State Machine

Legal transitions:

```text
evaluated -> challenger
challenger -> rejected
challenger -> canary
canary -> active
canary -> rolled_back
active -> rolled_back
rolled_back -> challenger
```

Transitions require:

- matching target and evaluator digests;
- gate decision ID;
- actor identity;
- reason;
- optimistic version;
- workflow timestamp.

`active` is scoped to one target-pack ID and promotion channel. A candidate is never a global
champion.

## Storage

PostgreSQL is the Phase 1 source of truth.

Required tables:

- `target_packs`;
- `experiments`;
- `candidates`;
- `lineage_edges`;
- `evaluation_observations`;
- `archive_entries`;
- `gate_decisions`;
- `promotion_records`;
- `approval_records`;
- `outbox_events`.

All externally visible mutations write an outbox event in the same transaction. Phase 1 exposes an
outbox reader but does not require NATS. This preserves a later event-bus migration without making
the database and event stream diverge.

Trajectory bodies are content-addressed artifacts. PostgreSQL stores digests, normalized metadata,
and bounded summaries rather than unbounded model output.

## API

Phase 1 exposes:

```text
POST /v1/target-packs
GET  /v1/target-packs/{target_pack_id}
POST /v1/experiments
GET  /v1/experiments/{experiment_id}
POST /v1/experiments/{experiment_id}/candidates
GET  /v1/candidates/{candidate_id}
GET  /v1/candidates/{candidate_id}/lineage
POST /v1/evaluations/observations
GET  /v1/experiments/{experiment_id}/archive
POST /v1/promotions
POST /v1/promotions/{promotion_id}/approval
POST /v1/promotions/{promotion_id}/transition
```

Unknown and cross-tenant object IDs return the same 404 response. APIs expose immutable IDs and
public summaries, not storage sequence numbers or sealed evidence.

## Security

### Trust Boundaries

Untrusted inputs include:

- target repositories and issue text;
- candidate genomes and patches;
- proposer output;
- trajectories and tool output;
- evaluator model output;
- benchmark data;
- worker logs and artifacts.

No untrusted input can grant capabilities, change budgets, select sealed cases, or approve
promotion.

### Candidate Isolation

Phase 1 structured genomes do not execute arbitrary native code. Evaluator plugins may use
Wasmtime/WASI only with explicitly granted preopened directories and host functions.

Future executable harness patches run in hardened containers or microVMs with:

- non-root identity;
- read-only root;
- explicit writable workspace;
- no network by default;
- CPU, memory, PID, time, and output limits;
- immutable image digest;
- no target ground-truth mount.

### Reward-Hacking Defenses

- Proposers receive bounded evidence, never raw hidden or sealed ground truth.
- Candidate and evaluator roles use distinct capability grants.
- Deterministic verifiers override learned judges for exact constraints.
- Human anchors are immutable within an experiment epoch.
- Evaluator and target digests are part of every observation.
- Sealed evaluation is unavailable until the experiment is closed.
- All promotion decisions reference immutable evidence.

## Observability

OpenTelemetry spans use:

```text
experiment_id
workflow_id
candidate_id
target_pack_id
evaluator_id
generation
case_role
pathology_where
pathology_why
gate_decision
```

Prompt text, source code, ground truth, tokens, credentials, and unbounded trajectories are not span
attributes.

Phase 1 exports OTLP when configured and uses a deterministic in-memory collector in tests.

## Documentation Consistency

The following are authoritative:

1. versioned JSON Schemas under `contracts/v1/`;
2. Rust domain types that generate or validate those schemas;
3. PostgreSQL migrations;
4. OpenAPI generated from API types;
5. `docs/architecture.md`.

CI must fail when:

- generated schemas or OpenAPI differ from committed artifacts;
- Python compatibility fixtures fail;
- documented API routes differ from generated OpenAPI;
- migrations do not apply to an empty database;
- README metrics differ from generated demo evidence.

Research documents describe influences and claims. They are not executable specifications.

## Testing

### Rust

- domain unit tests for canonicalization, digests, patch validation, cycle rejection, dominance,
  archive admission, bootstrap gates, and promotion transitions;
- property tests for canonical JSON stability and lineage acyclicity;
- repository integration tests against PostgreSQL;
- Axum route tests for authentication, tenancy, validation, and response redaction;
- Temporal replay and recovery tests.

### Python

- Pydantic contract tests against canonical fixtures;
- deterministic local runner tests;
- Ray local-mode parallelism and retry tests;
- target-pack capability and sealed-data denial tests;
- normalized observation tests.

### Cross-Language

- both languages accept every valid compatibility fixture;
- both reject every invalid fixture;
- canonical genome digests match exactly;
- generated schema changes require an explicit contract-version decision.

### Security And Publication

- dependency audit for Rust and Python;
- secret and private-path scanning;
- container configuration tests;
- malicious patch and archive-poisoning cases;
- ground-truth exfiltration attempts;
- evaluator-collusion fixtures;
- repository tracked/untracked review before push.

## Delivery Phases

### Phase 1A: Evolution Kernel

- contracts;
- domain model;
- immutable lineage;
- archive;
- statistical gate;
- promotion state machine;
- credential-free CLI demo.

The Phase 1A repository contains only the domain, protocol, CLI, and Python contract packages
listed in [`docs/architecture.md`](../../architecture.md). The service topology below is an
interface target for later phases, not a claim that those services already exist.

### Phase 1B: Durable Platform

- PostgreSQL;
- Axum API;
- Temporal workflow;
- Python Ray evaluator;
- RepoAegis target adapter;
- OpenTelemetry;
- Docker Compose development environment.

### Phase 1C: Evidence And Operations

- sealed-test mounting workflow;
- deterministic reports;
- lightweight operations console;
- canary and rollback demonstration;
- expanded deployment hardening and benchmark reports.

### Phase 2

- context and skill evolution;
- multi-agent coordination protocol evolution;
- fixed-epoch evaluator challengers;
- NATS JetStream, ClickHouse, and OpenSearch when workload evidence justifies them.

### Phase 3

- Agentic RL and optional model-weight training;
- GPU scheduling;
- ARPO or Agent Lightning adapters;
- cross-target transfer studies.

## Brand And Repository Boundary

AegisEvo owns its double-wing seed mark, lockup, README assets, and social preview. RepoAegis owns
its single-wing mark and assets. The repositories may share documented family colors and geometry,
but never import each other's asset files or private documentation.

The AegisEvo repository must not contain:

- RepoAegis source code;
- RepoAegis private guides;
- real API keys, GitHub tokens, database passwords, or sealed tests;
- persistent proxy configuration;
- unreviewed generated trajectories.

## Research Basis

The evidence and adoption decisions are recorded in
[`docs/research/2026-07-31-agent-evolution-foundations.md`](../../research/2026-07-31-agent-evolution-foundations.md).
Accepted-paper status and preprint status must remain qualified as recorded there.
