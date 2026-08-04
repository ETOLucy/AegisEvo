use std::net::SocketAddr;

use aegisevo_worker::{
    ModelConfig, ModelError, ModelGateway, ModelPricing, ModelRequest, OpenAiModelGateway,
};
use axum::{Json, Router, http::StatusCode, routing::post};
use serde_json::{Value, json};

fn request() -> ModelRequest {
    ModelRequest {
        correlation_id: "correlation-1".to_owned(),
        system_instruction: "repair carefully".to_owned(),
        input: "inspect the repository".to_owned(),
        max_output_tokens: 128,
        remaining_call_budget: 1,
        remaining_token_budget: 512,
    }
}

async fn serve(app: Router) -> SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("loopback listener");
    let address = listener.local_addr().expect("listener address");
    tokio::spawn(async move { axum::serve(listener, app).await.expect("test server") });
    address
}

fn gateway(address: SocketAddr) -> OpenAiModelGateway {
    let endpoint = format!("http://{address}");
    let config = ModelConfig::from_values("synthetic-secret", "fixture-model", Some(&endpoint))
        .expect("valid test config");
    OpenAiModelGateway::new(
        config,
        ModelPricing {
            input_per_million: 1.0,
            cached_input_per_million: 0.5,
            output_per_million: 2.0,
        },
    )
    .expect("gateway")
}

#[tokio::test]
async fn parses_response_text_and_usage() {
    let app = Router::new().route(
        "/responses",
        post(|| async {
            Json(json!({
                "model": "fixture-model",
                "output": [{
                    "type": "message",
                    "content": [{"type": "output_text", "text": "done"}]
                }],
                "usage": {
                    "input_tokens": 120,
                    "input_tokens_details": {"cached_tokens": 40},
                    "output_tokens": 30,
                    "output_tokens_details": {"reasoning_tokens": 8}
                }
            }))
        }),
    );
    let response = gateway(serve(app).await)
        .respond(&request())
        .await
        .expect("gateway response");

    assert_eq!(response.model_name, "fixture-model");
    assert_eq!(response.assistant_text, "done");
    assert_eq!(response.usage.input_tokens, 120);
    assert_eq!(response.usage.output_tokens, 30);
    assert_eq!(response.usage.cached_tokens, 40);
    assert_eq!(response.usage.reasoning_tokens, 8);
    assert_eq!(response.usage.model_call_count, 1);
    assert!(response.estimated_cost > 0.0);
}

#[tokio::test]
async fn maps_rate_limit_and_invalid_json_to_static_errors() {
    let rate_limited = Router::new().route(
        "/responses",
        post(|| async { (StatusCode::TOO_MANY_REQUESTS, "synthetic") }),
    );
    assert_eq!(
        gateway(serve(rate_limited).await)
            .respond(&request())
            .await
            .unwrap_err(),
        ModelError::RateLimited
    );

    let malformed = Router::new().route(
        "/responses",
        post(|| async { Json(Value::String("not-a-response".to_owned())) }),
    );
    assert_eq!(
        gateway(serve(malformed).await)
            .respond(&request())
            .await
            .unwrap_err(),
        ModelError::InvalidResponse
    );
}

#[tokio::test]
async fn rejects_a_response_from_a_different_model() {
    let app = Router::new().route(
        "/responses",
        post(|| async {
            Json(json!({
                "model": "different-model",
                "output": [{
                    "type": "message",
                    "content": [{"type": "output_text", "text": "done"}]
                }],
                "usage": {"input_tokens": 1, "output_tokens": 1}
            }))
        }),
    );

    assert_eq!(
        gateway(serve(app).await)
            .respond(&request())
            .await
            .unwrap_err(),
        ModelError::InvalidResponse
    );
}

#[tokio::test]
async fn transport_and_budget_errors_never_expose_connection_metadata() {
    let endpoint = "http".to_owned() + "://" + "127.0.0.1:1";
    let config = ModelConfig::from_values("synthetic-secret", "fixture-model", Some(&endpoint))
        .expect("valid test config");
    let gateway = OpenAiModelGateway::new(config, ModelPricing::default()).expect("gateway");
    let error = gateway.respond(&request()).await.unwrap_err();
    assert_eq!(error, ModelError::Transport);
    assert!(!error.to_string().contains(&endpoint));

    let mut exhausted = request();
    exhausted.remaining_call_budget = 0;
    assert_eq!(
        gateway.respond(&exhausted).await.unwrap_err(),
        ModelError::BudgetExceeded
    );
}
