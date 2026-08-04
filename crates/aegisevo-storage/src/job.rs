use aegisevo_control::{
    ClaimJob, ControlError, CreateEvaluationJob, ExperimentId, JobId, LeaseToken, LeasedJob,
    ObservationId, TenantId,
};
use aegisevo_protocol::{EvaluationCaseRoleV1, EvaluationObservationV1};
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
        observation: &EvaluationObservationV1,
    ) -> Result<ObservationId, ControlError> {
        let metrics = validated_observation(observation)?;
        let mut tx = self
            .pool()
            .begin()
            .await
            .map_err(|_| ControlError::Internal)?;
        let locked=sqlx::query("SELECT experiment_id,candidate_id FROM evaluation_jobs WHERE tenant_id=$1 AND job_id=$2 AND status='leased' AND worker_id=$3 AND fencing_token=$4 AND version=$5 AND lease_expires_at>transaction_timestamp() FOR UPDATE")
            .bind(lease.tenant_id.as_str()).bind(lease.job_id.as_str()).bind(lease.worker_id.as_str()).bind(i64::try_from(lease.fencing_token.0).map_err(|_|ControlError::LeaseLost)?).bind(i64::try_from(lease.version).map_err(|_|ControlError::LeaseLost)?)
            .fetch_optional(&mut *tx).await.map_err(|_|ControlError::Internal)?.ok_or(ControlError::LeaseLost)?;
        let locked_experiment = locked.get::<String, _>("experiment_id");
        let locked_candidate = locked.get::<String, _>("candidate_id");
        if observation.experiment_id != locked_experiment
            || observation.candidate_id != locked_candidate
        {
            return Err(ControlError::InvalidArgument(
                "observation identity does not match job",
            ));
        }
        let suffix = lease
            .job_id
            .as_str()
            .strip_prefix("job_")
            .ok_or(ControlError::Internal)?;
        let observation_id = ObservationId::parse(format!("obs_{suffix}"))?;
        let role = match observation.role {
            EvaluationCaseRoleV1::Development => "development",
            EvaluationCaseRoleV1::HiddenValidation => "hidden_validation",
            EvaluationCaseRoleV1::SealedFinal => "sealed_final",
        };
        sqlx::query("INSERT INTO evaluation_observations (tenant_id,observation_id,experiment_id,candidate_id,target_digest,evaluator_digest,case_id,role,metrics,safety_findings) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)")
            .bind(lease.tenant_id.as_str()).bind(observation_id.as_str()).bind(locked_experiment).bind(locked_candidate).bind(&observation.target_digest).bind(&observation.evaluator_digest).bind(&observation.case_id).bind(role).bind(metrics).bind(i32::try_from(observation.safety_violation_count).map_err(|_| ControlError::InvalidArgument("invalid safety count"))?)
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

fn validated_observation(observation: &EvaluationObservationV1) -> Result<Value, ControlError> {
    let usage = &observation.usage;
    let finite_unit = |value: f64| value.is_finite() && (0.0..=1.0).contains(&value);
    let calls_are_consistent = if usage.model_call_count == 0 {
        usage.input_tokens == 0
            && usage.output_tokens == 0
            && usage.cached_tokens == 0
            && usage.reasoning_tokens == 0
            && observation.estimated_cost == 0.0
    } else {
        observation.model_name != "unavailable"
    };
    if observation.schema_version != "evaluation-observation/v1"
        || !is_hex64(&observation.target_digest)
        || !is_hex64(&observation.evaluator_digest)
        || !is_hex64(&observation.normalized_trajectory_digest)
        || !safe_text(&observation.target_pack_id)
        || !safe_text(&observation.evaluator_id)
        || !safe_text(&observation.case_id)
        || !safe_text(&observation.worker_version)
        || !safe_model_name(&observation.model_name)
        || observation
            .failure
            .as_ref()
            .is_some_and(|failure| !safe_model_name(&failure.class))
        || observation
            .verifier_results
            .keys()
            .any(|key| !safe_model_name(key))
        || observation.pathologies.iter().any(|pathology| {
            pathology
                .evidence_references
                .iter()
                .any(|evidence| !is_hex64(evidence))
        })
        || observation
            .environment_fingerprint
            .iter()
            .any(|(key, value)| !safe_model_name(key) || !safe_model_name(value))
        || !finite_unit(observation.task_score)
        || !finite_unit(observation.capability_coverage)
        || !observation.normalized_cost.is_finite()
        || observation.normalized_cost < 0.0
        || !observation.estimated_cost.is_finite()
        || observation.estimated_cost < 0.0
        || observation.completed_at_workflow_ms < observation.started_at_workflow_ms
        || usage.cached_tokens > usage.input_tokens
        || usage.reasoning_tokens > usage.output_tokens
        || !calls_are_consistent
    {
        return Err(ControlError::InvalidArgument(
            "invalid evaluation observation",
        ));
    }
    let value = serde_json::to_value(observation)
        .map_err(|_| ControlError::InvalidArgument("invalid evaluation observation"))?;
    if contains_forbidden_key(&value)
        || contains_sensitive_value(&value)
        || serde_json::to_vec(&value)
            .map_err(|_| ControlError::InvalidArgument("invalid evaluation observation"))?
            .len()
            > 65_536
    {
        return Err(ControlError::InvalidArgument("forbidden observation field"));
    }
    Ok(value)
}

fn is_hex64(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn safe_text(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 256
        && !value.contains("://")
        && !value.chars().any(char::is_control)
        && !credential_shaped(value)
}

fn safe_model_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b':'))
}

fn credential_shaped(value: &str) -> bool {
    (value.starts_with("sk-") && value.len() >= 20)
        || ["github_pat_", "ghp_", "gho_", "ghu_", "ghs_", "ghr_"]
            .iter()
            .any(|prefix| value.starts_with(prefix) && value.len() >= 20)
}

fn contains_sensitive_value(value: &Value) -> bool {
    match value {
        Value::String(value) => value.contains("://") || credential_shaped(value),
        Value::Array(values) => values.iter().any(contains_sensitive_value),
        Value::Object(object) => object.values().any(contains_sensitive_value),
        _ => false,
    }
}

fn contains_forbidden_key(value: &Value) -> bool {
    match value {
        Value::Object(object) => object.iter().any(|(key, value)| {
            let key = key.to_ascii_lowercase();
            [
                "endpoint",
                "base_url",
                "request_url",
                "proxy",
                "authorization",
                "credential",
            ]
            .iter()
            .any(|marker| key.contains(marker))
                || contains_forbidden_key(value)
        }),
        Value::Array(values) => values.iter().any(contains_forbidden_key),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use aegisevo_control::{ExperimentId, JobId, LeaseToken, LeasedJob, TenantId, WorkerId};
    use aegisevo_protocol::{EvaluationCaseRoleV1, EvaluationObservationV1, ModelUsageV1};
    use time::OffsetDateTime;

    use super::validated_observation;

    fn lease() -> LeasedJob {
        LeasedJob {
            tenant_id: TenantId::parse("ten_00000000000000000000000000000001").unwrap(),
            job_id: JobId::parse("job_00000000000000000000000000000001").unwrap(),
            experiment_id: ExperimentId::parse("exp_00000000000000000000000000000001").unwrap(),
            candidate_id: format!("cand_{}", "a".repeat(64)),
            worker_id: WorkerId::parse("wrk_00000000000000000000000000000001").unwrap(),
            fencing_token: LeaseToken(1),
            version: 1,
            lease_expires_at: OffsetDateTime::UNIX_EPOCH,
        }
    }

    fn observation() -> EvaluationObservationV1 {
        let lease = lease();
        EvaluationObservationV1 {
            schema_version: "evaluation-observation/v1".to_owned(),
            experiment_id: lease.experiment_id.to_string(),
            target_pack_id: "fixture".to_owned(),
            target_digest: "0".repeat(64),
            candidate_id: lease.candidate_id,
            evaluator_id: "fixture".to_owned(),
            evaluator_digest: "1".repeat(64),
            case_id: "case-1".to_owned(),
            role: EvaluationCaseRoleV1::Development,
            deterministic_seed: 1,
            normalized_trajectory_digest: "2".repeat(64),
            verifier_results: BTreeMap::new(),
            pathologies: Vec::new(),
            task_score: 1.0,
            safety_violation_count: 0,
            capability_coverage: 1.0,
            normalized_cost: 0.5,
            latency_ms: 10,
            model_name: "fixture-model".to_owned(),
            usage: ModelUsageV1 {
                input_tokens: 10,
                output_tokens: 2,
                cached_tokens: 1,
                reasoning_tokens: 1,
                model_call_count: 1,
            },
            estimated_cost: 0.01,
            failure: None,
            environment_fingerprint: BTreeMap::new(),
            started_at_workflow_ms: 100,
            completed_at_workflow_ms: 110,
            worker_version: "fixture".to_owned(),
        }
    }

    #[test]
    fn validates_observation_before_database_access() {
        assert!(validated_observation(&observation()).is_ok());

        let mut invalid_score = observation();
        invalid_score.task_score = f64::NAN;
        assert!(validated_observation(&invalid_score).is_err());

        let mut invalid_timing = observation();
        invalid_timing.completed_at_workflow_ms = 99;
        assert!(validated_observation(&invalid_timing).is_err());

        let mut invalid_calls = observation();
        invalid_calls.usage.model_call_count = 0;
        assert!(validated_observation(&invalid_calls).is_err());

        let mut forbidden = observation();
        forbidden
            .environment_fingerprint
            .insert("proxy_url".to_owned(), "redacted".to_owned());
        assert!(validated_observation(&forbidden).is_err());

        let mut invalid_digest = observation();
        invalid_digest.target_digest = "HEAD".to_owned();
        assert!(validated_observation(&invalid_digest).is_err());

        let mut unsafe_model = observation();
        unsafe_model.model_name = ["https", "://", "private.invalid"].concat();
        assert!(validated_observation(&unsafe_model).is_err());
    }
}
