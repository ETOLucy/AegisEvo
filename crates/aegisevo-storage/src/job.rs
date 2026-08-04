use aegisevo_control::{
    ClaimJob, ControlError, CreateEvaluationJob, ExperimentId, JobId, LeaseToken, LeasedJob,
    ObservationId, TenantId,
};
use serde_json::Value;
use sqlx::Row;

use crate::PgStore;

impl PgStore {
    pub async fn enqueue_job(
        &self,
        tenant_id: &TenantId,
        experiment_id: &ExperimentId,
        job_id: &str,
        command: &CreateEvaluationJob,
    ) -> Result<JobId, ControlError> {
        command.validate()?;
        let job_id = JobId::parse(job_id)?;
        sqlx::query("INSERT INTO evaluation_jobs (tenant_id,job_id,experiment_id,candidate_id,max_attempts) VALUES ($1,$2,$3,$4,$5)")
            .bind(tenant_id.as_str()).bind(job_id.as_str()).bind(experiment_id.as_str()).bind(&command.candidate_id).bind(i32::from(command.max_attempts))
            .execute(self.pool()).await.map_err(|_| ControlError::Internal)?;
        Ok(job_id)
    }

    pub async fn claim_job(
        &self,
        tenant_id: &TenantId,
        command: &ClaimJob,
    ) -> Result<LeasedJob, ControlError> {
        let seconds = i64::try_from(command.lease_duration.as_secs())
            .map_err(|_| ControlError::InvalidArgument("invalid lease duration"))?;
        let row=sqlx::query("WITH eligible AS (SELECT tenant_id,job_id FROM evaluation_jobs WHERE tenant_id=$1 AND attempts<max_attempts AND (status='queued' OR (status='leased' AND lease_expires_at<=transaction_timestamp())) ORDER BY created_at,job_id FOR UPDATE SKIP LOCKED LIMIT 1) UPDATE evaluation_jobs j SET status='leased',worker_id=$2,fencing_token=fencing_token+1,attempts=attempts+1,version=version+1,lease_expires_at=transaction_timestamp()+($3 * interval '1 second'),updated_at=transaction_timestamp() FROM eligible e WHERE j.tenant_id=e.tenant_id AND j.job_id=e.job_id RETURNING j.job_id,j.experiment_id,j.candidate_id,j.fencing_token,j.version,j.lease_expires_at")
            .bind(tenant_id.as_str()).bind(command.worker_id.as_str()).bind(seconds).fetch_optional(self.pool()).await.map_err(|_| ControlError::Internal)?.ok_or(ControlError::NotFound)?;
        Ok(LeasedJob {
            tenant_id: tenant_id.clone(),
            job_id: JobId::parse(row.get::<String, _>("job_id"))?,
            experiment_id: ExperimentId::parse(row.get::<String, _>("experiment_id"))?,
            candidate_id: row.get("candidate_id"),
            worker_id: command.worker_id.clone(),
            fencing_token: LeaseToken(
                u64::try_from(row.get::<i64, _>("fencing_token"))
                    .map_err(|_| ControlError::Internal)?,
            ),
            version: u64::try_from(row.get::<i64, _>("version"))
                .map_err(|_| ControlError::Internal)?,
            lease_expires_at: row.get("lease_expires_at"),
        })
    }

    pub async fn complete_job(
        &self,
        lease: &LeasedJob,
        metrics: Value,
    ) -> Result<ObservationId, ControlError> {
        let mut tx = self
            .pool()
            .begin()
            .await
            .map_err(|_| ControlError::Internal)?;
        let locked=sqlx::query("SELECT experiment_id,candidate_id FROM evaluation_jobs WHERE tenant_id=$1 AND job_id=$2 AND status='leased' AND worker_id=$3 AND fencing_token=$4 AND version=$5 AND lease_expires_at>transaction_timestamp() FOR UPDATE")
            .bind(lease.tenant_id.as_str()).bind(lease.job_id.as_str()).bind(lease.worker_id.as_str()).bind(i64::try_from(lease.fencing_token.0).map_err(|_|ControlError::LeaseLost)?).bind(i64::try_from(lease.version).map_err(|_|ControlError::LeaseLost)?)
            .fetch_optional(&mut *tx).await.map_err(|_|ControlError::Internal)?.ok_or(ControlError::LeaseLost)?;
        let suffix = lease
            .job_id
            .as_str()
            .strip_prefix("job_")
            .ok_or(ControlError::Internal)?;
        let observation_id = ObservationId::parse(format!("obs_{suffix}"))?;
        sqlx::query("INSERT INTO evaluation_observations (tenant_id,observation_id,experiment_id,candidate_id,target_digest,evaluator_digest,case_id,role,metrics,safety_findings) VALUES ($1,$2,$3,$4,$5,$6,'durable-fixture','development',$7,0)")
            .bind(lease.tenant_id.as_str()).bind(observation_id.as_str()).bind(locked.get::<String,_>("experiment_id")).bind(locked.get::<String,_>("candidate_id")).bind("0".repeat(64)).bind("1".repeat(64)).bind(metrics)
            .execute(&mut *tx).await.map_err(|_|ControlError::Internal)?;
        sqlx::query("UPDATE evaluation_jobs SET status='completed',result_observation_id=$6,version=version+1,lease_expires_at=NULL,updated_at=transaction_timestamp() WHERE tenant_id=$1 AND job_id=$2 AND worker_id=$3 AND fencing_token=$4 AND version=$5")
            .bind(lease.tenant_id.as_str()).bind(lease.job_id.as_str()).bind(lease.worker_id.as_str()).bind(i64::try_from(lease.fencing_token.0).map_err(|_|ControlError::LeaseLost)?).bind(i64::try_from(lease.version).map_err(|_|ControlError::LeaseLost)?).bind(observation_id.as_str())
            .execute(&mut *tx).await.map_err(|_|ControlError::Internal)?;
        tx.commit().await.map_err(|_| ControlError::Internal)?;
        Ok(observation_id)
    }

    pub async fn renew_job(
        &self,
        tenant_id: &TenantId,
        job_id: &JobId,
        worker_id: &aegisevo_control::WorkerId,
        token: LeaseToken,
        expected_version: u64,
        duration: std::time::Duration,
    ) -> Result<u64, ControlError> {
        if !(1..=3600).contains(&duration.as_secs()) {
            return Err(ControlError::InvalidArgument("invalid lease duration"));
        }
        let result=sqlx::query("UPDATE evaluation_jobs SET lease_expires_at=transaction_timestamp()+($6 * interval '1 second'),version=version+1,updated_at=transaction_timestamp() WHERE tenant_id=$1 AND job_id=$2 AND status='leased' AND worker_id=$3 AND fencing_token=$4 AND version=$5 AND lease_expires_at>transaction_timestamp() RETURNING version")
            .bind(tenant_id.as_str()).bind(job_id.as_str()).bind(worker_id.as_str()).bind(i64::try_from(token.0).map_err(|_|ControlError::LeaseLost)?).bind(i64::try_from(expected_version).map_err(|_|ControlError::LeaseLost)?).bind(i64::try_from(duration.as_secs()).map_err(|_|ControlError::InvalidArgument("invalid lease duration"))?).fetch_optional(self.pool()).await.map_err(|_|ControlError::Internal)?.ok_or(ControlError::LeaseLost)?;
        u64::try_from(result.get::<i64, _>("version")).map_err(|_| ControlError::Internal)
    }
}
