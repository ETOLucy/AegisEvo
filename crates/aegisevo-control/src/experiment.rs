use aegisevo_domain::CandidateGenomeV1;
use serde::{Deserialize, Serialize};

use crate::{ControlError, ExperimentId, TenantId};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExperimentStatus {
    Created,
    Running,
    Closed,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CreateExperiment {
    pub name: String,
    pub target_id: String,
    pub target_commit: String,
}

impl CreateExperiment {
    pub fn validate(&self) -> Result<(), ControlError> {
        if self.name.is_empty() || self.name.len() > 200 {
            return Err(ControlError::InvalidArgument("invalid experiment name"));
        }
        if self.target_id.is_empty() || self.target_id.len() > 200 {
            return Err(ControlError::InvalidArgument("invalid target_id"));
        }
        if self.target_commit.len() != 40
            || !self
                .target_commit
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(ControlError::InvalidArgument(
                "target_commit must be a full lowercase SHA-1",
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExperimentView {
    pub tenant_id: TenantId,
    pub experiment_id: ExperimentId,
    pub name: String,
    pub target_id: String,
    pub target_commit: String,
    pub status: ExperimentStatus,
    pub version: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AddCandidate {
    pub genome: CandidateGenomeV1,
    #[serde(default)]
    pub parent_candidate_ids: Vec<String>,
    pub proposal_kind: Option<String>,
    pub structured_patch_digest: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CandidateView {
    pub tenant_id: TenantId,
    pub experiment_id: ExperimentId,
    pub candidate_id: String,
    pub genome_digest: String,
    pub parent_candidate_ids: Vec<String>,
}
