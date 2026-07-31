use std::collections::{BTreeMap, BTreeSet};

use aegisevo_domain::{
    CandidateGenomeV1, DomainError, ProposalKind, StructuredPatchV1, TargetContractV1,
    apply_structured_patch, candidate_id,
};
use serde_json::{Value, json};

fn fixture_genome(system_prompt: &str) -> CandidateGenomeV1 {
    CandidateGenomeV1 {
        schema_version: "1".to_owned(),
        target_contract: TargetContractV1 {
            target_pack_id: "repoaegis-v1".to_owned(),
            contract_version: "repoaegis-harness/v1".to_owned(),
        },
        graph: vec!["research".to_owned(), "planning".to_owned()],
        prompts: BTreeMap::from([("system".to_owned(), system_prompt.to_owned())]),
        context_modules: BTreeMap::new(),
        skills: BTreeMap::new(),
        tool_policy: BTreeMap::from([("approval_required".to_owned(), json!(true))]),
        retrieval_policy: BTreeMap::from([("top_k".to_owned(), json!(10))]),
        model_routing: BTreeMap::new(),
        harness_parameters: BTreeMap::from([("max_iterations".to_owned(), json!(3))]),
        code_artifacts: BTreeMap::new(),
        coordination_protocol: BTreeMap::new(),
        metadata: BTreeMap::from([("owner".to_owned(), "aegisevo".to_owned())]),
    }
}

fn fixture_mutation(parent: &CandidateGenomeV1, operations: Value) -> StructuredPatchV1 {
    StructuredPatchV1 {
        schema_version: "1".to_owned(),
        proposal_kind: ProposalKind::Mutation,
        proposer_id: "fixture-mutator".to_owned(),
        proposer_version: "1.0.0".to_owned(),
        parent_candidate_ids: vec![candidate_id(parent).expect("parent should hash")],
        deterministic_seed: 17,
        rationale: "target the planning pathology".to_owned(),
        expected_pathology: "planning/insufficient_evidence".to_owned(),
        estimated_input_tokens: 300,
        estimated_output_tokens: 120,
        estimated_cost_microusd: 0,
        operations,
    }
}

fn fixture_crossover(parent_candidate_ids: [String; 2], operations: Value) -> StructuredPatchV1 {
    StructuredPatchV1 {
        schema_version: "1".to_owned(),
        proposal_kind: ProposalKind::Crossover,
        proposer_id: "fixture-crossover".to_owned(),
        proposer_version: "1.0.0".to_owned(),
        parent_candidate_ids: parent_candidate_ids.into(),
        deterministic_seed: 23,
        rationale: "combine complementary harness policies".to_owned(),
        expected_pathology: "verification/missing_evidence".to_owned(),
        estimated_input_tokens: 600,
        estimated_output_tokens: 180,
        estimated_cost_microusd: 0,
        operations,
    }
}

fn allowed_roots() -> BTreeSet<String> {
    BTreeSet::from([
        "harness_parameters".to_owned(),
        "prompts".to_owned(),
        "retrieval_policy".to_owned(),
        "tool_policy".to_owned(),
    ])
}

#[test]
fn mutation_changes_only_allowed_roots() {
    let parent = fixture_genome("inspect evidence");
    let patch = fixture_mutation(
        &parent,
        json!([
            {"op": "replace", "path": "/prompts/system", "value": "verify evidence"}
        ]),
    );

    let child = apply_structured_patch(&[parent], &patch, &allowed_roots())
        .expect("allowed prompt mutation should apply");

    assert_eq!(child.prompts["system"], "verify evidence");
}

#[test]
fn mutation_rejects_reserved_graph_path() {
    let parent = fixture_genome("inspect evidence");
    let patch = fixture_mutation(
        &parent,
        json!([
            {"op": "replace", "path": "/graph/0", "value": "publication"}
        ]),
    );

    let error = apply_structured_patch(&[parent], &patch, &allowed_roots())
        .expect_err("reserved graph path should be denied");

    assert!(matches!(error, DomainError::PatchDenied { path } if path == "/graph/0"));
}

#[test]
fn crossover_requires_two_distinct_parents() {
    let parent = fixture_genome("inspect evidence");
    let parent_id = candidate_id(&parent).expect("parent should hash");
    let patch = fixture_crossover(
        [parent_id.clone(), parent_id],
        json!([
            {"op": "replace", "path": "/prompts/system", "value": "verify evidence"}
        ]),
    );

    let error = apply_structured_patch(&[parent.clone(), parent], &patch, &allowed_roots())
        .expect_err("duplicate crossover parents should be rejected");

    assert_eq!(error, DomainError::DistinctParentsRequired);
}

#[test]
fn crossover_applies_the_patch_to_the_first_parent() {
    let primary = fixture_genome("inspect evidence");
    let secondary = fixture_genome("collect evidence");
    let patch = fixture_crossover(
        [
            candidate_id(&primary).expect("primary should hash"),
            candidate_id(&secondary).expect("secondary should hash"),
        ],
        json!([
            {"op": "replace", "path": "/prompts/system", "value": "verify evidence"}
        ]),
    );

    let child = apply_structured_patch(&[primary, secondary], &patch, &allowed_roots())
        .expect("valid crossover should apply to its primary parent");

    assert_eq!(child.prompts["system"], "verify evidence");
}

#[test]
fn mutation_rejects_a_forged_parent_id() {
    let parent = fixture_genome("inspect evidence");
    let mut patch = fixture_mutation(
        &parent,
        json!([
            {"op": "replace", "path": "/prompts/system", "value": "verify evidence"}
        ]),
    );
    patch.parent_candidate_ids[0] = format!("cand_{}", "0".repeat(64));

    let error = apply_structured_patch(&[parent], &patch, &allowed_roots())
        .expect_err("claimed parent ID must bind to the supplied genome");

    assert_eq!(error, DomainError::ParentIdMismatch { index: 0 });
}

#[test]
fn encoded_path_cannot_smuggle_a_reserved_root() {
    let parent = fixture_genome("inspect evidence");
    let patch = fixture_mutation(
        &parent,
        json!([
            {
                "op": "add",
                "path": "/prompts~1..~1graph",
                "value": "publication"
            }
        ]),
    );

    let error = apply_structured_patch(&[parent], &patch, &allowed_roots())
        .expect_err("decoded path outside the allowlist should be denied");

    assert!(matches!(error, DomainError::PatchDenied { path } if path == "/prompts~1..~1graph"));
}

#[test]
fn invalid_json_pointer_escape_is_rejected() {
    let parent = fixture_genome("inspect evidence");
    let patch = fixture_mutation(
        &parent,
        json!([
            {"op": "replace", "path": "/prompts~2system", "value": "verify evidence"}
        ]),
    );

    let error = apply_structured_patch(&[parent], &patch, &allowed_roots())
        .expect_err("invalid JSON Pointer encoding should be rejected");

    assert!(matches!(error, DomainError::InvalidPatch(_)));
}

#[test]
fn root_replacement_is_rejected() {
    let parent = fixture_genome("inspect evidence");
    let patch = fixture_mutation(
        &parent,
        json!([
            {"op": "replace", "path": "", "value": {}}
        ]),
    );

    let error = apply_structured_patch(&[parent], &patch, &allowed_roots())
        .expect_err("root replacement should be denied");

    assert!(matches!(error, DomainError::PatchDenied { path } if path.is_empty()));
}

#[test]
fn move_operation_is_disabled_in_phase_1a() {
    let parent = fixture_genome("inspect evidence");
    let patch = fixture_mutation(
        &parent,
        json!([
            {"op": "move", "from": "/skills/reviewer", "path": "/prompts/system"}
        ]),
    );

    let error = apply_structured_patch(&[parent], &patch, &allowed_roots())
        .expect_err("move should be disabled even when its destination is allowed");

    assert_eq!(
        error,
        DomainError::UnsupportedPatchOperation {
            operation: "move".to_owned()
        }
    );
}

#[test]
fn copy_operation_is_disabled_in_phase_1a() {
    let parent = fixture_genome("inspect evidence");
    let patch = fixture_mutation(
        &parent,
        json!([
            {"op": "copy", "from": "/prompts/system", "path": "/prompts/review"}
        ]),
    );

    let error = apply_structured_patch(&[parent], &patch, &allowed_roots())
        .expect_err("copy should be disabled even when both paths are allowed");

    assert_eq!(
        error,
        DomainError::UnsupportedPatchOperation {
            operation: "copy".to_owned()
        }
    );
}

#[test]
fn operation_count_is_bounded() {
    let parent = fixture_genome("inspect evidence");
    let operations = (0..65)
        .map(|_| json!({"op": "test", "path": "/prompts/system", "value": "inspect evidence"}))
        .collect();
    let patch = fixture_mutation(&parent, Value::Array(operations));

    let error = apply_structured_patch(&[parent], &patch, &allowed_roots())
        .expect_err("more than 64 operations should be rejected");

    assert!(
        matches!(error, DomainError::InvalidPatch(message) if message.contains("64 operations"))
    );
}

#[test]
fn maximum_operation_count_is_allowed() {
    let parent = fixture_genome("inspect evidence");
    let operations = (0..64)
        .map(|_| json!({"op": "test", "path": "/prompts/system", "value": "inspect evidence"}))
        .collect();
    let patch = fixture_mutation(&parent, Value::Array(operations));

    let child = apply_structured_patch(&[parent], &patch, &allowed_roots())
        .expect("exactly 64 operations should be allowed");

    assert_eq!(child.prompts["system"], "inspect evidence");
}

#[test]
fn rationale_length_is_bounded() {
    let parent = fixture_genome("inspect evidence");
    let mut patch = fixture_mutation(
        &parent,
        json!([
            {"op": "test", "path": "/prompts/system", "value": "inspect evidence"}
        ]),
    );
    patch.rationale = "x".repeat(2001);

    let error = apply_structured_patch(&[parent], &patch, &allowed_roots())
        .expect_err("rationale longer than 2,000 characters should be rejected");

    assert!(
        matches!(error, DomainError::InvalidPatch(message) if message.contains("2,000 characters"))
    );
}

#[test]
fn maximum_rationale_character_count_is_allowed() {
    let parent = fixture_genome("inspect evidence");
    let mut patch = fixture_mutation(
        &parent,
        json!([
            {"op": "test", "path": "/prompts/system", "value": "inspect evidence"}
        ]),
    );
    patch.rationale = "\u{754c}".repeat(2000);

    let child = apply_structured_patch(&[parent], &patch, &allowed_roots())
        .expect("exactly 2,000 Unicode characters should be allowed");

    assert_eq!(child.prompts["system"], "inspect evidence");
}
