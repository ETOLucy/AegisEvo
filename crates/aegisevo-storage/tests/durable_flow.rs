#![cfg(feature = "postgres-integration")]

use std::{collections::BTreeSet, time::Duration};

use aegisevo_control::{
    ClaimJob, CommandContext, CorrelationId, CreateEvaluationJob, CreateExperiment, ExperimentId,
    IdempotencyKey, Principal, PrincipalId, RequestDigest, Role, RouteId, TenantId,
    TokenFingerprint, WorkerId,
};
use aegisevo_storage::PgStore;
use serde_json::json;
use sqlx::PgPool;

fn principal() -> Principal {
    Principal {
        principal_id: PrincipalId::parse("prn_00000000000000000000000000000001").unwrap(),
        tenant_id: TenantId::parse("ten_00000000000000000000000000000001").unwrap(),
        roles: BTreeSet::from([Role::Viewer, Role::Operator, Role::Evaluator]),
        token_fingerprint: TokenFingerprint::parse("a".repeat(64)).unwrap(),
    }
}

fn context(command: &CreateExperiment) -> CommandContext {
    CommandContext {
        principal: principal(),
        route_id: RouteId::parse("experiments.create").unwrap(),
        idempotency_key: IdempotencyKey::parse("create-fixture").unwrap(),
        correlation_id: CorrelationId::parse("cor_00000000000000000000000000000001").unwrap(),
        request_digest: RequestDigest::for_json(command).unwrap(),
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn durable_flow_is_idempotent_fenced_and_restart_safe(pool: PgPool) {
    let store = PgStore::from_pool(pool.clone());
    store
        .bootstrap_tenant(&principal(), "Fixture tenant")
        .await
        .unwrap();

    let command = CreateExperiment {
        name: "durable fixture".into(),
        target_id: "repoaegis-v1".into(),
        target_commit: "10ffe7fe640e798a34b4d94f71063b1ca748f2e7".into(),
    };
    let experiment_id = ExperimentId::parse("exp_00000000000000000000000000000001").unwrap();
    let first = store
        .create_experiment(&context(&command), &experiment_id, &command)
        .await
        .unwrap();
    let replay = store
        .create_experiment(&context(&command), &experiment_id, &command)
        .await
        .unwrap();
    assert_eq!(first, replay);

    let candidate_id = format!("cand_{}", "b".repeat(64));
    store
        .add_candidate(
            &principal().tenant_id,
            &experiment_id,
            &candidate_id,
            json!({"schema_version":"1"}),
        )
        .await
        .unwrap();
    let job = store
        .enqueue_job(
            &principal().tenant_id,
            &experiment_id,
            "job_00000000000000000000000000000001",
            &CreateEvaluationJob {
                candidate_id: candidate_id.clone(),
                max_attempts: 3,
            },
        )
        .await
        .unwrap();

    let first_lease = store
        .claim_job(
            &principal().tenant_id,
            &ClaimJob::new(
                WorkerId::parse("wrk_00000000000000000000000000000001").unwrap(),
                Duration::from_secs(1),
            )
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(first_lease.job_id, job);
    sqlx::query("UPDATE evaluation_jobs SET lease_expires_at=transaction_timestamp()-interval '1 second' WHERE tenant_id=$1 AND job_id=$2")
        .bind(principal().tenant_id.as_str()).bind(job.as_str()).execute(&pool).await.unwrap();
    let second_lease = store
        .claim_job(
            &principal().tenant_id,
            &ClaimJob::new(
                WorkerId::parse("wrk_00000000000000000000000000000002").unwrap(),
                Duration::from_secs(30),
            )
            .unwrap(),
        )
        .await
        .unwrap();
    assert!(second_lease.fencing_token.0 > first_lease.fencing_token.0);
    assert!(
        store
            .complete_job(&first_lease, json!({"task_score": 1.0}))
            .await
            .is_err()
    );
    store
        .complete_job(&second_lease, json!({"task_score": 0.8}))
        .await
        .unwrap();

    let events = store.claim_outbox("tutorial-consumer", 100).await.unwrap();
    assert!(!events.is_empty());
    for event in &events {
        store.ack_outbox("tutorial-consumer", event).await.unwrap();
    }
    assert!(
        store
            .claim_outbox("tutorial-consumer", 100)
            .await
            .unwrap()
            .is_empty()
    );

    drop(store);
    let restarted = PgStore::from_pool(pool);
    assert_eq!(
        restarted
            .get_experiment(&principal().tenant_id, &experiment_id)
            .await
            .unwrap(),
        first
    );
}
