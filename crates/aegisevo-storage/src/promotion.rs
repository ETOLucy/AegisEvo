use aegisevo_control::{
    ApprovalId, ControlError, CreateApproval, CreatePromotion, Principal, PromotionId,
    PromotionStatus, PromotionView, Role, TenantId, TransitionPromotion,
};
use sha2::{Digest, Sha256};
use sqlx::Row;

use crate::PgStore;

fn status(value: &str) -> Result<PromotionStatus, ControlError> {
    match value {
        "evaluated" => Ok(PromotionStatus::Evaluated),
        "challenger" => Ok(PromotionStatus::Challenger),
        "rejected" => Ok(PromotionStatus::Rejected),
        "canary" => Ok(PromotionStatus::Canary),
        "active" => Ok(PromotionStatus::Active),
        "rolled_back" => Ok(PromotionStatus::RolledBack),
        _ => Err(ControlError::Internal),
    }
}
fn text(value: PromotionStatus) -> &'static str {
    match value {
        PromotionStatus::Evaluated => "evaluated",
        PromotionStatus::Challenger => "challenger",
        PromotionStatus::Rejected => "rejected",
        PromotionStatus::Canary => "canary",
        PromotionStatus::Active => "active",
        PromotionStatus::RolledBack => "rolled_back",
    }
}
fn legal(from: PromotionStatus, to: PromotionStatus) -> bool {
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
fn approval_id(seed: &str) -> ApprovalId {
    let value = hex::encode(Sha256::digest(seed.as_bytes()));
    ApprovalId::parse(format!("apr_{}", &value[..32])).expect("digest is valid")
}

impl PgStore {
    #[cfg(feature = "postgres-integration")]
    pub async fn insert_promotion_fixture(&self, tenant: &TenantId) -> Result<(), ControlError> {
        sqlx::query("INSERT INTO experiments(tenant_id,experiment_id,name,target_id,target_commit,status) VALUES($1,'exp_00000000000000000000000000000001','fixture','repoaegis-v1','10ffe7fe640e798a34b4d94f71063b1ca748f2e7','created')").bind(tenant.as_str()).execute(self.pool()).await.map_err(|_|ControlError::Internal)?;
        let candidate = format!("cand_{}", "b".repeat(64));
        sqlx::query("INSERT INTO candidates(tenant_id,candidate_id,experiment_id,canonical_genome,genome_digest) VALUES($1,$2,'exp_00000000000000000000000000000001','{}'::jsonb,$3)").bind(tenant.as_str()).bind(&candidate).bind("b".repeat(64)).execute(self.pool()).await.map_err(|_|ControlError::Internal)?;
        sqlx::query("INSERT INTO gate_decisions(tenant_id,gate_decision_id,experiment_id,candidate_id,target_digest,evaluator_digest,decision,passed) VALUES($1,$2,'exp_00000000000000000000000000000001',$3,$4,$5,'{}'::jsonb,TRUE)").bind(tenant.as_str()).bind(format!("gate_{}","c".repeat(64))).bind(candidate).bind("0".repeat(64)).bind("1".repeat(64)).execute(self.pool()).await.map_err(|_|ControlError::Internal)?;
        Ok(())
    }

    pub async fn create_promotion(
        &self,
        principal: &Principal,
        id: &PromotionId,
        command: &CreatePromotion,
    ) -> Result<PromotionView, ControlError> {
        principal.require(Role::ReleaseManager)?;
        let passed:bool=sqlx::query_scalar("SELECT passed FROM gate_decisions WHERE tenant_id=$1 AND gate_decision_id=$2 AND candidate_id=$3 AND target_digest=$4 AND evaluator_digest=$5")
            .bind(principal.tenant_id.as_str()).bind(&command.gate_decision_id).bind(&command.candidate_id).bind(&command.target_digest).bind(&command.evaluator_digest).fetch_optional(self.pool()).await.map_err(|_|ControlError::Internal)?.ok_or(ControlError::NotFound)?;
        if !passed {
            return Err(ControlError::PermissionDenied);
        }
        sqlx::query("INSERT INTO promotion_heads(tenant_id,promotion_id,candidate_id,target_digest,evaluator_digest,channel,status) VALUES($1,$2,$3,$4,$5,$6,'evaluated')")
            .bind(principal.tenant_id.as_str()).bind(id.as_str()).bind(&command.candidate_id).bind(&command.target_digest).bind(&command.evaluator_digest).bind(&command.channel).execute(self.pool()).await.map_err(|_|ControlError::Internal)?;
        Ok(PromotionView {
            promotion_id: id.clone(),
            candidate_id: command.candidate_id.clone(),
            status: PromotionStatus::Evaluated,
            version: 0,
        })
    }

    pub async fn create_approval(
        &self,
        principal: &Principal,
        promotion_id: &PromotionId,
        command: &CreateApproval,
    ) -> Result<ApprovalId, ControlError> {
        principal.require(Role::Approver)?;
        if command.reason.trim().is_empty() || command.reason.len() > 2000 {
            return Err(ControlError::InvalidArgument("invalid approval reason"));
        }
        let gate:String=sqlx::query_scalar("SELECT g.gate_decision_id FROM promotion_heads p JOIN gate_decisions g ON g.tenant_id=p.tenant_id AND g.candidate_id=p.candidate_id AND g.target_digest=p.target_digest AND g.evaluator_digest=p.evaluator_digest WHERE p.tenant_id=$1 AND p.promotion_id=$2 AND g.passed=TRUE ORDER BY g.created_at LIMIT 1")
            .bind(principal.tenant_id.as_str()).bind(promotion_id.as_str()).fetch_optional(self.pool()).await.map_err(|_|ControlError::Internal)?.ok_or(ControlError::NotFound)?;
        let id = approval_id(&format!("{}:{}", promotion_id, principal.principal_id));
        sqlx::query("INSERT INTO approval_records(tenant_id,approval_id,promotion_id,principal_id,gate_decision_id,reason) VALUES($1,$2,$3,$4,$5,$6)")
            .bind(principal.tenant_id.as_str()).bind(id.as_str()).bind(promotion_id.as_str()).bind(principal.principal_id.as_str()).bind(gate).bind(&command.reason).execute(self.pool()).await.map_err(|_|ControlError::Internal)?;
        Ok(id)
    }

    pub async fn transition_promotion(
        &self,
        principal: &Principal,
        id: &PromotionId,
        command: &TransitionPromotion,
    ) -> Result<PromotionView, ControlError> {
        principal.require(Role::ReleaseManager)?;
        let mut tx = self
            .pool()
            .begin()
            .await
            .map_err(|_| ControlError::Internal)?;
        let row=sqlx::query("SELECT candidate_id,status,version FROM promotion_heads WHERE tenant_id=$1 AND promotion_id=$2 FOR UPDATE")
            .bind(principal.tenant_id.as_str()).bind(id.as_str()).fetch_optional(&mut *tx).await.map_err(|_|ControlError::Internal)?.ok_or(ControlError::NotFound)?;
        let current = status(row.get("status"))?;
        let version =
            u64::try_from(row.get::<i64, _>("version")).map_err(|_| ControlError::Internal)?;
        if version != command.expected_version {
            return Err(ControlError::VersionConflict);
        }
        if !legal(current, command.next) {
            return Err(ControlError::InvalidArgument(
                "illegal promotion transition",
            ));
        }
        let gate:String=sqlx::query_scalar("SELECT g.gate_decision_id FROM gate_decisions g JOIN promotion_heads p ON p.tenant_id=g.tenant_id AND p.candidate_id=g.candidate_id AND p.target_digest=g.target_digest AND p.evaluator_digest=g.evaluator_digest WHERE p.tenant_id=$1 AND p.promotion_id=$2 AND g.passed=TRUE ORDER BY g.created_at LIMIT 1")
            .bind(principal.tenant_id.as_str()).bind(id.as_str()).fetch_one(&mut *tx).await.map_err(|_|ControlError::NotFound)?;
        if command.next == PromotionStatus::Canary {
            let approval = command
                .approval_id
                .as_ref()
                .ok_or(ControlError::PermissionDenied)?;
            let valid:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM approval_records WHERE tenant_id=$1 AND promotion_id=$2 AND approval_id=$3)").bind(principal.tenant_id.as_str()).bind(id.as_str()).bind(approval.as_str()).fetch_one(&mut *tx).await.map_err(|_|ControlError::Internal)?;
            if !valid {
                return Err(ControlError::PermissionDenied);
            }
        }
        let next_version = version
            .checked_add(1)
            .ok_or(ControlError::VersionConflict)?;
        let result=sqlx::query("UPDATE promotion_heads SET status=$4,version=version+1,updated_at=transaction_timestamp() WHERE tenant_id=$1 AND promotion_id=$2 AND version=$3")
            .bind(principal.tenant_id.as_str()).bind(id.as_str()).bind(i64::try_from(version).map_err(|_|ControlError::VersionConflict)?).bind(text(command.next)).execute(&mut *tx).await.map_err(|_|ControlError::Internal)?;
        if result.rows_affected() != 1 {
            return Err(ControlError::VersionConflict);
        }
        sqlx::query("INSERT INTO promotion_transitions(tenant_id,promotion_id,version,previous_status,next_status,gate_decision_id,approval_id,actor_id,reason) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9)")
            .bind(principal.tenant_id.as_str()).bind(id.as_str()).bind(i64::try_from(next_version).map_err(|_|ControlError::Internal)?).bind(text(current)).bind(text(command.next)).bind(gate).bind(command.approval_id.as_ref().map(ApprovalId::as_str)).bind(principal.principal_id.as_str()).bind(format!("transition to {}",text(command.next))).execute(&mut *tx).await.map_err(|_|ControlError::Internal)?;
        tx.commit().await.map_err(|_| ControlError::Internal)?;
        Ok(PromotionView {
            promotion_id: id.clone(),
            candidate_id: row.get("candidate_id"),
            status: command.next,
            version: next_version,
        })
    }

    pub async fn promotion_history(
        &self,
        tenant: &TenantId,
        id: &PromotionId,
    ) -> Result<Vec<PromotionStatus>, ControlError> {
        let rows=sqlx::query_scalar::<_,String>("SELECT next_status FROM promotion_transitions WHERE tenant_id=$1 AND promotion_id=$2 ORDER BY version").bind(tenant.as_str()).bind(id.as_str()).fetch_all(self.pool()).await.map_err(|_|ControlError::Internal)?;
        rows.iter().map(|value| status(value)).collect()
    }
}
