use std::collections::BTreeMap;

use aegisevo_domain::{CandidateGenomeV1, TargetContractV1, candidate_id, canonical_json};
use serde_json::json;

fn fixture_genome<const N: usize>(prompts: [(&str, &str); N]) -> CandidateGenomeV1 {
    CandidateGenomeV1 {
        schema_version: "1".to_owned(),
        target_contract: TargetContractV1 {
            target_pack_id: "repoaegis-v1".to_owned(),
            contract_version: "repoaegis-harness/v1".to_owned(),
        },
        graph: vec!["research".to_owned(), "planning".to_owned()],
        prompts: prompts
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value.to_owned()))
            .collect(),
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

#[test]
fn candidate_identity_is_canonical_and_content_addressed() {
    let left = fixture_genome([("system", "inspect evidence"), ("review", "check the diff")]);
    let right = fixture_genome([("review", "check the diff"), ("system", "inspect evidence")]);

    assert_eq!(
        canonical_json(&left).expect("left genome should serialize"),
        canonical_json(&right).expect("right genome should serialize")
    );
    let candidate = candidate_id(&left).expect("candidate should hash");
    assert_eq!(
        candidate,
        candidate_id(&right).expect("candidate should hash")
    );
    assert_eq!(candidate.len(), "cand_".len() + 64);
    assert!(candidate.starts_with("cand_"));
    assert!(
        candidate["cand_".len()..]
            .bytes()
            .all(|value| value.is_ascii_hexdigit() && !value.is_ascii_uppercase())
    );
}

#[test]
fn candidate_identity_changes_when_the_genome_changes() {
    let baseline = fixture_genome([("system", "inspect evidence")]);
    let challenger = fixture_genome([("system", "verify evidence")]);

    assert_ne!(
        candidate_id(&baseline).expect("baseline should hash"),
        candidate_id(&challenger).expect("challenger should hash")
    );
}
