use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{DomainError, ExperimentStage};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BaselineQualificationV1 {
    pub schema_version: String,
    pub experiment_id: String,
    pub stage: ExperimentStage,
    pub evaluator_digest: String,
    pub benchmark_digest: String,
    pub baseline_candidate_id: String,
    pub case_count: u64,
    pub gold_validated: u64,
    pub gold_failures: Vec<String>,
    pub genome_qualified: bool,
    pub budget_qualified: bool,
    pub qualified: bool,
}

impl BaselineQualificationV1 {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        experiment_id: &str,
        stage: ExperimentStage,
        evaluator_digest: &str,
        benchmark_digest: &str,
        baseline_candidate_id: &str,
        case_count: u64,
        gold_validated: u64,
        gold_failures: Vec<String>,
        genome_qualified: bool,
        budget_qualified: bool,
    ) -> Result<Self, DomainError> {
        let failures_len = u64::try_from(gold_failures.len()).map_err(|_| invalid())?;
        let valid = !experiment_id.is_empty()
            && !private(experiment_id)
            && stage == ExperimentStage::Development
            && canonical_digest(evaluator_digest)
            && canonical_digest(benchmark_digest)
            && !baseline_candidate_id.is_empty()
            && !private(baseline_candidate_id)
            && case_count > 0
            && gold_validated <= case_count
            && gold_validated + failures_len == case_count
            && gold_failures
                .iter()
                .all(|case| !case.is_empty() && !private(case));
        if !valid {
            return Err(invalid());
        }
        let mut seen = BTreeSet::new();
        if gold_failures.iter().any(|case| !seen.insert(case.clone())) {
            return Err(invalid());
        }
        let qualified = gold_failures.is_empty()
            && gold_validated == case_count
            && genome_qualified
            && budget_qualified;
        Ok(Self {
            schema_version: "baseline-qualification/v1".to_owned(),
            experiment_id: experiment_id.to_owned(),
            stage,
            evaluator_digest: evaluator_digest.to_owned(),
            benchmark_digest: benchmark_digest.to_owned(),
            baseline_candidate_id: baseline_candidate_id.to_owned(),
            case_count,
            gold_validated,
            gold_failures,
            genome_qualified,
            budget_qualified,
            qualified,
        })
    }
}

fn canonical_digest(value: &str) -> bool {
    value
        .strip_prefix("sha256:")
        .is_some_and(|digest| digest.len() == 64 && lower_hex(digest))
}

fn lower_hex(value: &str) -> bool {
    value
        .bytes()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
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
    .any(|marker| lower.contains(marker))
}

fn invalid() -> DomainError {
    DomainError::InvalidBaselineQualification("invalid baseline qualification input".to_owned())
}
