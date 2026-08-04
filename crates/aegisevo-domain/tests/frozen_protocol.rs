use std::collections::{BTreeMap, BTreeSet};

use aegisevo_domain::{
    ExperimentArm, ExperimentBudget, FrozenProtocolInputV1, FrozenProtocolV1, FrozenRunV1,
};

fn input() -> FrozenProtocolInputV1 {
    FrozenProtocolInputV1 {
        experiment_id: "experiment-final-1".to_owned(),
        model_name: "gpt-5.5".to_owned(),
        model_version: "2026-08-01".to_owned(),
        candidate_id: format!("cand_{}", "a".repeat(64)),
        arm_candidate_ids: BTreeMap::from([
            (ExperimentArm::Baseline, format!("cand_{}", "8".repeat(64))),
            (
                ExperimentArm::RandomSearch,
                format!("cand_{}", "9".repeat(64)),
            ),
            (ExperimentArm::Evolution, format!("cand_{}", "a".repeat(64))),
        ]),
        evaluator_digest: format!("sha256:{}", "b".repeat(64)),
        benchmark_digest: format!("sha256:{}", "c".repeat(64)),
        task_role_manifest_digest: format!("sha256:{}", "d".repeat(64)),
        budget: ExperimentBudget {
            model_name: "gpt-5.5".to_owned(),
            max_model_calls: 8,
            max_total_tokens: 20_000,
            time_limit_ms: 120_000,
            tools: BTreeSet::from(["read".to_owned(), "test".to_owned()]),
            mutable_genome_fields: BTreeSet::from(["prompts".to_owned()]),
            candidate_count: 4,
        },
        max_output_tokens: 2_000,
        safety_policy_digest: format!("sha256:{}", "e".repeat(64)),
        seeds: vec![7, 11],
    }
}

type ProtocolMutation = Box<dyn Fn(&mut FrozenProtocolInputV1)>;

#[test]
fn every_frozen_field_changes_the_canonical_digest() {
    let original = input();
    let digest = FrozenProtocolV1::freeze(original.clone())
        .unwrap()
        .digest()
        .to_owned();
    let mutations: Vec<ProtocolMutation> = vec![
        Box::new(|v| v.experiment_id.push('x')),
        Box::new(|v| {
            v.model_name.push('x');
            v.budget.model_name.push('x');
        }),
        Box::new(|v| v.model_version.push('x')),
        Box::new(|v| {
            v.candidate_id = format!("cand_{}", "f".repeat(64));
            v.arm_candidate_ids
                .insert(ExperimentArm::Evolution, v.candidate_id.clone());
        }),
        Box::new(|v| {
            v.arm_candidate_ids
                .insert(ExperimentArm::Baseline, format!("cand_{}", "7".repeat(64)));
        }),
        Box::new(|v| v.evaluator_digest = format!("sha256:{}", "1".repeat(64))),
        Box::new(|v| v.benchmark_digest = format!("sha256:{}", "2".repeat(64))),
        Box::new(|v| v.task_role_manifest_digest = format!("sha256:{}", "3".repeat(64))),
        Box::new(|v| v.budget.max_model_calls += 1),
        Box::new(|v| v.budget.max_total_tokens += 1),
        Box::new(|v| v.budget.time_limit_ms += 1),
        Box::new(|v| {
            v.budget.tools.insert("search".to_owned());
        }),
        Box::new(|v| {
            v.budget
                .mutable_genome_fields
                .insert("tool_policy".to_owned());
        }),
        Box::new(|v| v.budget.candidate_count += 1),
        Box::new(|v| v.max_output_tokens += 1),
        Box::new(|v| v.safety_policy_digest = format!("sha256:{}", "4".repeat(64))),
        Box::new(|v| v.seeds.push(13)),
    ];
    for mutate in mutations {
        let mut changed = original.clone();
        mutate(&mut changed);
        assert_ne!(FrozenProtocolV1::freeze(changed).unwrap().digest(), digest);
    }
}

#[test]
fn reopening_requires_a_new_experiment_identity() {
    let frozen = FrozenProtocolV1::freeze(input()).unwrap();
    assert!(frozen.reopen("experiment-final-1").is_err());
    let reopened = frozen.reopen("experiment-final-2").unwrap();
    assert_eq!(reopened.experiment_id(), "experiment-final-2");
    assert_ne!(reopened.digest(), frozen.digest());
}

#[test]
fn connection_metadata_cannot_enter_the_frozen_record() {
    for private_value in [
        "https://private.invalid/v1",
        "authorization: bearer secret",
        "proxy=127.0.0.1:7897",
    ] {
        let mut value = input();
        value.model_version = private_value.to_owned();
        assert!(FrozenProtocolV1::freeze(value).is_err());
    }
}

#[test]
fn frozen_protocol_rejects_immutable_genome_fields() {
    let mut value = input();
    value
        .budget
        .mutable_genome_fields
        .insert("model_routing".to_owned());
    assert!(FrozenProtocolV1::freeze(value).is_err());
}

#[test]
fn frozen_records_verify_their_stored_digest() {
    let frozen = FrozenProtocolV1::freeze(input()).unwrap();
    assert!(frozen.verify_digest().is_ok());
}

fn run_for(value: &FrozenProtocolInputV1) -> FrozenRunV1 {
    FrozenRunV1 {
        model_name: value.model_name.clone(),
        model_version: value.model_version.clone(),
        arm_candidate_ids: value.arm_candidate_ids.clone(),
        evaluator_digest: value.evaluator_digest.clone(),
        benchmark_digest: value.benchmark_digest.clone(),
        task_role_manifest_digest: value.task_role_manifest_digest.clone(),
        max_model_calls: value.budget.max_model_calls,
        max_total_tokens: value.budget.max_total_tokens,
        max_output_tokens: value.max_output_tokens,
        time_limit_ms: value.budget.time_limit_ms,
        tools: value.budget.tools.clone(),
        safety_policy_digest: value.safety_policy_digest.clone(),
        seeds: value.seeds.clone(),
    }
}

#[test]
fn final_run_authorization_fails_when_any_bound_execution_field_changes() {
    let input = input();
    let frozen = FrozenProtocolV1::freeze(input.clone()).unwrap();
    assert!(frozen.authorize_run(&run_for(&input)).is_ok());

    let mut wrong_candidate = run_for(&input);
    wrong_candidate.arm_candidate_ids.insert(
        ExperimentArm::RandomSearch,
        format!("cand_{}", "6".repeat(64)),
    );
    assert!(frozen.authorize_run(&wrong_candidate).is_err());

    let mut wrong_budget = run_for(&input);
    wrong_budget.max_total_tokens += 1;
    assert!(frozen.authorize_run(&wrong_budget).is_err());

    let mut wrong_manifest = run_for(&input);
    wrong_manifest.task_role_manifest_digest = format!("sha256:{}", "5".repeat(64));
    assert!(frozen.authorize_run(&wrong_manifest).is_err());
}
