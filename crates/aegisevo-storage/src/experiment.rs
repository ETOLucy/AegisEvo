use aegisevo_control::{
    CandidateView, CommandContext, ControlError, CreateExperiment, ExperimentId, ExperimentStatus,
    ExperimentView, Principal, Role, TenantId,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::{Postgres, Row, Transaction};

use crate::PgStore;

fn derived_id(prefix: &str, seed: &str) -> String {
    let digest = hex::encode(Sha256::digest(seed.as_bytes()));
    format!("{prefix}{}", &digest[..32])
}

fn status_from_db(value: &str) -> Result<ExperimentStatus, ControlError> {
    match value {
        "created" => Ok(ExperimentStatus::Created),
        "running" => Ok(ExperimentStatus::Running),
        "closed" => Ok(ExperimentStatus::Closed),
        _ => Err(ControlError::Internal),
    }
}

async fn insert_event(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: &str,
    event_id: &str,
    topic: &str,
    aggregate_id: &str,
    payload: Value,
) -> Result<(), ControlError> {
    sqlx::query("INSERT INTO outbox_events (tenant_id,event_id,topic,aggregate_id,payload) VALUES ($1,$2,$3,$4,$5)")
        .bind(tenant_id).bind(event_id).bind(topic).bind(aggregate_id).bind(payload)
        .execute(&mut **tx).await.map_err(|_| ControlError::Internal)?;
    Ok(())
}

impl PgStore {
    pub async fn bootstrap_tenant(
        &self,
        principal: &Principal,
        name: &str,
    ) -> Result<(), ControlError> {
        sqlx::query("INSERT INTO tenants (tenant_id,name) VALUES ($1,$2) ON CONFLICT (tenant_id) DO NOTHING")
            .bind(principal.tenant_id.as_str()).bind(name).execute(self.pool()).await.map_err(|_| ControlError::Internal)?;
        let roles = principal
            .roles
            .iter()
            .map(|role| match role {
                Role::Viewer => "viewer",
                Role::Operator => "operator",
                Role::Evaluator => "evaluator",
                Role::Approver => "approver",
                Role::ReleaseManager => "release_manager",
            })
            .collect::<Vec<_>>();
        sqlx::query("INSERT INTO principals (tenant_id,principal_id,token_digest,roles) VALUES ($1,$2,$3,$4) ON CONFLICT (tenant_id,principal_id) DO UPDATE SET roles=EXCLUDED.roles, enabled=TRUE")
            .bind(principal.tenant_id.as_str()).bind(principal.principal_id.as_str())
            .bind(principal.token_fingerprint.as_str()).bind(roles)
            .execute(self.pool()).await.map_err(|_| ControlError::Internal)?;
        Ok(())
    }

    pub async fn create_experiment(
        &self,
        context: &CommandContext,
        experiment_id: &ExperimentId,
        command: &CreateExperiment,
    ) -> Result<ExperimentView, ControlError> {
        context.principal.require(Role::Operator)?;
        command.validate()?;
        let mut tx = self
            .pool()
            .begin()
            .await
            .map_err(|_| ControlError::Internal)?;
        sqlx::query("INSERT INTO command_receipts (tenant_id,route_id,idempotency_key,request_digest) VALUES ($1,$2,$3,$4) ON CONFLICT DO NOTHING")
            .bind(context.principal.tenant_id.as_str()).bind(context.route_id.as_str())
            .bind(context.idempotency_key.as_str()).bind(context.request_digest.as_str())
            .execute(&mut *tx).await.map_err(|_| ControlError::Internal)?;
        let receipt = sqlx::query("SELECT request_digest,response_body,completed FROM command_receipts WHERE tenant_id=$1 AND route_id=$2 AND idempotency_key=$3 FOR UPDATE")
            .bind(context.principal.tenant_id.as_str()).bind(context.route_id.as_str()).bind(context.idempotency_key.as_str())
            .fetch_one(&mut *tx).await.map_err(|_| ControlError::Internal)?;
        if receipt.get::<String, _>("request_digest") != context.request_digest.as_str() {
            return Err(ControlError::IdempotencyConflict);
        }
        if receipt.get::<bool, _>("completed") {
            let body: Value = receipt
                .try_get("response_body")
                .map_err(|_| ControlError::Internal)?;
            let view = serde_json::from_value(body).map_err(|_| ControlError::Internal)?;
            tx.commit().await.map_err(|_| ControlError::Internal)?;
            return Ok(view);
        }
        sqlx::query("INSERT INTO experiments (tenant_id,experiment_id,name,target_id,target_commit,status) VALUES ($1,$2,$3,$4,$5,'created')")
            .bind(context.principal.tenant_id.as_str()).bind(experiment_id.as_str()).bind(&command.name)
            .bind(&command.target_id).bind(&command.target_commit).execute(&mut *tx).await.map_err(|error| {
                if error.as_database_error().is_some_and(|e| e.is_unique_violation()) { ControlError::IdempotencyConflict } else { ControlError::Internal }
            })?;
        let view = ExperimentView {
            tenant_id: context.principal.tenant_id.clone(),
            experiment_id: experiment_id.clone(),
            name: command.name.clone(),
            target_id: command.target_id.clone(),
            target_commit: command.target_commit.clone(),
            status: ExperimentStatus::Created,
            version: 0,
        };
        let response = serde_json::to_value(&view).map_err(|_| ControlError::Internal)?;
        let seed = format!(
            "{}:{}",
            context.correlation_id,
            context.request_digest.as_str()
        );
        sqlx::query("INSERT INTO audit_records (tenant_id,audit_id,principal_id,correlation_id,action,object_id,outcome) VALUES ($1,$2,$3,$4,'experiment.create',$5,'accepted')")
            .bind(context.principal.tenant_id.as_str()).bind(derived_id("aud_", &seed))
            .bind(context.principal.principal_id.as_str()).bind(context.correlation_id.as_str()).bind(experiment_id.as_str())
            .execute(&mut *tx).await.map_err(|_| ControlError::Internal)?;
        insert_event(
            &mut tx,
            context.principal.tenant_id.as_str(),
            &derived_id("evt_", &seed),
            "experiment.created",
            experiment_id.as_str(),
            serde_json::json!({"experiment_id":experiment_id}),
        )
        .await?;
        sqlx::query("UPDATE command_receipts SET response_status=201,response_body=$4,completed=TRUE WHERE tenant_id=$1 AND route_id=$2 AND idempotency_key=$3")
            .bind(context.principal.tenant_id.as_str()).bind(context.route_id.as_str()).bind(context.idempotency_key.as_str()).bind(response)
            .execute(&mut *tx).await.map_err(|_| ControlError::Internal)?;
        tx.commit().await.map_err(|_| ControlError::Internal)?;
        Ok(view)
    }

    pub async fn get_experiment(
        &self,
        tenant_id: &TenantId,
        experiment_id: &ExperimentId,
    ) -> Result<ExperimentView, ControlError> {
        let row = sqlx::query("SELECT name,target_id,target_commit,status,version FROM experiments WHERE tenant_id=$1 AND experiment_id=$2")
            .bind(tenant_id.as_str()).bind(experiment_id.as_str()).fetch_optional(self.pool()).await.map_err(|_| ControlError::Internal)?
            .ok_or(ControlError::NotFound)?;
        Ok(ExperimentView {
            tenant_id: tenant_id.clone(),
            experiment_id: experiment_id.clone(),
            name: row.get("name"),
            target_id: row.get("target_id"),
            target_commit: row.get("target_commit"),
            status: status_from_db(row.get("status"))?,
            version: u64::try_from(row.get::<i64, _>("version"))
                .map_err(|_| ControlError::Internal)?,
        })
    }

    pub async fn add_candidate(
        &self,
        tenant_id: &TenantId,
        experiment_id: &ExperimentId,
        candidate_id: &str,
        genome: Value,
    ) -> Result<(), ControlError> {
        let digest = candidate_id
            .strip_prefix("cand_")
            .filter(|v| v.len() == 64)
            .ok_or(ControlError::InvalidArgument("invalid candidate_id"))?;
        let mut tx = self
            .pool()
            .begin()
            .await
            .map_err(|_| ControlError::Internal)?;
        sqlx::query("INSERT INTO candidates (tenant_id,candidate_id,experiment_id,canonical_genome,genome_digest) VALUES ($1,$2,$3,$4,$5) ON CONFLICT (tenant_id,candidate_id) DO NOTHING")
            .bind(tenant_id.as_str()).bind(candidate_id).bind(experiment_id.as_str()).bind(genome).bind(digest)
            .execute(&mut *tx).await.map_err(|_| ControlError::Internal)?;
        let event_id = derived_id("evt_", candidate_id);
        insert_event(
            &mut tx,
            tenant_id.as_str(),
            &event_id,
            "candidate.added",
            candidate_id,
            serde_json::json!({"candidate_id":candidate_id,"experiment_id":experiment_id}),
        )
        .await?;
        tx.commit().await.map_err(|_| ControlError::Internal)?;
        Ok(())
    }

    pub async fn get_candidate(
        &self,
        tenant_id: &TenantId,
        experiment_id: &ExperimentId,
        candidate_id: &str,
    ) -> Result<CandidateView, ControlError> {
        let row=sqlx::query("SELECT genome_digest FROM candidates WHERE tenant_id=$1 AND experiment_id=$2 AND candidate_id=$3").bind(tenant_id.as_str()).bind(experiment_id.as_str()).bind(candidate_id).fetch_optional(self.pool()).await.map_err(|_|ControlError::Internal)?.ok_or(ControlError::NotFound)?;
        let parents=sqlx::query_scalar::<_,String>("SELECT parent_candidate_id FROM lineage_edges WHERE tenant_id=$1 AND child_candidate_id=$2 ORDER BY parent_candidate_id").bind(tenant_id.as_str()).bind(candidate_id).fetch_all(self.pool()).await.map_err(|_|ControlError::Internal)?;
        Ok(CandidateView {
            tenant_id: tenant_id.clone(),
            experiment_id: experiment_id.clone(),
            candidate_id: candidate_id.to_owned(),
            genome_digest: row.get("genome_digest"),
            parent_candidate_ids: parents,
        })
    }

    pub async fn lineage(
        &self,
        tenant_id: &TenantId,
        candidate_id: &str,
    ) -> Result<Vec<String>, ControlError> {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM candidates WHERE tenant_id=$1 AND candidate_id=$2)",
        )
        .bind(tenant_id.as_str())
        .bind(candidate_id)
        .fetch_one(self.pool())
        .await
        .map_err(|_| ControlError::Internal)?;
        if !exists {
            return Err(ControlError::NotFound);
        }
        sqlx::query_scalar("WITH RECURSIVE ancestors(id) AS (SELECT parent_candidate_id FROM lineage_edges WHERE tenant_id=$1 AND child_candidate_id=$2 UNION SELECT e.parent_candidate_id FROM lineage_edges e JOIN ancestors a ON e.child_candidate_id=a.id WHERE e.tenant_id=$1) SELECT id FROM ancestors ORDER BY id").bind(tenant_id.as_str()).bind(candidate_id).fetch_all(self.pool()).await.map_err(|_|ControlError::Internal)
    }

    pub async fn archive(
        &self,
        tenant_id: &TenantId,
        experiment_id: &ExperimentId,
    ) -> Result<Vec<Value>, ControlError> {
        let rows=sqlx::query("SELECT niche_key,candidate_id,evidence_digest,quality,version FROM archive_entries WHERE tenant_id=$1 AND experiment_id=$2 ORDER BY niche_key").bind(tenant_id.as_str()).bind(experiment_id.as_str()).fetch_all(self.pool()).await.map_err(|_|ControlError::Internal)?;
        Ok(rows.into_iter().map(|row|serde_json::json!({"niche_key":row.get::<String,_>("niche_key"),"candidate_id":row.get::<String,_>("candidate_id"),"evidence_digest":row.get::<String,_>("evidence_digest"),"quality":row.get::<Value,_>("quality"),"version":row.get::<i64,_>("version")})).collect())
    }
}
