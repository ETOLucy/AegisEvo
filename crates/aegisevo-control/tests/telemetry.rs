use aegisevo_control::{TelemetryAttribute, TelemetryError};

#[test]
fn telemetry_is_an_explicit_bounded_allowlist() {
    assert!(TelemetryAttribute::new("tenant_id", "ten_00000000000000000000000000000001").is_ok());
    for name in [
        "bearer_token",
        "prompt",
        "patch",
        "genome",
        "database_url",
        "request_body",
    ] {
        assert_eq!(
            TelemetryAttribute::new(name, "private"),
            Err(TelemetryError::ForbiddenAttribute)
        );
    }
    assert_eq!(
        TelemetryAttribute::new("route_id", "x".repeat(129)),
        Err(TelemetryError::InvalidValue)
    );
}
