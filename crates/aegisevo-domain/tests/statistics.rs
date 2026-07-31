use aegisevo_domain::{BootstrapConfig, DomainError, RawComparison, holm_adjust, paired_bootstrap};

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
