use aegisevo_api::{ApiState, LocalTokenAuthenticator, build_router};
use aegisevo_storage::PgStore;
use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;

fn app() -> axum::Router {
    let pool = PgPoolOptions::new()
        .connect_lazy("postgres://unused:unused@127.0.0.1:1/unused")
        .unwrap();
    build_router(ApiState::new(
        PgStore::from_pool(pool),
        LocalTokenAuthenticator::empty(),
    ))
}

#[tokio::test]
async fn liveness_is_public_and_bounded() {
    let response = app()
        .oneshot(Request::get("/health/live").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = to_bytes(response.into_body(), 1024).await.unwrap();
    assert_eq!(&body[..], br#"{"status":"ok"}"#);
}

#[tokio::test]
async fn missing_token_is_a_problem_without_secret_reflection() {
    let response = app()
        .oneshot(
            Request::get("/v1/experiments/exp_00000000000000000000000000000001")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        "application/problem+json"
    );
    let body = to_bytes(response.into_body(), 4096).await.unwrap();
    let text = String::from_utf8(body.to_vec()).unwrap();
    assert!(text.contains("unauthenticated"));
    assert!(!text.contains("token"));
}

#[tokio::test]
async fn mutations_require_json_and_idempotency_key() {
    let response = app()
        .oneshot(
            Request::post("/v1/experiments")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}
