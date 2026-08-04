#![cfg(feature = "postgres-integration")]

use std::collections::BTreeSet;

use aegisevo_api::{ApiState, LocalTokenAuthenticator, build_router};
use aegisevo_control::{Principal, PrincipalId, Role, TenantId, TokenFingerprint};
use aegisevo_storage::PgStore;
use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use tower::ServiceExt;

#[sqlx::test(migrations = "../aegisevo-storage/migrations")]
async fn authenticated_experiment_creation_is_idempotent_and_durable(pool: PgPool) {
    let token = "local-fixture-token";
    let digest = hex::encode(Sha256::digest(token.as_bytes()));
    let principal = Principal {
        principal_id: PrincipalId::parse("prn_00000000000000000000000000000001").unwrap(),
        tenant_id: TenantId::parse("ten_00000000000000000000000000000001").unwrap(),
        roles: BTreeSet::from([Role::Viewer, Role::Operator]),
        token_fingerprint: TokenFingerprint::parse(&digest).unwrap(),
    };
    let store = PgStore::from_pool(pool);
    store.bootstrap_tenant(&principal, "fixture").await.unwrap();
    let auth = LocalTokenAuthenticator::from_digest_hex(vec![(digest, principal)]).unwrap();
    let app = build_router(ApiState::new(store, auth));
    let body = r#"{"name":"tutorial","target_id":"repoaegis-v1","target_commit":"10ffe7fe640e798a34b4d94f71063b1ca748f2e7"}"#;
    let request = || {
        Request::post("/v1/experiments")
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .header(header::CONTENT_TYPE, "application/json")
            .header("idempotency-key", "same-command")
            .body(Body::from(body))
            .unwrap()
    };
    let first = app.clone().oneshot(request()).await.unwrap();
    assert_eq!(first.status(), StatusCode::CREATED);
    let first_body = to_bytes(first.into_body(), 65536).await.unwrap();
    let replay = app.clone().oneshot(request()).await.unwrap();
    assert_eq!(replay.status(), StatusCode::CREATED);
    let replay_body = to_bytes(replay.into_body(), 65536).await.unwrap();
    assert_eq!(first_body, replay_body);
    let value: serde_json::Value = serde_json::from_slice(&first_body).unwrap();
    let id = value["experiment_id"].as_str().unwrap();
    let get = Request::get(format!("/v1/experiments/{id}"))
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    assert_eq!(app.oneshot(get).await.unwrap().status(), StatusCode::OK);
}
