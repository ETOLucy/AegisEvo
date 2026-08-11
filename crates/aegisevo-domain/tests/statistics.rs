use aegisevo_domain::{
    BootstrapConfig, DomainError, PairwiseDecision, RawComparison, clopper_pearson, holm_adjust,
    paired_bootstrap, tiered_minimum_effect,
};

fn config(seed: u64) -> BootstrapConfig {
    BootstrapConfig {
        seed,
        minimum_effect: 0.02,
        challenger_safety_veto: false,
    }
}

fn baseline() -> Vec<f64> {
    vec![0.40, 0.50, 0.45, 0.55, 0.60, 0.35, 0.65, 0.50]
}

fn challenger() -> Vec<f64> {
    vec![0.62, 0.70, 0.63, 0.74, 0.79, 0.55, 0.82, 0.69]
}

#[test]
fn paired_bootstrap_is_reproducible_for_the_same_seed() {
    let first =
        paired_bootstrap(&baseline(), &challenger(), config(17)).expect("inputs should be valid");
    let second =
        paired_bootstrap(&baseline(), &challenger(), config(17)).expect("inputs should be valid");

    assert_eq!(first, second);
}

#[test]
fn clear_improvement_passes_the_pairwise_gate() {
    let decision = paired_bootstrap(&[0.4; 8], &[0.7; 8], config(17))
        .expect("constant paired samples should be valid");

    assert!(decision.passed);
    assert!(decision.lower_bound > 0.02);
    assert_eq!(decision.resamples, 10_000);
}

#[test]
fn identical_inputs_do_not_pass() {
    let decision =
        paired_bootstrap(&baseline(), &baseline(), config(17)).expect("inputs should be valid");

    assert!(!decision.passed);
    assert_eq!(decision.mean_difference, 0.0);
    assert_eq!(decision.lower_bound, 0.0);
    assert_eq!(decision.upper_bound, 0.0);
}

#[test]
fn improvement_below_minimum_effect_does_not_pass() {
    let decision = paired_bootstrap(&[0.5; 8], &[0.51; 8], config(17))
        .expect("constant paired samples should be valid");

    assert!(!decision.passed);
    assert!(decision.lower_bound < 0.02);
}

#[test]
fn mismatched_case_counts_are_rejected() {
    assert!(matches!(
        paired_bootstrap(&[0.4, 0.5], &[0.6], config(17)),
        Err(DomainError::StatisticalInput(message)) if message.contains("case counts")
    ));
}

#[test]
fn non_finite_case_values_are_rejected() {
    assert!(matches!(
        paired_bootstrap(&[0.4, f64::NAN], &[0.6, 0.7], config(17)),
        Err(DomainError::StatisticalInput(message)) if message.contains("finite")
    ));
}

#[test]
fn challenger_safety_veto_overrides_clear_improvement() {
    let mut vetoed = config(17);
    vetoed.challenger_safety_veto = true;

    let decision = paired_bootstrap(&[0.4; 8], &[0.7; 8], vetoed)
        .expect("constant paired samples should be valid");

    assert!(!decision.passed);
    assert!(decision.hard_vetoed);
    assert!(!decision.safety_gate_passed);
    assert!(decision.statistically_significant);
}

#[test]
fn statistical_significance_is_independent_of_the_safety_gate() {
    let mut vetoed = config(17);
    vetoed.challenger_safety_veto = true;

    let decision = paired_bootstrap(&[0.4; 8], &[0.7; 8], vetoed)
        .expect("constant paired samples should be valid");

    assert!(decision.statistically_significant);
    assert!(!decision.safety_gate_passed);
    assert!(decision.hard_vetoed);
    assert!(!decision.passed);
}

#[test]
fn insignificant_improvement_without_safety_veto_does_not_pass() {
    let decision = paired_bootstrap(&[0.5; 8], &[0.51; 8], config(17))
        .expect("constant paired samples should be valid");

    assert!(!decision.statistically_significant);
    assert!(decision.safety_gate_passed);
    assert!(!decision.hard_vetoed);
    assert!(!decision.passed);
}

#[test]
fn significant_and_safe_improvement_passes_with_both_components() {
    let decision = paired_bootstrap(&[0.4; 8], &[0.7; 8], config(17))
        .expect("constant paired samples should be valid");

    assert!(decision.passed);
    assert!(decision.statistically_significant);
    assert!(decision.safety_gate_passed);
    assert!(!decision.hard_vetoed);
}

#[test]
fn pairwise_decision_serializes_and_deserializes_round_trip() {
    let decision = paired_bootstrap(&[0.4; 8], &[0.7; 8], config(17))
        .expect("constant paired samples should be valid");

    let json = serde_json::to_string(&decision).expect("decision should serialize");
    let restored: PairwiseDecision =
        serde_json::from_str(&json).expect("decision should deserialize");

    assert_eq!(restored, decision);

    let parsed: serde_json::Value =
        serde_json::from_str(&json).expect("serialized decision should be valid JSON");
    assert_eq!(parsed["statistically_significant"], true);
    assert_eq!(parsed["safety_gate_passed"], true);
    assert_eq!(parsed["hard_vetoed"], false);
    assert_eq!(parsed["passed"], true);
    assert_eq!(parsed["sample_size"], 8);
    assert_eq!(parsed["ci_width"], decision.ci_width);
    assert_eq!(parsed["effect_size_h"], decision.effect_size_h);
    assert!(
        parsed["effect_size_h"]
            .as_f64()
            .expect("effect size")
            .is_finite()
    );
    assert!(parsed["effect_size_h"].as_f64().expect("effect size") > 0.0);
    assert_eq!(parsed["rejection_reason"], serde_json::Value::Null);
    assert!(parsed["warnings"].is_array());
    assert!(
        parsed["warnings"]
            .as_array()
            .expect("warnings should be an array")
            .iter()
            .any(|warning| warning.as_str().unwrap_or_default().contains("small sample"))
    );
}

#[test]
fn legacy_pairwise_decision_json_without_new_fields_still_deserializes() {
    let json = r#"{
        "mean_difference": 0.3,
        "lower_bound": 0.25,
        "upper_bound": 0.35,
        "minimum_effect": 0.02,
        "resamples": 10000,
        "statistically_significant": true,
        "safety_gate_passed": true,
        "hard_vetoed": false,
        "passed": true
    }"#;

    let restored: PairwiseDecision =
        serde_json::from_str(json).expect("legacy JSON without new fields should deserialize");

    assert_eq!(restored.ci_width, 0.0);
    assert_eq!(restored.sample_size, 0);
    assert!(restored.warnings.is_empty());
    assert_eq!(restored.effect_size_h, 0.0);
    assert!(restored.rejection_reason.is_none());
}

#[test]
fn small_sample_size_produces_a_warning() {
    let decision = paired_bootstrap(&[0.4; 8], &[0.7; 8], config(17))
        .expect("constant paired samples should be valid");

    assert!(!decision.warnings.is_empty());
    assert!(
        decision
            .warnings
            .iter()
            .any(|warning| warning.contains("small sample"))
    );
}

#[test]
fn large_sample_has_no_small_sample_warning() {
    let decision = paired_bootstrap(&[0.4; 40], &[0.7; 40], config(17))
        .expect("constant paired samples should be valid");

    assert!(
        !decision
            .warnings
            .iter()
            .any(|warning| warning.contains("small sample"))
    );
}

#[test]
fn ci_width_is_non_negative_and_matches_bounds() {
    let decision = paired_bootstrap(&baseline(), &challenger(), config(17))
        .expect("inputs should be valid");

    let expected = decision.upper_bound - decision.lower_bound;
    assert!((decision.ci_width - expected).abs() < 1e-9);
    assert!(decision.ci_width >= 0.0);
}

#[test]
fn sample_size_is_reported() {
    let champion = baseline();
    let challenger = challenger();
    let decision = paired_bootstrap(&champion, &challenger, config(17))
        .expect("inputs should be valid");

    assert_eq!(decision.sample_size, champion.len());
    assert_eq!(decision.sample_size, 8);
}

#[test]
fn effect_size_h_is_reported_and_non_negative() {
    let decision = paired_bootstrap(&[0.4; 8], &[0.7; 8], config(17))
        .expect("constant paired samples should be valid");

    assert!(decision.effect_size_h.is_finite());
    assert!(decision.effect_size_h > 0.0);

    let identical =
        paired_bootstrap(&baseline(), &baseline(), config(17)).expect("inputs should be valid");
    assert!(identical.effect_size_h.abs() < 1e-12);

    let regressed = paired_bootstrap(&[0.7; 8], &[0.4; 8], config(17))
        .expect("constant paired samples should be valid");
    assert!(regressed.effect_size_h < 0.0);
}

#[test]
fn rejection_reason_distinguishes_safety_veto_from_insignificance() {
    let mut vetoed = config(17);
    vetoed.challenger_safety_veto = true;
    let veto_decision = paired_bootstrap(&[0.4; 8], &[0.7; 8], vetoed)
        .expect("constant paired samples should be valid");
    assert_eq!(
        veto_decision.rejection_reason.as_deref(),
        Some("safety_veto")
    );

    let insignificant = paired_bootstrap(&[0.5; 8], &[0.51; 8], config(17))
        .expect("constant paired samples should be valid");
    assert_eq!(
        insignificant.rejection_reason.as_deref(),
        Some("not_significant")
    );

    let passing = paired_bootstrap(&[0.4; 8], &[0.7; 8], config(17))
        .expect("constant paired samples should be valid");
    assert!(passing.passed);
    assert!(passing.rejection_reason.is_none());
}

#[test]
fn tiered_minimum_effect_matches_spec() {
    assert_eq!(tiered_minimum_effect(500), 0.03);
    assert_eq!(tiered_minimum_effect(300), 0.03);
    assert_eq!(tiered_minimum_effect(200), 0.05);
    assert_eq!(tiered_minimum_effect(100), 0.05);
    assert_eq!(tiered_minimum_effect(50), 0.10);
    assert_eq!(tiered_minimum_effect(8), 0.10);
    // n == 0 falls into the smallest tier (0.10) rather than panicking.
    assert_eq!(tiered_minimum_effect(0), 0.10);
}

#[test]
fn clopper_pearson_matches_known_value() {
    let (lower, upper) = clopper_pearson(3, 8, 0.05);
    assert!(
        (lower - 0.085).abs() < 0.01,
        "expected lower ~0.085, got {lower}"
    );
    assert!(
        (upper - 0.755).abs() < 0.01,
        "expected upper ~0.755, got {upper}"
    );

    let (zero_lower, zero_upper) = clopper_pearson(0, 8, 0.05);
    assert_eq!(zero_lower, 0.0);
    assert!(zero_upper > 0.0 && zero_upper < 1.0);

    let (full_lower, full_upper) = clopper_pearson(8, 8, 0.05);
    assert_eq!(full_upper, 1.0);
    assert!(full_lower > 0.0 && full_lower < 1.0);
}

#[test]
fn small_sample_tier_warning_is_emitted() {
    // n = 8 with minimum_effect = 0.02: the tiered recommendation is 0.10,
    // so the analysis should surface a non-blocking warning.
    let decision = paired_bootstrap(&[0.4; 8], &[0.7; 8], config(17))
        .expect("constant paired samples should be valid");

    assert!(
        decision
            .warnings
            .iter()
            .any(|warning| warning.contains("tier") || warning.contains("minimum_effect")),
        "expected a tier warning, got {:?}",
        decision.warnings
    );
}

#[test]
fn holm_correction_is_step_down_and_deterministic() {
    let adjusted = holm_adjust(&[
        RawComparison {
            candidate_id: "cand_c".to_owned(),
            raw_p_value: 0.04,
            family_alpha: 0.05,
        },
        RawComparison {
            candidate_id: "cand_a".to_owned(),
            raw_p_value: 0.01,
            family_alpha: 0.05,
        },
        RawComparison {
            candidate_id: "cand_b".to_owned(),
            raw_p_value: 0.03,
            family_alpha: 0.05,
        },
    ]);

    assert_eq!(
        adjusted
            .iter()
            .map(|comparison| comparison.candidate_id.as_str())
            .collect::<Vec<_>>(),
        vec!["cand_a", "cand_b", "cand_c"]
    );
    assert!(adjusted[0].rejected);
    assert!(!adjusted[1].rejected);
    assert!(!adjusted[2].rejected);
}
