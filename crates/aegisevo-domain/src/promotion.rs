use serde::{Deserialize, Serialize};

use crate::DomainError;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PromotionStatus {
    Evaluated,
    Challenger,
    Rejected,
    Canary,
    Active,
    RolledBack,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PromotionTransitionEvidence {
    pub target_pack_id: String,
    pub target_digest: String,
    pub evaluator_digest: String,
    pub gate_decision_id: String,
    pub approval_id: Option<String>,
    pub actor_id: String,
    pub reason: String,
    pub workflow_timestamp_ms: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PromotionTransition {
    pub previous_status: PromotionStatus,
    pub next_status: PromotionStatus,
    pub version: u64,
    pub gate_decision_id: String,
    pub approval_id: Option<String>,
    pub actor_id: String,
    pub reason: String,
    pub workflow_timestamp_ms: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PromotionRecord {
    promotion_id: String,
    candidate_id: String,
    target_pack_id: String,
    target_digest: String,
    evaluator_digest: String,
    promotion_channel: String,
    status: PromotionStatus,
    version: u64,
    history: Vec<PromotionTransition>,
}

impl PromotionRecord {
    pub fn new_evaluated(
        promotion_id: &str,
        candidate_id: &str,
        target_pack_id: &str,
        target_digest: &str,
        evaluator_digest: &str,
        promotion_channel: &str,
    ) -> Self {
        Self {
            promotion_id: promotion_id.to_owned(),
            candidate_id: candidate_id.to_owned(),
            target_pack_id: target_pack_id.to_owned(),
            target_digest: target_digest.to_owned(),
            evaluator_digest: evaluator_digest.to_owned(),
            promotion_channel: promotion_channel.to_owned(),
            status: PromotionStatus::Evaluated,
            version: 0,
            history: Vec::new(),
        }
    }

    pub fn status(&self) -> PromotionStatus {
        self.status
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn history(&self) -> &[PromotionTransition] {
        &self.history
    }

    pub fn transition(
        mut self,
        expected_version: u64,
        next: PromotionStatus,
        evidence: PromotionTransitionEvidence,
    ) -> Result<Self, DomainError> {
        if expected_version != self.version {
            return Err(DomainError::VersionConflict {
                expected: expected_version,
                actual: self.version,
            });
        }
        if evidence.target_pack_id != self.target_pack_id
            || evidence.target_digest != self.target_digest
            || evidence.evaluator_digest != self.evaluator_digest
        {
            return Err(DomainError::PromotionEvidenceMismatch);
        }
        validate_evidence(&evidence)?;
        if self.status == PromotionStatus::Challenger
            && next == PromotionStatus::Canary
            && evidence
                .approval_id
                .as_ref()
                .is_none_or(|approval_id| approval_id.is_empty())
        {
            return Err(DomainError::PromotionApprovalRequired);
        }
        if !is_legal(self.status, next) {
            return Err(DomainError::IllegalPromotionTransition {
                from: format!("{:?}", self.status),
                to: format!("{next:?}"),
            });
        }

        let version = self.version.checked_add(1).ok_or_else(|| {
            DomainError::IncompletePromotionEvidence("version overflow".to_owned())
        })?;
        self.history.push(PromotionTransition {
            previous_status: self.status,
            next_status: next,
            version,
            gate_decision_id: evidence.gate_decision_id,
            approval_id: evidence.approval_id,
            actor_id: evidence.actor_id,
            reason: evidence.reason,
            workflow_timestamp_ms: evidence.workflow_timestamp_ms,
        });
        self.status = next;
        self.version = version;
        Ok(self)
    }
}

fn validate_evidence(evidence: &PromotionTransitionEvidence) -> Result<(), DomainError> {
    for (name, value) in [
        ("gate_decision_id", evidence.gate_decision_id.as_str()),
        ("actor_id", evidence.actor_id.as_str()),
        ("reason", evidence.reason.as_str()),
    ] {
        if value.trim().is_empty() {
            return Err(DomainError::IncompletePromotionEvidence(name.to_owned()));
        }
    }
    Ok(())
}

fn is_legal(from: PromotionStatus, to: PromotionStatus) -> bool {
    matches!(
        (from, to),
        (PromotionStatus::Evaluated, PromotionStatus::Challenger)
            | (PromotionStatus::Challenger, PromotionStatus::Rejected)
            | (PromotionStatus::Challenger, PromotionStatus::Canary)
            | (PromotionStatus::Canary, PromotionStatus::Active)
            | (PromotionStatus::Canary, PromotionStatus::RolledBack)
            | (PromotionStatus::Active, PromotionStatus::RolledBack)
            | (PromotionStatus::RolledBack, PromotionStatus::Challenger)
    )
}
