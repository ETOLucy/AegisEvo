use std::collections::BTreeSet;

use aegisevo_domain::{ExperimentBudget, FrozenProtocolInputV1, FrozenProtocolV1};

fn input() -> FrozenProtocolInputV1 {
    FrozenProtocolInputV1 {
        experiment_id: "experiment-final-1".to_owned(),
        model_name: "gpt-5.5".to_owned(),
        model_version: "2026-08-01".to_owned(),
        candidate_id: format!("cand_{}", "a".repeat(64)),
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
        Box::new(|v| v.candidate_id = format!("cand_{}", "f".repeat(64))),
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
fn frozen_records_verify_their_stored_digest() {
    let frozen = FrozenProtocolV1::freeze(input()).unwrap();
    assert!(frozen.verify_digest().is_ok());
}
