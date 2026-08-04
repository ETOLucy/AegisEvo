# Task 10: Implement pathology-directed mutation and successive halving

Create `crates/aegisevo-domain/src/harness_search.rs`, export it from `src/lib.rs`, and create `tests/harness_search.rs`.

Produce `mutation_target(&FailurePathologyV1) -> HarnessGene` and `successive_halving(rounds, candidates, observations) -> SearchDecision`.

Requirements:
- Context loss changes only context/retrieval fields.
- Execution failure targets recovery/test policy.
- Tool misuse targets tool policy.
- Safety-vetoed candidates never advance.
- First-round allocations are equal.
- Tie-breaking is stable by candidate ID.
- Survivor counts are bounded.
- No final-task input is consumed or represented.
- Reuse `StructuredPatchV1`; mutations are allowed only under prompts, context modules, tool policy, retrieval policy, harness parameters, and coordination protocol.
- Validate children with existing canonical and lineage rules.
- Rank by safety first, resolved score, normalized cost, then candidate ID.
- Record allocation and elimination decisions as content-addressed evidence.

Verification:
`cargo test -p aegisevo-domain --test harness_search`
`cargo test -p aegisevo-domain`

Commit: `feat: add pathology-directed harness search`

Global constraints: deterministic; no credentials, connection metadata, final-task payload, raw model/tool output, or API domain in persisted/public output. Follow TDD and preserve unrelated work.
