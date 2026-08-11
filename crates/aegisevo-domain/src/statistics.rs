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
    /// Effect size (Cohen's h) of the paired difference: the arcsine
    /// transformation of the challenger/champion means treated as proportions,
    /// h = 2 * (asin(sqrt(p2)) - asin(sqrt(p1))). Reported for context, not
    /// used in the gate decision.
    #[serde(default)]
    pub effect_size_h: f64,
    /// Why the challenger was rejected, if it was. None when passed; otherwise
    /// Some("safety_veto") when the safety gate blocked it or
    /// Some("not_significant") when the improvement was not statistically
    /// significant.
    #[serde(default)]
    pub rejection_reason: Option<String>,
}

/// Tiered minimum-effect recommendation based on the number of paired
/// observations:
/// - n >= 300 -> 0.03
/// - 100 <= n < 300 -> 0.05
/// - n < 100 -> 0.10
///
/// The bootstrap gate itself still uses the caller-provided
/// `BootstrapConfig::minimum_effect`; this helper only surfaces the
/// sample-size-aware recommendation (and feeds the validation warning).
pub fn tiered_minimum_effect(n: usize) -> f64 {
    match n {
        300.. => 0.03,
        100.. => 0.05,
        _ => 0.10,
    }
}

pub fn paired_bootstrap(
    champion: &[f64],
    challenger: &[f64],
    config: BootstrapConfig,
) -> Result<PairwiseDecision, DomainError> {
    let mut warnings = Vec::new();
    validate_inputs(champion, challenger, config, &mut warnings)?;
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
    if sample_size < 30 {
        warnings.push(format!(
            "small sample size (n={sample_size}); bootstrap CI is approximate, consider BCa or larger n"
        ));
    }
    let champion_mean = mean(champion).clamp(0.0, 1.0);
    let challenger_mean = mean(challenger).clamp(0.0, 1.0);
    // Cohen's h: arcsine transformation of the two means as proportions.
    let effect_size_h = 2.0 * (challenger_mean.sqrt().asin() - champion_mean.sqrt().asin());
    let hard_vetoed = config.challenger_safety_veto;
    let safety_gate_passed = !hard_vetoed;
    let statistically_significant = lower_bound > config.minimum_effect;
    let passed = safety_gate_passed && statistically_significant;
    let rejection_reason = if passed {
        None
    } else if hard_vetoed {
        Some("safety_veto".to_owned())
    } else {
        Some("not_significant".to_owned())
    };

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
        effect_size_h,
        rejection_reason,
    })
}

fn validate_inputs(
    champion: &[f64],
    challenger: &[f64],
    config: BootstrapConfig,
    warnings: &mut Vec<String>,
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
    let tiered = tiered_minimum_effect(champion.len());
    if (config.minimum_effect - tiered).abs() > 1e-12 {
        warnings.push(format!(
            "minimum_effect {} may be too strict for n={}; tiered recommendation is {}",
            config.minimum_effect,
            champion.len(),
            tiered
        ));
    }
    Ok(())
}

fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

/// Exact Clopper-Pearson confidence interval for a binomial proportion.
///
/// For small samples (n < 30) the normal approximation is unreliable; use
/// this exact method instead. `k` is the number of successes out of `n`
/// trials, and `alpha` is the two-sided significance level (e.g. 0.05 for a
/// 95% interval). Returns `(lower, upper)`.
///
/// The interval is derived from the Beta distribution: lower =
/// Beta(k, n-k+1) at the alpha/2 quantile and upper = Beta(k+1, n-k) at the
/// 1-alpha/2 quantile, with k=0 pinning the lower bound to 0 and k=n pinning
/// the upper bound to 1.
pub fn clopper_pearson(k: u64, n: u64, alpha: f64) -> (f64, f64) {
    assert!(n > 0, "clopper_pearson requires at least one trial");
    assert!(k <= n, "clopper_pearson requires k <= n");
    assert!(
        (0.0..1.0).contains(&alpha),
        "clopper_pearson requires 0 < alpha < 1"
    );
    let lower = if k == 0 {
        0.0
    } else {
        beta_ppf(alpha / 2.0, k as f64, (n - k + 1) as f64)
    };
    let upper = if k == n {
        1.0
    } else {
        beta_ppf(1.0 - alpha / 2.0, (k + 1) as f64, (n - k) as f64)
    };
    (lower, upper)
}

/// Regularized incomplete beta function I_x(a, b) = B(x; a, b) / B(a, b).
///
/// Uses the Lentz continued-fraction algorithm (Numerical Recipes `betacf`
/// / `betai`). No external statistics dependency.
fn regularized_beta(x: f64, a: f64, b: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let log_prefactor =
        log_gamma(a + b) - log_gamma(a) - log_gamma(b) + a * x.ln() + b * (1.0 - x).ln();
    let prefactor = log_prefactor.exp();
    if x < (a + 1.0) / (a + b + 2.0) {
        prefactor * beta_cf(a, b, x) / a
    } else {
        1.0 - prefactor * beta_cf(b, a, 1.0 - x) / b
    }
}

/// Lentz continued fraction for the incomplete beta function
/// (Numerical Recipes `betacf`).
fn beta_cf(a: f64, b: f64, x: f64) -> f64 {
    const MAX_ITERATIONS: usize = 200;
    const EPSILON: f64 = 1e-14;
    const FLOAT_MIN: f64 = 1e-300;

    let qab = a + b;
    let qap = a + 1.0;
    let qam = a - 1.0;
    let mut c = 1.0;
    let mut d = 1.0 - qab * x / qap;
    if d.abs() < FLOAT_MIN {
        d = FLOAT_MIN;
    }
    d = 1.0 / d;
    let mut h = d;
    for m in 1..=MAX_ITERATIONS {
        let m_f = m as f64;
        let m2_f = (2 * m) as f64;
        let mut aa = m_f * (b - m_f) * x / ((qam + m2_f) * (a + m2_f));
        d = 1.0 + aa * d;
        if d.abs() < FLOAT_MIN {
            d = FLOAT_MIN;
        }
        c = 1.0 + aa / c;
        if c.abs() < FLOAT_MIN {
            c = FLOAT_MIN;
        }
        d = 1.0 / d;
        h *= d * c;
        aa = -(a + m_f) * (qab + m_f) * x / ((a + m2_f) * (qap + m2_f));
        d = 1.0 + aa * d;
        if d.abs() < FLOAT_MIN {
            d = FLOAT_MIN;
        }
        c = 1.0 + aa / c;
        if c.abs() < FLOAT_MIN {
            c = FLOAT_MIN;
        }
        d = 1.0 / d;
        let delta = d * c;
        h *= delta;
        if (delta - 1.0).abs() < EPSILON {
            break;
        }
    }
    h
}

/// Natural logarithm of the Gamma function via the Lanczos approximation
/// (g = 7, n = 9 coefficients from Numerical Recipes).
fn log_gamma(value: f64) -> f64 {
    const COEFFICIENTS: [f64; 9] = [
        0.999_999_999_999_809_93,
        676.520_368_121_885_1,
        -1259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    if value < 0.5 {
        std::f64::consts::PI.ln()
            - (std::f64::consts::PI * value).sin().ln()
            - log_gamma(1.0 - value)
    } else {
        let shifted = value - 1.0;
        let t = shifted + 7.5;
        let mut series = COEFFICIENTS[0];
        for (index, coefficient) in COEFFICIENTS.iter().enumerate().skip(1) {
            series += coefficient / (shifted + index as f64);
        }
        0.5 * (2.0 * std::f64::consts::PI).ln() + (shifted + 0.5) * t.ln() - t + series.ln()
    }
}

/// Quantile of the Beta distribution (inverse regularized CDF) via bisection:
/// tolerance 1e-10 on the CDF argument, at most 200 iterations.
fn beta_ppf(p: f64, a: f64, b: f64) -> f64 {
    if p <= 0.0 {
        return 0.0;
    }
    if p >= 1.0 {
        return 1.0;
    }
    let mut low = 0.0;
    let mut high = 1.0;
    for _ in 0..200 {
        let mid = 0.5 * (low + high);
        if regularized_beta(mid, a, b) < p {
            low = mid;
        } else {
            high = mid;
        }
        if high - low < 1e-10 {
            break;
        }
    }
    0.5 * (low + high)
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
