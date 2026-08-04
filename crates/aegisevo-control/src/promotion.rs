use serde::{Deserialize, Serialize};

use crate::{ApprovalId, PromotionStatus};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CreatePromotion {
    pub candidate_id: String,
    pub target_digest: String,
    pub evaluator_digest: String,
    pub channel: String,
    pub gate_decision_id: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CreateApproval {
    pub reason: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TransitionPromotion {
    pub expected_version: u64,
    pub next: PromotionStatus,
    pub approval_id: Option<ApprovalId>,
}

impl TransitionPromotion {
    pub fn new(
        expected_version: u64,
        next: PromotionStatus,
        approval_id: Option<ApprovalId>,
    ) -> Self {
        Self {
            expected_version,
            next,
            approval_id,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PromotionView {
    pub promotion_id: crate::PromotionId,
    pub candidate_id: String,
    pub status: PromotionStatus,
    pub version: u64,
}
