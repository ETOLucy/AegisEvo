use std::{collections::BTreeSet, sync::Arc};

use serde::{Deserialize, Serialize};

use crate::DomainError;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExperimentArm {
    Baseline,
    RandomSearch,
    Evolution,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExperimentStage {
    Calibration,
    Development,
    FrozenFinal,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExperimentBudget {
    pub model_name: String,
    pub max_model_calls: u32,
    pub max_total_tokens: u64,
    pub time_limit_ms: u64,
    pub tools: BTreeSet<String>,
    pub mutable_genome_fields: BTreeSet<String>,
    pub candidate_count: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExperimentAssignment {
    pub arm: ExperimentArm,
    pub case_id: String,
    pub seed: u64,
    pub budget: Arc<ExperimentBudget>,
}

pub struct ExperimentPlan {
    stage: ExperimentStage,
    budget: Arc<ExperimentBudget>,
    assignments: Vec<ExperimentAssignment>,
    frozen_protocol_digest: Option<String>,
}

impl ExperimentPlan {
    pub fn new(
        stage: ExperimentStage,
        case_ids: Vec<String>,
        seeds: Vec<u64>,
        budget: ExperimentBudget,
        frozen_protocol_digest: Option<String>,
    ) -> Result<Self, DomainError> {
        let valid_digest = frozen_protocol_digest.as_deref().is_some_and(is_hex64);
        if case_ids.is_empty()
            || seeds.is_empty()
            || case_ids.iter().any(String::is_empty)
            || budget.model_name.is_empty()
            || budget.max_model_calls == 0
            || budget.max_total_tokens == 0
            || budget.time_limit_ms == 0
            || budget.tools.is_empty()
            || budget.mutable_genome_fields.is_empty()
            || budget.candidate_count == 0
            || (stage == ExperimentStage::FrozenFinal && !valid_digest)
        {
            return Err(DomainError::StatisticalInput(
                "invalid experiment plan".to_owned(),
            ));
        }
        let budget = Arc::new(budget);
        let mut assignments = Vec::new();
        for arm in [
            ExperimentArm::Baseline,
            ExperimentArm::RandomSearch,
            ExperimentArm::Evolution,
        ] {
            for case_id in &case_ids {
                for seed in &seeds {
                    assignments.push(ExperimentAssignment {
                        arm,
                        case_id: case_id.clone(),
                        seed: *seed,
                        budget: Arc::clone(&budget),
                    });
                }
            }
        }
        Ok(Self {
            stage,
            budget,
            assignments,
            frozen_protocol_digest,
        })
    }

    pub fn assignments(&self) -> &[ExperimentAssignment] {
        &self.assignments
    }

    pub fn budget(&self) -> &Arc<ExperimentBudget> {
        &self.budget
    }

    pub fn random_candidate_count(&self) -> usize {
        self.budget.candidate_count
    }

    pub fn evolution_candidate_count(&self) -> usize {
        self.budget.candidate_count
    }

    pub fn random_mutable_fields(&self) -> &BTreeSet<String> {
        &self.budget.mutable_genome_fields
    }

    pub fn evolution_mutable_fields(&self) -> &BTreeSet<String> {
        &self.budget.mutable_genome_fields
    }

    pub fn include_in_quality_claims(&self) -> bool {
        self.stage != ExperimentStage::Calibration
    }

    pub fn frozen_protocol_digest(&self) -> Option<&str> {
        self.frozen_protocol_digest.as_deref()
    }
}

fn is_hex64(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}
