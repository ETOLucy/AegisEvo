#![cfg(feature = "postgres-integration")]

use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

use aegisevo_control::{
    ClaimJob, CommandContext, CorrelationId, CreateEvaluationJob, CreateExperiment, ExperimentId,
    IdempotencyKey, Principal, PrincipalId, RequestDigest, Role, RouteId, TenantId,
    TokenFingerprint, WorkerId,
};
use aegisevo_protocol::{
    EvaluationCaseRoleV1, EvaluationFailureV1, EvaluationObservationV1, ModelUsageV1,
};
use aegisevo_storage::PgStore;
use serde_json::{Value, json};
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

fn observation(experiment_id: &ExperimentId, candidate_id: &str) -> EvaluationObservationV1 {
    EvaluationObservationV1 {
        schema_version: "evaluation-observation/v1".to_owned(),
        experiment_id: experiment_id.to_string(),
        target_pack_id: "repoaegis-v1".to_owned(),
        target_digest: "0".repeat(64),
        candidate_id: candidate_id.to_owned(),
        evaluator_id: "fixture-evaluator".to_owned(),
        evaluator_digest: "1".repeat(64),
        case_id: "durable-fixture".to_owned(),
        role: EvaluationCaseRoleV1::Development,
        deterministic_seed: 17,
        normalized_trajectory_digest: "2".repeat(64),
        verifier_results: BTreeMap::from([("official".to_owned(), true)]),
        pathologies: Vec::new(),
        task_score: 0.8,
        safety_violation_count: 0,
        capability_coverage: 1.0,
        normalized_cost: 0.25,
        latency_ms: 12,
        model_name: "fixture-model".to_owned(),
        usage: ModelUsageV1 {
            input_tokens: 100,
            output_tokens: 20,
            cached_tokens: 10,
            reasoning_tokens: 5,
            model_call_count: 1,
        },
        estimated_cost: 0.01,
        failure: Some(EvaluationFailureV1 {
            class: "fixture_failure".to_owned(),
            retryable: false,
        }),
        environment_fingerprint: BTreeMap::new(),
        started_at_workflow_ms: 100,
        completed_at_workflow_ms: 112,
        worker_version: "fixture-worker".to_owned(),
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
    let typed_observation = observation(&experiment_id, &candidate_id);
    assert!(
        store
            .complete_job(&first_lease, &typed_observation)
            .await
            .is_err()
    );
    store
        .complete_job(&second_lease, &typed_observation)
        .await
        .unwrap();

    let stored: Value = sqlx::query_scalar(
        "SELECT metrics FROM evaluation_observations WHERE tenant_id=$1 AND candidate_id=$2",
    )
    .bind(principal().tenant_id.as_str())
    .bind(&candidate_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(stored["model_name"], "fixture-model");
    assert_eq!(stored["usage"]["input_tokens"], 100);
    assert_eq!(stored["failure"]["class"], "fixture_failure");

    let mut replacement = typed_observation.clone();
    replacement.task_score = 0.1;
    assert!(
        store
            .complete_job(&second_lease, &replacement)
            .await
            .is_err()
    );
    let unchanged: Value = sqlx::query_scalar(
        "SELECT metrics FROM evaluation_observations WHERE tenant_id=$1 AND candidate_id=$2",
    )
    .bind(principal().tenant_id.as_str())
    .bind(&candidate_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(unchanged["task_score"], 0.8);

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
