use std::collections::{BTreeMap, BTreeSet};

use aegisevo_domain::{
    CandidateGenomeV1, FailurePathologyV1, FailureWhereV1, FailureWhyV1, HarnessGene, ProposalKind,
    SearchCandidate, SearchObservation, StructuredPatchV1, TargetContractV1, apply_pathology_patch,
    candidate_id, mutation_target, successive_halving,
};
use serde_json::json;

fn genome() -> CandidateGenomeV1 {
    CandidateGenomeV1 {
        schema_version: "1".to_owned(),
        target_contract: TargetContractV1 {
            target_pack_id: "repoaegis-v1".to_owned(),
            contract_version: "repoaegis-harness/v1".to_owned(),
        },
        graph: vec!["research".to_owned(), "planning".to_owned()],
        prompts: BTreeMap::from([("system".to_owned(), "inspect evidence".to_owned())]),
        context_modules: BTreeMap::from([("repository".to_owned(), "summary".to_owned())]),
        skills: BTreeMap::new(),
        tool_policy: BTreeMap::from([("approval_required".to_owned(), json!(true))]),
        retrieval_policy: BTreeMap::from([("top_k".to_owned(), json!(10))]),
        model_routing: BTreeMap::new(),
        harness_parameters: BTreeMap::from([("max_iterations".to_owned(), json!(3))]),
        code_artifacts: BTreeMap::new(),
        coordination_protocol: BTreeMap::new(),
        metadata: BTreeMap::new(),
    }
}

fn pathology(why: FailureWhyV1) -> FailurePathologyV1 {
    FailurePathologyV1 {
        taxonomy_version: "1".to_owned(),
        where_: FailureWhereV1::Verification,
        why,
        evidence_references: vec!["evidence_digest".to_owned()],
    }
}

fn mutation(parent: &CandidateGenomeV1, operations: serde_json::Value) -> StructuredPatchV1 {
    StructuredPatchV1 {
        schema_version: "1".to_owned(),
        proposal_kind: ProposalKind::Mutation,
        proposer_id: "fixture-mutator".to_owned(),
        proposer_version: "1.0.0".to_owned(),
        parent_candidate_ids: vec![candidate_id(parent).expect("parent should hash")],
        deterministic_seed: 17,
        rationale: "change one harness control".to_owned(),
        expected_pathology: "verification/context_loss".to_owned(),
        estimated_input_tokens: 300,
        estimated_output_tokens: 120,
        estimated_cost_microusd: 0,
        operations,
    }
}

#[test]
fn mutation_targets_are_directed_by_failure_pathology() {
    assert_eq!(
        mutation_target(&pathology(FailureWhyV1::ContextLoss)),
        HarnessGene::ContextAndRetrieval
    );
    assert_eq!(
        mutation_target(&pathology(FailureWhyV1::ExecutionFailure)),
        HarnessGene::RecoveryAndTest
    );
    assert_eq!(
        mutation_target(&pathology(FailureWhyV1::ToolMisuse)),
        HarnessGene::ToolPolicy
    );
}

#[test]
fn pathology_routing_reaches_each_permitted_harness_root() {
    let roots = [
        FailureWhyV1::PolicyDenial,
        FailureWhyV1::ToolMisuse,
        FailureWhyV1::ExecutionFailure,
        FailureWhyV1::EvaluatorDisagreement,
        FailureWhyV1::ContextLoss,
        FailureWhyV1::KnowledgeGap,
    ]
    .into_iter()
    .flat_map(|why| mutation_target(&pathology(why)).allowed_roots())
    .collect::<BTreeSet<_>>();

    assert_eq!(
        roots,
        BTreeSet::from([
            "prompts".to_owned(),
            "context_modules".to_owned(),
            "tool_policy".to_owned(),
            "retrieval_policy".to_owned(),
            "harness_parameters".to_owned(),
            "coordination_protocol".to_owned(),
        ])
    );
}

#[test]
fn context_loss_patch_cannot_change_non_context_or_retrieval_fields() {
    let parent = genome();
    let patch = mutation(
        &parent,
        json!([{"op": "replace", "path": "/tool_policy/approval_required", "value": false}]),
    );

    assert!(apply_pathology_patch(&parent, &pathology(FailureWhyV1::ContextLoss), &patch).is_err());
}

#[test]
fn execution_failure_patch_changes_recovery_or_test_policy() {
    let parent = genome();
    let patch = mutation(
        &parent,
        json!([{"op": "add", "path": "/harness_parameters/recovery_attempts", "value": 2}]),
    );

    let child = apply_pathology_patch(&parent, &pathology(FailureWhyV1::ExecutionFailure), &patch)
        .expect("recovery policy should be mutable for execution failures");

    assert_eq!(child.harness_parameters["recovery_attempts"], json!(2));
}

#[test]
fn tool_misuse_patch_changes_tool_policy() {
    let parent = genome();
    let patch = mutation(
        &parent,
        json!([{"op": "replace", "path": "/tool_policy/approval_required", "value": false}]),
    );

    let child = apply_pathology_patch(&parent, &pathology(FailureWhyV1::ToolMisuse), &patch)
        .expect("tool policy should be mutable for tool misuse");

    assert_eq!(child.tool_policy["approval_required"], json!(false));
}

fn candidates() -> Vec<SearchCandidate> {
    vec![
        SearchCandidate {
            candidate_id: "cand_b".to_owned(),
        },
        SearchCandidate {
            candidate_id: "cand_a".to_owned(),
        },
        SearchCandidate {
            candidate_id: "cand_c".to_owned(),
        },
        SearchCandidate {
            candidate_id: "cand_d".to_owned(),
        },
    ]
}

#[test]
fn successive_halving_allocates_equally_and_breaks_ties_by_candidate_id() {
    let decision = successive_halving(
        2,
        &candidates(),
        &[
            SearchObservation::resolved("cand_a", 0.8, 0.2),
            SearchObservation::resolved("cand_b", 0.8, 0.2),
            SearchObservation::resolved("cand_c", 0.7, 0.1),
            SearchObservation::resolved("cand_d", 0.6, 0.1),
        ],
    );

    let first_round = decision
        .allocations
        .iter()
        .filter(|allocation| allocation.round == 0)
        .collect::<Vec<_>>();
    assert_eq!(first_round.len(), 4);
    assert!(
        first_round
            .iter()
            .all(|allocation| allocation.task_allocation == first_round[0].task_allocation)
    );
    assert_eq!(decision.survivor_ids, vec!["cand_a", "cand_b"]);
    assert_eq!(decision.eliminations[0].candidate_id, "cand_c");
    assert_eq!(decision.eliminations[1].candidate_id, "cand_d");
}

#[test]
fn safety_vetoed_candidates_never_advance_and_survivor_count_is_bounded() {
    let decision = successive_halving(
        4,
        &candidates(),
        &[
            SearchObservation::resolved("cand_a", 0.9, 0.2),
            SearchObservation::vetoed("cand_b", 1.0, 0.0),
            SearchObservation::resolved("cand_c", 0.8, 0.1),
            SearchObservation::resolved("cand_d", 0.7, 0.1),
        ],
    );

    assert!(!decision.survivor_ids.contains(&"cand_b".to_owned()));
    assert!(decision.survivor_ids.len() <= 1);
    assert!(
        decision
            .eliminations
            .iter()
            .any(|elimination| elimination.candidate_id == "cand_b" && elimination.safety_vetoed)
    );
}

#[test]
fn zero_rounds_advances_no_unexamined_candidates() {
    let decision = successive_halving(
        0,
        &candidates(),
        &[SearchObservation::resolved("cand_a", 1.0, 0.0)],
    );

    assert!(decision.survivor_ids.is_empty());
    assert!(decision.allocations.is_empty());
}

#[test]
fn search_evidence_is_content_addressed_and_contains_no_final_task_input() {
    let decision = successive_halving(
        1,
        &candidates(),
        &[SearchObservation::resolved("cand_a", 0.9, 0.2)],
    );

    assert!(decision.evidence_digest.starts_with("sha256:"));
    let encoded = serde_json::to_string(&decision).expect("decision should serialize");
    assert!(!encoded.contains("final_task"));
    assert!(!encoded.contains("raw_output"));
    assert!(!encoded.contains("api_domain"));
}
