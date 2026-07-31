# AegisEvo Research Foundations

> Researched on 2026-07-31. This report records the evidence used to scope AegisEvo Phase 1.
> Conference status is reported exactly as stated in the cited arXiv metadata; July 2026 v1 papers
> are treated as early preprints, not established results.

## Bottom Line

AegisEvo should begin as a CPU-first, frozen-model system that evolves inspectable agent harness
artifacts under deterministic measurement and explicit promotion gates. The first release should
not attempt evaluator co-evolution, online test-time adaptation, or model-weight training.

The strongest foundations for Phase 1 are:

- GEPA for reflective mutation over textual artifacts;
- Darwin Godel Machine for open-ended candidate archives and empirical self-modification;
- Gated Semantic Quality-Diversity for pathology-indexed niches and deterministic credit assignment;
- Meta-Agent Challenge for sandboxing, held-out evaluation, and reward-hacking defenses.

ACE and EvolveR inform the Phase 2 skill and procedural-memory design. Red Queen Godel Machine,
TTHE, Living-Harness, SkillRise, and SERPO remain research inputs for later phases because they add
moving evaluators, online adaptation, or reinforcement learning before the fixed-evaluator baseline
has been validated.

## Decision Supported

The research supports one decision:

> Which mechanisms belong in the first independently testable AegisEvo subsystem, given a frozen
> model, CPU-only development, no mandatory external credentials, and a requirement for reproducible
> evidence suitable for senior Agent Platform and LLM Systems interviews?

### Inclusion Rules

- Original papers and first-party project documentation.
- Mechanisms that can be tested without training model weights.
- Designs that preserve immutable provenance and evaluator separation.
- Current framework documentation accessed on 2026-07-31.

### Exclusion Rules

- Treating benchmark claims as independently reproduced by AegisEvo.
- Treating arXiv v1 papers as peer-reviewed results.
- Adding a distributed component without a Phase 1 failure or scale requirement.
- Using a learned judge as the sole source of promotion truth.

## Evidence-Backed Findings

### Reflective Harness Mutation

GEPA represents candidate prompts and other textual system parameters as evolvable artifacts. It
uses execution traces and natural-language reflection to propose targeted changes, then preserves
Pareto-efficient candidates. Its arXiv metadata states that it was accepted as an ICLR 2026 Oral.

AegisEvo adopts the separation between:

1. a proposer that can use rich trajectory evidence;
2. deterministic code that owns candidate identity, sampling, measurement, and credit;
3. a multi-objective archive that retains complementary candidates.

Phase 1 provides a deterministic structured-patch mutator and a provider interface. A GEPA-backed
mutator is an optional adapter, not the domain model itself.

### Immutable Lineage And Open-Ended Archives

Darwin Godel Machine grows an archive of self-modified agents and empirically validates each child.
The paper reports a tree of diverse agents rather than a single overwritten incumbent. The arXiv
record does not state conference acceptance, so AegisEvo treats it as a preprint.

AegisEvo adopts immutable candidate records and append-only parent-child edges. A candidate can be
superseded but never rewritten. Reproduction requires the genome digest, parent IDs, target pack,
evaluator version, environment fingerprint, and deterministic seed.

### Failure-Pathology Quality Diversity

Self-Evolving Agent Harnesses via Gated Semantic Quality-Diversity separates proposing changes from
crediting them. Its archive is indexed by `WHERE x WHY` failure pathology, and deterministic code
owns significance testing. The paper was first submitted as arXiv v1 on 2026-07-15 and has no
conference status in its metadata.

AegisEvo adopts categorical niches as an anti-collapse mechanism. Phase 1 uses a bounded taxonomy:

- `WHERE`: intake, research, planning, coding, verification, review, publication;
- `WHY`: knowledge gap, context loss, tool misuse, policy denial, execution failure,
  evaluator disagreement.

The taxonomy is versioned. New values require a migration rather than changing the meaning of
historical archive entries.

### Evaluation Integrity

The Meta-Agent Challenge evaluates a meta-agent that develops an agent artifact inside a sandbox
against held-out tasks. Its abstract reports high variance and attempts at ground-truth
exfiltration. It was submitted as arXiv v1 on 2026-06-03 and has no conference status in its
metadata.

AegisEvo adopts:

- separate development, hidden validation, and sealed final-test roles;
- deterministic verifiers and human anchors;
- a target-pack capability model that prevents candidate access to ground truth;
- immutable evaluation evidence;
- no direct promotion based only on proposer or candidate self-report.

Sealed test content is never committed to the public repository. The repository stores only its
manifest schema, digest, and a credential-free example of the external mounting workflow.

### Context And Skill Evolution

ACE treats contexts as evolving playbooks and uses incremental updates to prevent context collapse.
Its arXiv metadata states ICLR 2026 acceptance. EvolveR describes offline distillation of
trajectories into reusable strategic principles and its metadata states ICML 2026 acceptance.

These mechanisms belong in Phase 2 after Phase 1 can distinguish genuine candidate improvement from
measurement noise. Phase 1 genomes reserve versioned `context_modules` and `skills` fields but do
not mutate them.

### Evaluator Co-Evolution

Red Queen Godel Machine evolves agents and evaluators under changing utilities. Its arXiv metadata
explicitly labels the work a preliminary preprint and work in progress.

AegisEvo defers evaluator mutation to Phase 2. The fixed Phase 1 evaluator establishes:

- human-authored anchors;
- deterministic checks;
- evaluator versioning;
- epoch boundaries;
- a baseline for detecting evaluator drift.

Only after those controls exist can a challenger evaluator be compared without silently changing
the objective.

### Test-Time And Reinforcement-Learning Extensions

TTHE and Living-Harness evolve persistent harness state during or after test interaction. SkillRise
and SERPO introduce reinforcement-learning or test-time policy optimization. All four were first
submitted as arXiv v1 in July 2026 and have no conference status in their metadata.

They are excluded from Phase 1 because online adaptation risks contaminating evaluation state, while
RL adds model-weight and accelerator concerns before harness-only gains have been measured.

## Technology Findings

### Rust Control Plane And Temporal

The Temporal documentation currently lists an official Rust SDK and a dedicated Rust developer
guide. AegisEvo can therefore keep the control plane and durable workflow implementation in Rust.
Workflow code must remain deterministic; random seeds, wall-clock values, and external I/O are
supplied through workflow inputs or activities.

Axum 0.8 provides routing, extractors, shared state, Tower middleware integration, and Tokio/Hyper
compatibility. It is suitable for the HTTP control plane without adding a second Rust web stack.

### Python Evaluation Workers

Ray documents remote functions as asynchronous tasks executed in separate worker processes and
provides configurable retry behavior for system and application failures. Python workers are
appropriate for evaluation adapters and future GEPA integration. Domain ownership remains in Rust;
the Python boundary consumes and emits versioned JSON contracts.

### Sandboxing

Wasmtime documents WebAssembly as sandboxed by design and its WASI filesystem APIs as
capability-based. It is suitable for lightweight, explicitly imported evaluator plugins.

Wasmtime is not treated as sufficient isolation for arbitrary self-modifying native code. Candidate
code with process, compiler, or broad filesystem requirements must use a hardened container or
microVM runner with no default network and explicit resource limits.

## Phase Decisions

| Mechanism | Phase 1 | Later | Reason |
|---|---:|---:|---|
| Immutable candidate genome and lineage DAG | yes | | Reproducibility foundation |
| Structured mutation and crossover contracts | yes | | Enables provider-independent tests |
| Optional GEPA mutation adapter | adapter boundary | yes | Avoid mandatory credentials |
| Pathology-indexed quality-diversity archive | yes | | Prevents single-score collapse |
| Fixed deterministic evaluator | yes | | Establishes trustworthy baseline |
| Pairwise statistical promotion gate | yes | | Controls noisy promotion |
| Hidden validation and sealed-test protocol | yes | | Evaluation integrity |
| RepoAegis Target Pack | yes | | First production-shaped validation target |
| Context and skill evolution | reserved schema | yes | Requires stable credit assignment |
| Evaluator co-evolution | no | yes | Requires fixed-evaluator baseline |
| Test-time persistent evolution | no | yes | Risks state contamination |
| Agentic RL and weight updates | no | yes | Violates CPU-first frozen-model scope |
| NATS, ClickHouse, OpenSearch | no | yes | No Phase 1 scale requirement |

## Risks And Unknowns

- Paper-reported gains have not been independently reproduced in AegisEvo.
- The July 2026 papers are early preprints and may change materially.
- Temporal Rust SDK operational maturity must be validated with a local recovery test before it
  becomes a release dependency.
- Pairwise significance does not eliminate benchmark design bias; human anchors and cross-target
  transfer remain necessary.
- A public repository can demonstrate sealed-test plumbing but cannot publish the sealed test
  content.
- RepoAegis is one target pack, not evidence of cross-domain generalization.

## Source Ledger

| ID | Claim supported | Source | Published/updated | Accessed | Tier | Caveat |
|---|---|---|---|---|---|---|
| S1 | GEPA reflective mutation and Pareto search; metadata states ICLR 2026 Oral | [arXiv:2507.19457](https://arxiv.org/abs/2507.19457) | 2025-07-26 / 2026-02-14 | 2026-07-31 | A | Acceptance status is author-supplied arXiv metadata |
| S2 | ACE evolving playbooks; metadata states ICLR 2026 | [arXiv:2510.04618](https://arxiv.org/abs/2510.04618) | 2025-10-06 / 2026-03-29 | 2026-07-31 | A | Acceptance status is author-supplied arXiv metadata |
| S3 | EvolveR experience lifecycle; metadata states ICML 2026 | [arXiv:2510.16079](https://arxiv.org/abs/2510.16079) | 2025-10-17 / 2026-05-16 | 2026-07-31 | A | Acceptance status is author-supplied arXiv metadata |
| S4 | DGM open-ended archive and empirical self-modification | [arXiv:2505.22954](https://arxiv.org/abs/2505.22954) | 2025-05-29 / 2026-03-13 | 2026-07-31 | A | No conference status in metadata |
| S5 | Hyperagents editable meta-level improvement mechanism | [arXiv:2603.19461](https://arxiv.org/abs/2603.19461) | 2026-03-20 | 2026-07-31 | A | v1 preprint |
| S6 | Meta-Agent Challenge held-out evaluation and reward-hacking evidence | [arXiv:2606.04455](https://arxiv.org/abs/2606.04455) | 2026-06-03 | 2026-07-31 | A | v1 preprint |
| S7 | Red Queen controlled utility evolution | [arXiv:2606.26294](https://arxiv.org/abs/2606.26294) | 2026-06-25 / 2026-06-30 | 2026-07-31 | A | Metadata says preliminary work in progress |
| S8 | TTHE persistent test-time harness adaptation | [arXiv:2607.08124](https://arxiv.org/abs/2607.08124) | 2026-07-09 | 2026-07-31 | A | v1 preprint |
| S9 | Gated semantic quality-diversity and `WHERE x WHY` niches | [arXiv:2607.13683](https://arxiv.org/abs/2607.13683) | 2026-07-15 | 2026-07-31 | A | v1 preprint |
| S10 | Living-Harness procedural repair accumulation | [arXiv:2607.26598](https://arxiv.org/abs/2607.26598) | 2026-07-29 | 2026-07-31 | A | v1 preprint |
| S11 | SkillRise cross-task skill evolution | [arXiv:2607.26784](https://arxiv.org/abs/2607.26784) | 2026-07-29 | 2026-07-31 | A | v1 preprint |
| S12 | SERPO rubric and policy co-evolution | [arXiv:2607.26873](https://arxiv.org/abs/2607.26873) | 2026-07-29 | 2026-07-31 | A | v1 preprint |
| S13 | Temporal currently documents an official Rust SDK | [Temporal SDK guides](https://docs.temporal.io/develop) | current documentation | 2026-07-31 | A | Local operational validation still required |
| S14 | Axum routing, extractors, state, Tower, Tokio/Hyper compatibility | [axum 0.8.9](https://docs.rs/axum/latest/axum/) | 2026-07-09 | 2026-07-31 | A | docs.rs reflects published crate docs |
| S15 | Ray remote task execution and retry behavior | [Ray tasks](https://docs.ray.io/en/latest/ray-core/tasks.html) | current documentation | 2026-07-31 | A | Exact version will be locked during implementation |
| S16 | Wasmtime sandboxing and capability-based WASI filesystem access | [Wasmtime security](https://docs.wasmtime.dev/security.html) | current documentation | 2026-07-31 | A | Does not replace container/microVM isolation for native code |
| S17 | GEPA supports textual artifacts, traces, mutation, and Pareto selection | [GEPA repository](https://github.com/gepa-ai/gepa) | current repository | 2026-07-31 | A | Integration API must be version-pinned |

