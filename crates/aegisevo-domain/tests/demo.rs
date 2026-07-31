use aegisevo_domain::{PromotionStatus, demo_report_digest, run_fixture_experiment};

#[test]
fn fixture_experiment_meets_phase_1a_acceptance() {
    let report = run_fixture_experiment(17).expect("fixture experiment should run");

    assert_eq!(report.candidate_count, 12);
    assert_eq!(report.case_count, 8);
    assert!(report.niche_count >= 4);
    assert!(report.safety_veto_count >= 1);
    assert_eq!(report.lineage_edge_count, 11);
    assert!(report.pairwise_decision_id.starts_with("gate_"));
    assert!(report.pairwise_decision.passed);
    assert!(report.promotion_history.contains(&PromotionStatus::Active));
    assert!(
        report
            .promotion_history
            .contains(&PromotionStatus::RolledBack)
    );
}

#[test]
fn fixture_experiment_accepts_the_maximum_seed_reproducibly() {
    let first = run_fixture_experiment(u64::MAX).expect("maximum seed should be valid");
    let second = run_fixture_experiment(u64::MAX).expect("maximum seed should remain valid");

    assert_eq!(first, second);
}

#[test]
fn fixture_experiment_is_reproducible_for_the_same_seed() {
    let first = run_fixture_experiment(17).expect("first fixture experiment should run");
    let second = run_fixture_experiment(17).expect("second fixture experiment should run");

    assert_eq!(first, second);
    assert_eq!(
        demo_report_digest(&first).expect("first report should hash"),
        demo_report_digest(&second).expect("second report should hash")
    );
}
