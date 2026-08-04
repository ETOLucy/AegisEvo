use std::{collections::BTreeSet, sync::Arc};

use aegisevo_domain::{ExperimentArm, ExperimentBudget, ExperimentPlan, ExperimentStage};

fn budget() -> ExperimentBudget {
    ExperimentBudget {
        model_name: "fixture-model".to_owned(),
        max_model_calls: 8,
        max_total_tokens: 16_000,
        time_limit_ms: 120_000,
        tools: BTreeSet::from(["search".to_owned(), "read".to_owned(), "edit".to_owned()]),
        mutable_genome_fields: BTreeSet::from([
            "prompts".to_owned(),
            "retrieval_policy".to_owned(),
            "harness_parameters".to_owned(),
        ]),
        candidate_count: 12,
    }
}

#[test]
fn all_arms_share_paired_tasks_and_the_same_budget() {
    let plan = ExperimentPlan::new(
        ExperimentStage::Development,
        vec!["case-a".to_owned(), "case-b".to_owned()],
        vec![17, 29],
        budget(),
        None,
    )
    .unwrap();

    let assignments = plan.assignments();
    for arm in [
        ExperimentArm::Baseline,
        ExperimentArm::RandomSearch,
        ExperimentArm::Evolution,
    ] {
        let arm_assignments = assignments
            .iter()
            .filter(|item| item.arm == arm)
            .collect::<Vec<_>>();
        assert_eq!(arm_assignments.len(), 4);
        assert!(
            arm_assignments
                .iter()
                .all(|item| Arc::ptr_eq(&item.budget, plan.budget()))
        );
    }
    assert_eq!(
        plan.random_candidate_count(),
        plan.evolution_candidate_count()
    );
    assert_eq!(
        plan.random_mutable_fields(),
        plan.evolution_mutable_fields()
    );
}

#[test]
fn final_stage_requires_a_frozen_protocol_and_calibration_is_excluded() {
    assert!(
        ExperimentPlan::new(
            ExperimentStage::FrozenFinal,
            vec!["case".to_owned()],
            vec![1],
            budget(),
            None,
        )
        .is_err()
    );

    let calibration = ExperimentPlan::new(
        ExperimentStage::Calibration,
        vec!["case".to_owned()],
        vec![1],
        budget(),
        None,
    )
    .unwrap();
    assert!(!calibration.include_in_quality_claims());
}
