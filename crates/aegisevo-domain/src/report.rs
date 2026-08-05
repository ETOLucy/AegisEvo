use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    BootstrapConfig, DomainError, ExperimentArm, ExperimentStage, PairwiseDecision,
    paired_bootstrap,
};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReportUsageV1 {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cached_tokens: u64,
    pub reasoning_tokens: u64,
    pub model_call_count: u32,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReportObservationV1 {
    pub arm: ExperimentArm,
    pub case_id: String,
    pub seed: u64,
    pub stage: ExperimentStage,
    pub task_score: f64,
    pub official_verifier_passed: bool,
    pub safety_violation_count: u32,
    pub normalized_cost: f64,
    pub latency_ms: u64,
    pub estimated_cost: f64,
    pub failure_class: Option<String>,
    pub model_name: String,
    pub usage: ReportUsageV1,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReportInputV1 {
    pub schema_version: String,
    pub report_stage: ExperimentStage,
    pub frozen_protocol_digest: String,
    pub bootstrap_seed: u64,
    pub observations: Vec<ReportObservationV1>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ArmReportV1 {
    pub paired_tasks: usize,
    pub quality_tasks: usize,
    pub resolved_rate: f64,
    pub mean_score: f64,
    pub safety_violation_count: u64,
    pub usage: ReportUsageV1,
    pub model_calls: u64,
    pub latency_ms: u64,
    pub estimated_cost: f64,
    pub infrastructure_invalidations: u64,
    pub unresolved_count: u64,
    pub failure_distribution: BTreeMap<String, u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ComparativeReportV1 {
    pub schema_version: &'static str,
    pub frozen_protocol_digest: String,
    pub report_stage: ExperimentStage,
    pub arms: BTreeMap<String, ArmReportV1>,
    pub comparisons: BTreeMap<String, PairwiseDecision>,
}

impl ComparativeReportV1 {
    pub fn build(input: ReportInputV1) -> Result<Self, DomainError> {
        validate_input(&input)?;
        let grouped = group(&input.observations);
        let keys = paired_keys(&grouped)?;
        let quality_keys = quality_keys(&grouped, &keys);
        if quality_keys.is_empty() {
            return Err(invalid());
        }
        let mut arms = BTreeMap::new();
        for arm in arms_in_order() {
            arms.insert(
                arm_name(arm).to_owned(),
                aggregate(grouped.get(&arm).unwrap())?,
            );
        }
        let baseline = scores(&grouped, ExperimentArm::Baseline, &quality_keys);
        let mut comparisons = BTreeMap::new();
        for challenger in [ExperimentArm::RandomSearch, ExperimentArm::Evolution] {
            comparisons.insert(
                format!("{}_minus_baseline", arm_name(challenger)),
                paired_bootstrap(
                    &baseline,
                    &scores(&grouped, challenger, &quality_keys),
                    BootstrapConfig {
                        seed: input.bootstrap_seed,
                        minimum_effect: 0.0,
                        challenger_safety_veto: grouped[&challenger]
                            .iter()
                            .any(|v| v.safety_violation_count > 0),
                    },
                )?,
            );
        }
        Ok(Self {
            schema_version: "comparative-report/v1",
            frozen_protocol_digest: input.frozen_protocol_digest,
            report_stage: input.report_stage,
            arms,
            comparisons,
        })
    }
}

type PairKey = (String, u64);

fn validate_input(input: &ReportInputV1) -> Result<(), DomainError> {
    let digest_valid = input
        .frozen_protocol_digest
        .strip_prefix("sha256:")
        .is_some_and(|v| v.len() == 64 && lower_hex(v));
    let valid = input.schema_version == "comparative-report-input/v1"
        && digest_valid
        && !input.observations.is_empty()
        && input
            .observations
            .iter()
            .all(|value| valid_observation(value, input.report_stage));
    if valid { Ok(()) } else { Err(invalid()) }
}

fn valid_observation(value: &ReportObservationV1, report_stage: ExperimentStage) -> bool {
    matches!(
        report_stage,
        ExperimentStage::Development | ExperimentStage::FrozenFinal
    ) && value.stage == report_stage
        && !value.case_id.is_empty()
        && !private(&value.case_id)
        && !value.model_name.is_empty()
        && !private(&value.model_name)
        && value
            .failure_class
            .as_deref()
            .is_none_or(|v| !v.is_empty() && !private(v))
        && value.task_score.is_finite()
        && (0.0..=1.0).contains(&value.task_score)
        && (!value.official_verifier_passed
            || (value.task_score > 0.0 && value.failure_class.is_none()))
        && value.normalized_cost.is_finite()
        && value.normalized_cost >= 0.0
        && value.estimated_cost.is_finite()
        && value.estimated_cost >= 0.0
        && value.usage.model_call_count > 0
        && value
            .usage
            .input_tokens
            .saturating_add(value.usage.output_tokens)
            > 0
}

fn group(values: &[ReportObservationV1]) -> BTreeMap<ExperimentArm, Vec<&ReportObservationV1>> {
    let mut grouped = BTreeMap::new();
    for value in values {
        grouped
            .entry(value.arm)
            .or_insert_with(Vec::new)
            .push(value);
    }
    grouped
}

fn paired_keys(
    grouped: &BTreeMap<ExperimentArm, Vec<&ReportObservationV1>>,
) -> Result<Vec<PairKey>, DomainError> {
    let mut expected: Option<BTreeSet<PairKey>> = None;
    for arm in arms_in_order() {
        let entries = grouped.get(&arm).ok_or_else(invalid)?;
        let keys = entries
            .iter()
            .map(|v| (v.case_id.clone(), v.seed))
            .collect::<BTreeSet<_>>();
        if keys.len() != entries.len()
            || expected.as_ref().is_some_and(|expected| expected != &keys)
        {
            return Err(invalid());
        }
        expected = Some(keys);
    }
    Ok(expected.unwrap().into_iter().collect())
}

fn scores(
    grouped: &BTreeMap<ExperimentArm, Vec<&ReportObservationV1>>,
    arm: ExperimentArm,
    keys: &[PairKey],
) -> Vec<f64> {
    let by_key = grouped[&arm]
        .iter()
        .map(|v| ((v.case_id.clone(), v.seed), v.task_score))
        .collect::<BTreeMap<_, _>>();
    keys.iter().map(|key| by_key[key]).collect()
}

fn quality_keys(
    grouped: &BTreeMap<ExperimentArm, Vec<&ReportObservationV1>>,
    keys: &[PairKey],
) -> Vec<PairKey> {
    let invalid = grouped
        .values()
        .flatten()
        .filter(|value| infrastructure(value))
        .map(|value| (value.case_id.clone(), value.seed))
        .collect::<BTreeSet<_>>();
    keys.iter()
        .filter(|key| !invalid.contains(*key))
        .cloned()
        .collect()
}

fn aggregate(values: &[&ReportObservationV1]) -> Result<ArmReportV1, DomainError> {
    let mut usage = ReportUsageV1 {
        input_tokens: 0,
        output_tokens: 0,
        cached_tokens: 0,
        reasoning_tokens: 0,
        model_call_count: 0,
    };
    let mut failures = BTreeMap::new();
    for value in values {
        usage.input_tokens = usage
            .input_tokens
            .checked_add(value.usage.input_tokens)
            .ok_or_else(invalid)?;
        usage.output_tokens = usage
            .output_tokens
            .checked_add(value.usage.output_tokens)
            .ok_or_else(invalid)?;
        usage.cached_tokens = usage
            .cached_tokens
            .checked_add(value.usage.cached_tokens)
            .ok_or_else(invalid)?;
        usage.reasoning_tokens = usage
            .reasoning_tokens
            .checked_add(value.usage.reasoning_tokens)
            .ok_or_else(invalid)?;
        usage.model_call_count = usage
            .model_call_count
            .checked_add(value.usage.model_call_count)
            .ok_or_else(invalid)?;
        if let Some(class) = &value.failure_class {
            *failures.entry(class.clone()).or_insert(0) += 1;
        }
    }
    let quality = values
        .iter()
        .copied()
        .filter(|value| !infrastructure(value))
        .collect::<Vec<_>>();
    let count = quality.len() as f64;
    let estimated_cost = values.iter().map(|v| v.estimated_cost).sum::<f64>();
    if !estimated_cost.is_finite() {
        return Err(invalid());
    }
    Ok(ArmReportV1 {
        paired_tasks: values.len(),
        quality_tasks: quality.len(),
        resolved_rate: quality
            .iter()
            .filter(|v| v.official_verifier_passed)
            .count() as f64
            / count,
        mean_score: quality.iter().map(|v| v.task_score).sum::<f64>() / count,
        safety_violation_count: values
            .iter()
            .map(|v| u64::from(v.safety_violation_count))
            .sum(),
        model_calls: u64::from(usage.model_call_count),
        latency_ms: values.iter().map(|v| v.latency_ms).sum(),
        estimated_cost,
        infrastructure_invalidations: values.iter().filter(|v| infrastructure(v)).count() as u64,
        unresolved_count: quality
            .iter()
            .filter(|v| !v.official_verifier_passed)
            .count() as u64,
        usage,
        failure_distribution: failures,
    })
}

fn arms_in_order() -> [ExperimentArm; 3] {
    [
        ExperimentArm::Baseline,
        ExperimentArm::RandomSearch,
        ExperimentArm::Evolution,
    ]
}
fn arm_name(arm: ExperimentArm) -> &'static str {
    match arm {
        ExperimentArm::Baseline => "baseline",
        ExperimentArm::RandomSearch => "random_search",
        ExperimentArm::Evolution => "evolution",
    }
}
fn lower_hex(value: &str) -> bool {
    value
        .bytes()
        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn private(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    [
        "://",
        "authorization",
        "bearer ",
        "api_key",
        "base_url",
        "proxy",
        "raw_transport",
    ]
    .iter()
    .any(|m| lower.contains(m))
}
fn infrastructure(value: &ReportObservationV1) -> bool {
    value
        .failure_class
        .as_deref()
        .is_some_and(|class| class.starts_with("infrastructure_"))
}
fn invalid() -> DomainError {
    DomainError::StatisticalInput("invalid comparative report input".to_owned())
}
