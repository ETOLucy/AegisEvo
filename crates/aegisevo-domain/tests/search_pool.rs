use std::collections::{BTreeMap, BTreeSet};

use aegisevo_domain::{
    CandidateGenomeV1, FailurePathologyV1, FailureWhereV1, FailureWhyV1, ProposalKind,
    SearchPoolInputV1, SearchProposalV1, StructuredPatchV1, TargetContractV1, candidate_id,
    prepare_search_pool,
};
use serde_json::json;

fn seed() -> CandidateGenomeV1 {
    CandidateGenomeV1 {
        schema_version: "candidate-genome/v1".to_owned(),
        target_contract: TargetContractV1 {
            target_pack_id: "real-evaluation".to_owned(),
            contract_version: "v1".to_owned(),
        },
        graph: vec!["single-agent".to_owned()],
        prompts: BTreeMap::from([("system".to_owned(), "seed".to_owned())]),
        context_modules: BTreeMap::from([("repository".to_owned(), "summary".to_owned())]),
        skills: BTreeMap::new(),
        tool_policy: BTreeMap::from([("approval_required".to_owned(), json!(true))]),
        retrieval_policy: BTreeMap::new(),
        model_routing: BTreeMap::new(),
        harness_parameters: BTreeMap::from([("recovery".to_owned(), json!("stop"))]),
        code_artifacts: BTreeMap::new(),
        coordination_protocol: BTreeMap::new(),
        metadata: BTreeMap::new(),
    }
}

fn patch(
    seed: &CandidateGenomeV1,
    id: &str,
    path: &str,
    value: serde_json::Value,
) -> SearchProposalV1 {
    SearchProposalV1 {
        proposal_id: id.to_owned(),
        patch: StructuredPatchV1 {
            schema_version: "structured-patch/v1".to_owned(),
            proposal_kind: ProposalKind::Mutation,
            proposer_id: "fixture-proposer".to_owned(),
            proposer_version: "v1".to_owned(),
            parent_candidate_ids: vec![candidate_id(seed).unwrap()],
            deterministic_seed: 7,
            rationale: "bounded fixture mutation".to_owned(),
            expected_pathology: "development-only".to_owned(),
            estimated_input_tokens: 10,
            estimated_output_tokens: 5,
            estimated_cost_microusd: 1,
            operations: json!([{"op": "replace", "path": path, "value": value}]),
        },
        pathology: None,
    }
}

fn pathology(why: FailureWhyV1, marker: char) -> FailurePathologyV1 {
    FailurePathologyV1 {
        taxonomy_version: "failure-pathology/v1".to_owned(),
        where_: FailureWhereV1::Coding,
        why,
        evidence_references: vec![format!("sha256:{}", marker.to_string().repeat(64))],
    }
}

fn input() -> SearchPoolInputV1 {
    let seed = seed();
    let random_search = vec![
        patch(&seed, "random-1", "/prompts/system", json!("random one")),
        patch(
            &seed,
            "random-2",
            "/harness_parameters/recovery",
            json!("retry"),
        ),
    ];
    let mut evolution_one = patch(
        &seed,
        "evolution-1",
        "/prompts/system",
        json!("target knowledge gap"),
    );
    evolution_one.pathology = Some(pathology(FailureWhyV1::KnowledgeGap, 'a'));
    let mut evolution_two = patch(
        &seed,
        "evolution-2",
        "/context_modules/repository",
        json!("target context loss"),
    );
    evolution_two.pathology = Some(pathology(FailureWhyV1::ContextLoss, 'b'));
    SearchPoolInputV1 {
        schema_version: "search-pool/v1".to_owned(),
        seed_genome: seed,
        random_search,
        evolution: vec![evolution_one, evolution_two],
    }
}

fn mutable_fields() -> BTreeSet<String> {
    BTreeSet::from([
        "prompts".to_owned(),
        "context_modules".to_owned(),
        "harness_parameters".to_owned(),
    ])
}

#[test]
fn prepares_equal_structured_candidate_pools_from_one_seed() {
    let input = input();
    let seed_id = candidate_id(&input.seed_genome).unwrap();
    let prepared = prepare_search_pool(input, 2, &mutable_fields()).unwrap();
    assert_eq!(prepared.seed_candidate_id, seed_id);
    assert_eq!(prepared.random_search.len(), 2);
    assert_eq!(prepared.evolution.len(), 2);
    for candidate in prepared.random_search.iter().chain(&prepared.evolution) {
        assert_eq!(
            candidate.candidate_id,
            candidate_id(&candidate.genome).unwrap()
        );
        assert!(candidate.patch_digest.starts_with("sha256:"));
    }
    assert!(
        prepared
            .random_search
            .iter()
            .all(|item| item.pathology.is_none())
    );
    assert!(
        prepared
            .evolution
            .iter()
            .all(|item| item.pathology.is_some())
    );
}

#[test]
fn rejects_unequal_duplicate_or_wrong_parent_candidates() {
    let mut unequal = input();
    unequal.random_search.pop();
    assert!(prepare_search_pool(unequal, 2, &mutable_fields()).is_err());

    let mut duplicate = input();
    duplicate.random_search[1].patch.operations =
        duplicate.random_search[0].patch.operations.clone();
    assert!(prepare_search_pool(duplicate, 2, &mutable_fields()).is_err());

    let mut wrong_parent = input();
    wrong_parent.random_search[0].patch.parent_candidate_ids =
        vec![format!("cand_{}", "f".repeat(64))];
    assert!(prepare_search_pool(wrong_parent, 2, &mutable_fields()).is_err());
}

#[test]
fn rejects_random_or_pathology_directed_mutations_outside_their_roots() {
    let mut random_outside = input();
    random_outside.random_search[0].patch.operations =
        json!([{"op": "add", "path": "/model_routing/model", "value": "other"}]);
    assert!(prepare_search_pool(random_outside, 2, &mutable_fields()).is_err());

    let mut evolution_outside = input();
    evolution_outside.evolution[0].patch.operations =
        json!([{"op": "replace", "path": "/context_modules/repository", "value": "wrong route"}]);
    assert!(prepare_search_pool(evolution_outside, 2, &mutable_fields()).is_err());
}

#[test]
fn rejects_final_or_connection_metadata_in_search_provenance() {
    let mut connection = input();
    connection.random_search[0].proposal_id = "https://private.invalid".to_owned();
    assert!(prepare_search_pool(connection, 2, &mutable_fields()).is_err());

    let mut final_evidence = input();
    final_evidence.evolution[0]
        .pathology
        .as_mut()
        .unwrap()
        .evidence_references = vec!["sealed_final/task-1".to_owned()];
    assert!(prepare_search_pool(final_evidence, 2, &mutable_fields()).is_err());
}
