use aegisevo_control::{ControlError, IdempotencyKey, RequestDigest, StoredCommandResponse};
use serde_json::json;

#[test]
fn equivalent_structures_have_the_same_request_digest() {
    let left = json!({"expected_version": 2, "name": "experiment"});
    let right = json!({"name": "experiment", "expected_version": 2});
    assert_eq!(
        RequestDigest::for_json(&left).unwrap(),
        RequestDigest::for_json(&right).unwrap()
    );
}

#[test]
fn idempotency_key_accepts_only_bounded_visible_ascii() {
    assert!(IdempotencyKey::parse("retry-01").is_ok());
    assert!(IdempotencyKey::parse("").is_err());
    assert!(IdempotencyKey::parse("line\nfeed").is_err());
    assert!(IdempotencyKey::parse("evolution-演化").is_err());
    assert!(IdempotencyKey::parse("x".repeat(129)).is_err());
}

#[test]
fn stored_command_responses_are_bounded() {
    assert!(StoredCommandResponse::new(201, json!({"id": "ok"})).is_ok());
    assert_eq!(
        StoredCommandResponse::new(200, json!({"value": "x".repeat(65_536)})),
        Err(ControlError::InvalidArgument(
            "stored response exceeds 64 KiB"
        ))
    );
}
