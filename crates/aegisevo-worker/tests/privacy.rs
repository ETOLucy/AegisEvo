use aegisevo_worker::{ModelConfig, sanitize_provider_error};

#[test]
fn debug_output_never_contains_credentials_or_endpoint() {
    let endpoint = "https".to_owned() + "://" + "private.invalid/v1";
    let proxy = "http".to_owned() + "://" + "proxy.invalid:8080";
    let config = ModelConfig::from_values_with_proxy(
        "synthetic-secret",
        "fixture-model",
        Some(endpoint.as_str()),
        Some(proxy.as_str()),
    )
    .expect("fixture config should be valid");

    let rendered = format!("{config:?}");

    assert!(!rendered.contains("synthetic-secret"));
    assert!(!rendered.contains("private.invalid"));
    assert!(!rendered.contains("proxy.invalid"));
    assert!(rendered.contains("fixture-model"));
}

#[test]
fn provider_errors_are_reduced_to_static_categories() {
    let endpoint_error = "request failed for https".to_owned() + "://" + "private.invalid/v1";
    let proxy_error = "proxy http".to_owned() + "://" + "proxy.invalid unavailable";

    assert_eq!(
        sanitize_provider_error(&endpoint_error),
        "provider_transport_error"
    );
    assert_eq!(
        sanitize_provider_error(&proxy_error),
        "provider_transport_error"
    );
    assert_eq!(
        sanitize_provider_error("429 rate limited"),
        "provider_rate_limited"
    );
    assert_eq!(
        sanitize_provider_error("json decode failed"),
        "provider_invalid_response"
    );
}
