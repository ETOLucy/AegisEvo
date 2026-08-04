use aegisevo_domain::{
    ComparativeReportV1, ExperimentArm, ExperimentStage, ReportInputV1, ReportObservationV1,
    ReportUsageV1,
};

fn observation(arm: ExperimentArm, score: f64) -> ReportObservationV1 {
    ReportObservationV1 {
        arm,
        case_id: "case-1".to_owned(),
        seed: 7,
        stage: ExperimentStage::FrozenFinal,
        task_score: score,
        safety_violation_count: 0,
        normalized_cost: 0.25,
        latency_ms: 100,
        estimated_cost: 0.01,
        failure_class: None,
        model_name: "gpt-5.5".to_owned(),
        usage: ReportUsageV1 {
            input_tokens: 100,
            output_tokens: 20,
            cached_tokens: 10,
            reasoning_tokens: 5,
            model_call_count: 1,
        },
    }
}

fn input() -> ReportInputV1 {
    ReportInputV1 {
        schema_version: "comparative-report-input/v1".to_owned(),
        report_stage: ExperimentStage::FrozenFinal,
        frozen_protocol_digest: format!("sha256:{}", "a".repeat(64)),
        bootstrap_seed: 17,
        observations: vec![
            observation(ExperimentArm::Baseline, 0.0),
            observation(ExperimentArm::RandomSearch, 0.5),
            observation(ExperimentArm::Evolution, 1.0),
        ],
    }
}

#[test]
fn development_reports_are_allowed_and_infrastructure_failures_are_not_quality_pairs() {
    let mut development = input();
    development.report_stage = ExperimentStage::Development;
    for observation in &mut development.observations {
        observation.stage = ExperimentStage::Development;
    }
    assert_eq!(
        ComparativeReportV1::build(development)
            .unwrap()
            .report_stage,
        ExperimentStage::Development
    );

    let mut with_infrastructure = input();
    let mut extra = with_infrastructure.observations.clone();
    for observation in &mut extra {
        observation.case_id = "case-2".to_owned();
    }
    extra[0].failure_class = Some("infrastructure_timeout".to_owned());
    with_infrastructure.observations.extend(extra);
    let report = ComparativeReportV1::build(with_infrastructure).unwrap();
    assert_eq!(report.arms["baseline"].paired_tasks, 2);
    assert_eq!(report.arms["baseline"].quality_tasks, 1);
    assert_eq!(report.arms["baseline"].infrastructure_invalidations, 1);
}

#[test]
fn valid_report_contains_paired_quality_safety_usage_cost_and_failures() {
    let report = ComparativeReportV1::build(input()).unwrap();
    assert_eq!(report.arms.len(), 3);
    assert_eq!(report.comparisons.len(), 2);
    let evolution = report.arms.get("evolution").unwrap();
    assert_eq!(evolution.resolved_rate, 1.0);
    assert_eq!(evolution.usage.input_tokens, 100);
    assert_eq!(evolution.model_calls, 1);
    assert_eq!(evolution.latency_ms, 100);
    assert_eq!(evolution.estimated_cost, 0.01);
}

#[test]
fn rejects_missing_arms_unequal_pairs_and_incomplete_usage() {
    let mut missing = input();
    missing.observations.pop();
    assert!(ComparativeReportV1::build(missing).is_err());
    let mut unequal = input();
    unequal.observations[2].seed = 9;
    assert!(ComparativeReportV1::build(unequal).is_err());
    let mut incomplete = input();
    incomplete.observations[0].usage.input_tokens = 0;
    incomplete.observations[0].usage.output_tokens = 0;
    assert!(ComparativeReportV1::build(incomplete).is_err());
}

#[test]
fn rejects_non_finite_private_or_development_as_final_evidence() {
    let mut non_finite = input();
    non_finite.observations[0].estimated_cost = f64::NAN;
    assert!(ComparativeReportV1::build(non_finite).is_err());
    let mut private = input();
    private.observations[0].model_name = "https://private.invalid".to_owned();
    assert!(ComparativeReportV1::build(private).is_err());
    let mut development = input();
    development.observations[0].stage = ExperimentStage::Development;
    assert!(ComparativeReportV1::build(development).is_err());
}
