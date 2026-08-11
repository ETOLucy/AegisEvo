use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

use crate::DomainError;

const BOOTSTRAP_RESAMPLES: usize = 10_000;
const LOWER_PERCENTILE_INDEX: usize = 250;
const UPPER_PERCENTILE_INDEX: usize = 9_750;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BootstrapConfig {
    pub seed: u64,
    pub minimum_effect: f64,
    pub challenger_safety_veto: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PairwiseDecision {
    pub mean_difference: f64,
    pub lower_bound: f64,
    pub upper_bound: f64,
    /// Width of the bootstrap confidence interval (upper_bound - lower_bound).
    #[serde(default)]
    pub ci_width: f64,
    pub minimum_effect: f64,
    pub resamples: usize,
    /// Number of paired observations used for the bootstrap.
    #[serde(default)]
    pub sample_size: usize,
    /// Non-blocking warnings about the inputs or the analysis (e.g. small n).
    #[serde(default)]
    pub warnings: Vec<String>,
    /// Whether the lower bootstrap bound exceeds the minimum effect.
    #[serde(default)]
    pub statistically_significant: bool,
    /// Whether the challenger cleared the safety gate (i.e. was not hard-vetoed).
    #[serde(default)]
    pub safety_gate_passed: bool,
    /// Whether the challenger evaluation issued a safety veto.
    pub hard_vetoed: bool,
    /// Whether the challenger passed the pairwise gate: safety gate cleared
    /// AND the improvement is statistically significant.
    pub passed: bool,
}

pub fn paired_bootstrap(
    champion: &[f64],
    challenger: &[f64],
    config: BootstrapConfig,
) -> Result<PairwiseDecision, DomainError> {
    validate_inputs(champion, challenger, config)?;
    let differences = champion
        .iter()
        .zip(challenger)
        .map(|(champion, challenger)| challenger - champion)
        .collect::<Vec<_>>();
    let mean_difference = mean(&differences);

    let mut rng = ChaCha8Rng::seed_from_u64(config.seed);
    let mut distribution = Vec::with_capacity(BOOTSTRAP_RESAMPLES);
    for _ in 0..BOOTSTRAP_RESAMPLES {
        let mut sum = 0.0;
        for _ in 0..differences.len() {
            sum += differences[rng.random_range(0..differences.len())];
        }
        distribution.push(sum / differences.len() as f64);
    }
    distribution.sort_by(f64::total_cmp);
    let lower_bound = distribution[LOWER_PERCENTILE_INDEX];
    let upper_bound = distribution[UPPER_PERCENTILE_INDEX];
    let sample_size = champion.len();
    let ci_width = upper_bound - lower_bound;
    // TODO(BCa): optional bias-corrected and accelerated interval for skewed distributions
    let mut warnings = Vec::new();
    if sample_size < 30 {
        warnings.push(format!(
            "small sample size (n={sample_size}); bootstrap CI is approximate, consider BCa or larger n"
        ));
    }
    let hard_vetoed = config.challenger_safety_veto;
    let safety_gate_passed = !hard_vetoed;
    let statistically_significant = lower_bound > config.minimum_effect;
    let passed = safety_gate_passed && statistically_significant;

    Ok(PairwiseDecision {
        mean_difference,
        lower_bound,
        upper_bound,
        ci_width,
        minimum_effect: config.minimum_effect,
        resamples: BOOTSTRAP_RESAMPLES,
        sample_size,
        warnings,
        statistically_significant,
        safety_gate_passed,
        hard_vetoed,
        passed,
    })
}

fn validate_inputs(
    champion: &[f64],
    challenger: &[f64],
    config: BootstrapConfig,
) -> Result<(), DomainError> {
    if champion.is_empty() {
        return Err(DomainError::StatisticalInput(
            "paired case inputs cannot be empty".to_owned(),
        ));
    }
    if champion.len() != challenger.len() {
        return Err(DomainError::StatisticalInput(
            "champion and challenger case counts differ".to_owned(),
        ));
    }
    if champion
        .iter()
        .chain(challenger)
        .any(|value| !value.is_finite())
    {
        return Err(DomainError::StatisticalInput(
            "case utilities must be finite".to_owned(),
        ));
    }
    if !config.minimum_effect.is_finite() || config.minimum_effect < 0.0 {
        return Err(DomainError::StatisticalInput(
            "minimum effect must be finite and non-negative".to_owned(),
        ));
    }
    Ok(())
}

fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RawComparison {
    pub candidate_id: String,
    pub raw_p_value: f64,
    pub family_alpha: f64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AdjustedComparison {
    pub candidate_id: String,
    pub raw_p_value: f64,
    pub threshold: f64,
    pub rejected: bool,
}

pub fn holm_adjust(family: &[RawComparison]) -> Vec<AdjustedComparison> {
    let mut ranked = family.to_vec();
    ranked.sort_by(|left, right| {
        left.raw_p_value
            .total_cmp(&right.raw_p_value)
            .then_with(|| left.candidate_id.cmp(&right.candidate_id))
    });

    let mut rejection_open = true;
    let mut adjusted = ranked
        .into_iter()
        .enumerate()
        .map(|(rank, comparison)| {
            let threshold = comparison.family_alpha / (family.len() - rank) as f64;
            let rejected = rejection_open
                && comparison.raw_p_value.is_finite()
                && (0.0..=1.0).contains(&comparison.raw_p_value)
                && comparison.raw_p_value <= threshold;
            if !rejected {
                rejection_open = false;
            }
            AdjustedComparison {
                candidate_id: comparison.candidate_id,
                raw_p_value: comparison.raw_p_value,
                threshold,
                rejected,
            }
        })
        .collect::<Vec<_>>();
    adjusted.sort_by(|left, right| left.candidate_id.cmp(&right.candidate_id));
    adjusted
}
