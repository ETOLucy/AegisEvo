use aegisevo_control::{
    AddCandidate, ClaimJob, CommandContext, CorrelationId, CreateApproval, CreateEvaluationJob,
    CreateExperiment, CreatePromotion, ExperimentId, IdSource, IdempotencyKey, JobId, LeaseToken,
    LeasedJob, Principal, PromotionId, RandomIdSource, RequestDigest, Role, RouteId,
    TransitionPromotion, WorkerId,
};
use aegisevo_domain::{candidate_id, canonical_json};
use aegisevo_protocol::EvaluationObservationV1;
use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, StatusCode},
    middleware,
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use time::OffsetDateTime;

use crate::{ApiState, Problem, auth::authenticate};

pub fn build_router(state: ApiState) -> Router {
    let protected = Router::new()
        .route("/v1/experiments", post(create_experiment))
        .route("/v1/experiments/{experiment_id}", get(get_experiment))
        .route(
            "/v1/experiments/{experiment_id}/candidates",
            post(create_candidate),
        )
        .route(
            "/v1/experiments/{experiment_id}/candidates/{candidate_id}",
            get(get_candidate),
        )
        .route(
            "/v1/experiments/{experiment_id}/candidates/{candidate_id}/lineage",
            get(get_lineage),
        )
        .route(
            "/v1/experiments/{experiment_id}/evaluation-jobs",
            post(create_job),
        )
        .route("/v1/worker/jobs/claim", post(claim_job))
        .route("/v1/worker/jobs/{job_id}/renew", post(renew_job))
        .route("/v1/worker/jobs/{job_id}/complete", post(complete_job))
        .route("/v1/experiments/{experiment_id}/archive", get(get_archive))
        .route(
            "/v1/experiments/{experiment_id}/promotions",
            post(create_promotion),
        )
        .route(
            "/v1/promotions/{promotion_id}/approvals",
            post(create_approval),
        )
        .route(
            "/v1/promotions/{promotion_id}/transitions",
            post(transition_promotion),
        )
        .route_layer(middleware::from_fn_with_state(state.clone(), authenticate));
    Router::new()
        .route("/health/live", get(live))
        .route("/health/ready", get(ready))
        .merge(protected)
        .layer(DefaultBodyLimit::max(1024 * 1024))
        .with_state(state)
}

async fn live() -> Json<Value> {
    Json(json!({"status":"ok"}))
}

async fn ready(State(state): State<ApiState>) -> Result<Json<Value>, Problem> {
    state
        .store
        .migration_status()
        .await
        .map(|_| Json(json!({"status":"ready"})))
        .map_err(|_| {
            Problem::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "not_ready",
                "Not ready",
                "cor_00000000000000000000000000000000".into(),
            )
        })
}

async fn create_experiment(
    State(state): State<ApiState>,
    Extension(principal): Extension<Principal>,
    Extension(correlation): Extension<CorrelationId>,
    headers: HeaderMap,
    Json(command): Json<CreateExperiment>,
) -> Result<(StatusCode, Json<Value>), Problem> {
    let key = headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| {
            Problem::new(
                StatusCode::BAD_REQUEST,
                "missing_idempotency_key",
                "Idempotency key required",
                correlation.to_string(),
            )
        })?;
    let context = CommandContext {
        principal,
        route_id: RouteId::parse("experiments.create")
            .map_err(|e| Problem::from_control(e, correlation.to_string()))?,
        idempotency_key: IdempotencyKey::parse(key)
            .map_err(|e| Problem::from_control(e, correlation.to_string()))?,
        correlation_id: correlation.clone(),
        request_digest: RequestDigest::for_json(&command)
            .map_err(|e| Problem::from_control(e, correlation.to_string()))?,
    };
    let id = RandomIdSource.experiment_id();
    let view = state
        .store
        .create_experiment(&context, &id, &command)
        .await
        .map_err(|e| Problem::from_control(e, correlation.to_string()))?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(view).map_err(|_| {
            Problem::from_control(
                aegisevo_control::ControlError::Internal,
                correlation.to_string(),
            )
        })?),
    ))
}

async fn get_experiment(
    State(state): State<ApiState>,
    Extension(principal): Extension<Principal>,
    Extension(correlation): Extension<CorrelationId>,
    Path(id): Path<String>,
) -> Result<Json<Value>, Problem> {
    let id =
        ExperimentId::parse(id).map_err(|e| Problem::from_control(e, correlation.to_string()))?;
    let view = state
        .store
        .get_experiment(&principal.tenant_id, &id)
        .await
        .map_err(|e| Problem::from_control(e, correlation.to_string()))?;
    Ok(Json(serde_json::to_value(view).map_err(|_| {
        Problem::from_control(
            aegisevo_control::ControlError::Internal,
            correlation.to_string(),
        )
    })?))
}

fn problem(error: aegisevo_control::ControlError, correlation: &CorrelationId) -> Problem {
    Problem::from_control(error, correlation.to_string())
}
fn require_key(headers: &HeaderMap, correlation: &CorrelationId) -> Result<(), Problem> {
    headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| IdempotencyKey::parse(v).ok())
        .map(|_| ())
        .ok_or_else(|| {
            Problem::new(
                StatusCode::BAD_REQUEST,
                "missing_idempotency_key",
                "Idempotency key required",
                correlation.to_string(),
            )
        })
}

async fn create_candidate(
    State(state): State<ApiState>,
    Extension(principal): Extension<Principal>,
    Extension(correlation): Extension<CorrelationId>,
    Path(experiment): Path<String>,
    headers: HeaderMap,
    Json(command): Json<AddCandidate>,
) -> Result<(StatusCode, Json<Value>), Problem> {
    principal
        .require(Role::Operator)
        .map_err(|e| problem(e, &correlation))?;
    require_key(&headers, &correlation)?;
    let experiment = ExperimentId::parse(experiment).map_err(|e| problem(e, &correlation))?;
    let id = candidate_id(&command.genome).map_err(|_| {
        problem(
            aegisevo_control::ControlError::InvalidArgument("invalid genome"),
            &correlation,
        )
    })?;
    let value: Value = serde_json::from_slice(&canonical_json(&command.genome).map_err(|_| {
        problem(
            aegisevo_control::ControlError::InvalidArgument("invalid genome"),
            &correlation,
        )
    })?)
    .map_err(|_| problem(aegisevo_control::ControlError::Internal, &correlation))?;
    state
        .store
        .add_candidate(&principal.tenant_id, &experiment, &id, value)
        .await
        .map_err(|e| problem(e, &correlation))?;
    Ok((
        StatusCode::CREATED,
        Json(json!({"candidate_id":id,"experiment_id":experiment})),
    ))
}
async fn get_candidate(
    State(state): State<ApiState>,
    Extension(principal): Extension<Principal>,
    Extension(correlation): Extension<CorrelationId>,
    Path((experiment, candidate)): Path<(String, String)>,
) -> Result<Json<Value>, Problem> {
    let experiment = ExperimentId::parse(experiment).map_err(|e| problem(e, &correlation))?;
    let value = state
        .store
        .get_candidate(&principal.tenant_id, &experiment, &candidate)
        .await
        .map_err(|e| problem(e, &correlation))?;
    Ok(Json(serde_json::to_value(value).map_err(|_| {
        problem(aegisevo_control::ControlError::Internal, &correlation)
    })?))
}
async fn get_lineage(
    State(state): State<ApiState>,
    Extension(principal): Extension<Principal>,
    Extension(correlation): Extension<CorrelationId>,
    Path((_experiment, candidate)): Path<(String, String)>,
) -> Result<Json<Value>, Problem> {
    let values = state
        .store
        .lineage(&principal.tenant_id, &candidate)
        .await
        .map_err(|e| problem(e, &correlation))?;
    Ok(Json(json!({"candidate_id":candidate,"ancestors":values})))
}
async fn create_job(
    State(state): State<ApiState>,
    Extension(principal): Extension<Principal>,
    Extension(correlation): Extension<CorrelationId>,
    Path(experiment): Path<String>,
    headers: HeaderMap,
    Json(command): Json<CreateEvaluationJob>,
) -> Result<(StatusCode, Json<Value>), Problem> {
    principal
        .require(Role::Operator)
        .map_err(|e| problem(e, &correlation))?;
    require_key(&headers, &correlation)?;
    let experiment = ExperimentId::parse(experiment).map_err(|e| problem(e, &correlation))?;
    let id = RandomIdSource.job_id();
    state
        .store
        .enqueue_job(&principal.tenant_id, &experiment, id.as_str(), &command)
        .await
        .map_err(|e| problem(e, &correlation))?;
    Ok((StatusCode::CREATED, Json(json!({"job_id":id}))))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClaimRequest {
    worker_id: String,
    lease_seconds: u64,
}
async fn claim_job(
    State(state): State<ApiState>,
    Extension(principal): Extension<Principal>,
    Extension(correlation): Extension<CorrelationId>,
    Json(body): Json<ClaimRequest>,
) -> Result<Json<Value>, Problem> {
    principal
        .require(Role::Evaluator)
        .map_err(|e| problem(e, &correlation))?;
    let command = ClaimJob::new(
        WorkerId::parse(body.worker_id).map_err(|e| problem(e, &correlation))?,
        std::time::Duration::from_secs(body.lease_seconds),
    )
    .map_err(|e| problem(e, &correlation))?;
    let lease = state
        .store
        .claim_job(&principal.tenant_id, &command)
        .await
        .map_err(|e| problem(e, &correlation))?;
    Ok(Json(serde_json::to_value(lease).map_err(|_| {
        problem(aegisevo_control::ControlError::Internal, &correlation)
    })?))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RenewRequest {
    worker_id: String,
    fencing_token: u64,
    expected_version: u64,
    lease_seconds: u64,
}
async fn renew_job(
    State(state): State<ApiState>,
    Extension(principal): Extension<Principal>,
    Extension(correlation): Extension<CorrelationId>,
    Path(job): Path<String>,
    Json(body): Json<RenewRequest>,
) -> Result<Json<Value>, Problem> {
    principal
        .require(Role::Evaluator)
        .map_err(|e| problem(e, &correlation))?;
    let version = state
        .store
        .renew_job(
            &principal.tenant_id,
            &JobId::parse(job).map_err(|e| problem(e, &correlation))?,
            &WorkerId::parse(body.worker_id).map_err(|e| problem(e, &correlation))?,
            LeaseToken(body.fencing_token),
            body.expected_version,
            std::time::Duration::from_secs(body.lease_seconds),
        )
        .await
        .map_err(|e| problem(e, &correlation))?;
    Ok(Json(json!({"version":version})))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CompleteRequest {
    worker_id: String,
    fencing_token: u64,
    expected_version: u64,
    observation: EvaluationObservationV1,
}
async fn complete_job(
    State(state): State<ApiState>,
    Extension(principal): Extension<Principal>,
    Extension(correlation): Extension<CorrelationId>,
    Path(job): Path<String>,
    Json(body): Json<CompleteRequest>,
) -> Result<Json<Value>, Problem> {
    principal
        .require(Role::Evaluator)
        .map_err(|e| problem(e, &correlation))?;
    let lease = LeasedJob {
        tenant_id: principal.tenant_id,
        job_id: JobId::parse(job).map_err(|e| problem(e, &correlation))?,
        experiment_id: ExperimentId::parse(&body.observation.experiment_id)
            .map_err(|e| problem(e, &correlation))?,
        candidate_id: body.observation.candidate_id.clone(),
        worker_id: WorkerId::parse(body.worker_id).map_err(|e| problem(e, &correlation))?,
        fencing_token: LeaseToken(body.fencing_token),
        version: body.expected_version,
        lease_expires_at: OffsetDateTime::UNIX_EPOCH,
    };
    let observation = state
        .store
        .complete_job(&lease, &body.observation)
        .await
        .map_err(|e| problem(e, &correlation))?;
    Ok(Json(json!({"observation_id":observation})))
}
async fn get_archive(
    State(state): State<ApiState>,
    Extension(principal): Extension<Principal>,
    Extension(correlation): Extension<CorrelationId>,
    Path(experiment): Path<String>,
) -> Result<Json<Value>, Problem> {
    let id = ExperimentId::parse(experiment).map_err(|e| problem(e, &correlation))?;
    let entries = state
        .store
        .archive(&principal.tenant_id, &id)
        .await
        .map_err(|e| problem(e, &correlation))?;
    Ok(Json(json!({"entries":entries})))
}
async fn create_promotion(
    State(state): State<ApiState>,
    Extension(principal): Extension<Principal>,
    Extension(correlation): Extension<CorrelationId>,
    Path(_experiment): Path<String>,
    headers: HeaderMap,
    Json(command): Json<CreatePromotion>,
) -> Result<(StatusCode, Json<Value>), Problem> {
    require_key(&headers, &correlation)?;
    let id = RandomIdSource.promotion_id();
    let view = state
        .store
        .create_promotion(&principal, &id, &command)
        .await
        .map_err(|e| problem(e, &correlation))?;
    Ok((
        StatusCode::CREATED,
        Json(
            serde_json::to_value(view)
                .map_err(|_| problem(aegisevo_control::ControlError::Internal, &correlation))?,
        ),
    ))
}
async fn create_approval(
    State(state): State<ApiState>,
    Extension(principal): Extension<Principal>,
    Extension(correlation): Extension<CorrelationId>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(command): Json<CreateApproval>,
) -> Result<(StatusCode, Json<Value>), Problem> {
    require_key(&headers, &correlation)?;
    let approval = state
        .store
        .create_approval(
            &principal,
            &PromotionId::parse(id).map_err(|e| problem(e, &correlation))?,
            &command,
        )
        .await
        .map_err(|e| problem(e, &correlation))?;
    Ok((StatusCode::CREATED, Json(json!({"approval_id":approval}))))
}
async fn transition_promotion(
    State(state): State<ApiState>,
    Extension(principal): Extension<Principal>,
    Extension(correlation): Extension<CorrelationId>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(command): Json<TransitionPromotion>,
) -> Result<Json<Value>, Problem> {
    require_key(&headers, &correlation)?;
    let view = state
        .store
        .transition_promotion(
            &principal,
            &PromotionId::parse(id).map_err(|e| problem(e, &correlation))?,
            &command,
        )
        .await
        .map_err(|e| problem(e, &correlation))?;
    Ok(Json(serde_json::to_value(view).map_err(|_| {
        problem(aegisevo_control::ControlError::Internal, &correlation)
    })?))
}
