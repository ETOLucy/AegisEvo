use std::time::Duration;

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::{ControlError, ExperimentId, JobId, ObservationId, TenantId, WorkerId};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Queued,
    Leased,
    Completed,
    Failed,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(transparent)]
pub struct LeaseToken(pub u64);

impl LeaseToken {
    pub fn next(self) -> Result<Self, ControlError> {
        self.0
            .checked_add(1)
            .map(Self)
            .ok_or(ControlError::LeaseLost)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CreateEvaluationJob {
    pub candidate_id: String,
    pub max_attempts: u16,
}

impl CreateEvaluationJob {
    pub fn validate(&self) -> Result<(), ControlError> {
        if !(1..=100).contains(&self.max_attempts) {
            return Err(ControlError::InvalidArgument(
                "max_attempts must be 1..=100",
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClaimJob {
    pub worker_id: WorkerId,
    pub lease_duration: Duration,
}

impl ClaimJob {
    pub fn new(worker_id: WorkerId, lease_duration: Duration) -> Result<Self, ControlError> {
        if !(1..=3600).contains(&lease_duration.as_secs()) {
            return Err(ControlError::InvalidArgument(
                "lease duration must be 1..=3600 seconds",
            ));
        }
        Ok(Self {
            worker_id,
            lease_duration,
        })
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LeasedJob {
    pub tenant_id: TenantId,
    pub job_id: JobId,
    pub experiment_id: ExperimentId,
    pub candidate_id: String,
    pub worker_id: WorkerId,
    pub fencing_token: LeaseToken,
    pub version: u64,
    pub lease_expires_at: OffsetDateTime,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RenewLease {
    pub worker_id: WorkerId,
    pub fencing_token: LeaseToken,
    pub expected_version: u64,
    pub lease_duration: Duration,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CompleteJob {
    pub worker_id: WorkerId,
    pub fencing_token: LeaseToken,
    pub expected_version: u64,
    pub observation_id: ObservationId,
}
