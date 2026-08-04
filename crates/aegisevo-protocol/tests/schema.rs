use std::fs;

use aegisevo_domain::{CandidateGenomeV1, candidate_id};
use aegisevo_protocol::export_contracts;
use serde_json::Value;

const VALID_FIXTURE: &str = include_str!("../../../contracts/v1/fixtures/candidate-valid.json");
const INVALID_FIXTURE: &str =
    include_str!("../../../contracts/v1/fixtures/candidate-invalid-path.json");
const EXPECTED_DIGEST: &str = include_str!("../../../contracts/v1/fixtures/candidate-valid.digest");

#[test]
fn candidate_schema_is_strict_versioned_and_deterministic() {
    let output = tempfile::tempdir().expect("temporary directory should be available");
    export_contracts(output.path()).expect("contracts should export");

    let schema_path = output.path().join("candidate-genome.schema.json");
    let bytes = fs::read(&schema_path).expect("candidate schema should exist");
    assert!(bytes.ends_with(b"\n"));
    let schema: Value = serde_json::from_slice(&bytes).expect("schema should be valid JSON");
    assert_eq!(schema["title"], "CandidateGenomeV1");
    assert_eq!(schema["additionalProperties"], false);
    assert!(
        schema["required"]
            .as_array()
            .expect("required should be an array")
            .contains(&Value::String("schema_version".to_owned()))
    );

    let second = tempfile::tempdir().expect("second temporary directory should be available");
    export_contracts(second.path()).expect("second export should succeed");
    assert_eq!(
        bytes,
        fs::read(second.path().join("candidate-genome.schema.json"))
            .expect("second schema should exist")
    );
}

#[test]
fn problem_schema_is_strict_and_contains_no_sensitive_fields() {
    let output = tempfile::tempdir().expect("temporary directory should be available");
    export_contracts(output.path()).expect("contracts should export");
    let schema: Value = serde_json::from_slice(
        &fs::read(output.path().join("problem.schema.json")).expect("problem schema should exist"),
    )
    .expect("problem schema should be JSON");
    assert_eq!(schema["additionalProperties"], false);
    let text = schema.to_string();
    for forbidden in ["token", "sql", "request_body", "stack"] {
        assert!(!text.contains(forbidden));
    }
}

#[test]
fn evaluation_observation_schema_requires_usage_without_connection_metadata() {
    let output = tempfile::tempdir().expect("temporary directory should be available");
    export_contracts(output.path()).expect("contracts should export");
    let schema: Value = serde_json::from_slice(
        &fs::read(output.path().join("evaluation-observation.schema.json"))
            .expect("observation schema should exist"),
    )
    .expect("observation schema should be JSON");

    let required = schema["required"]
        .as_array()
        .expect("required should be an array");
    for name in ["model_name", "usage", "estimated_cost", "failure"] {
        assert!(required.iter().any(|value| value == name));
    }
    assert!(
        schema["properties"]["failure"]["anyOf"]
            .as_array()
            .expect("failure should be nullable")
            .iter()
            .any(|value| value["type"] == "null")
    );
    let encoded = serde_json::to_string(&schema).expect("schema should serialize");
    for forbidden in ["base_url", "request_url", "proxy_url", "authorization"] {
        assert!(!encoded.contains(forbidden));
    }
}

#[test]
fn benchmark_case_schema_is_strict_and_contains_no_connection_metadata() {
    let output = tempfile::tempdir().expect("temporary output");
    export_contracts(output.path()).expect("contracts should export");
    let schema: Value = serde_json::from_slice(
        &fs::read(output.path().join("benchmark-case.schema.json"))
            .expect("benchmark schema should exist"),
    )
    .expect("benchmark schema should be JSON");

    assert_eq!(schema["title"], "BenchmarkCaseV1");
    assert_eq!(schema["additionalProperties"], false);
    let required = schema["required"].as_array().expect("required fields");
    for field in ["schema_version", "role", "target_commit", "content_digests"] {
        assert!(required.contains(&Value::String(field.to_owned())));
    }
    let encoded = serde_json::to_string(&schema).unwrap().to_ascii_lowercase();
    for forbidden in [
        "endpoint",
        "base_url",
        "proxy",
        "credential",
        "authorization",
    ] {
        assert!(!encoded.contains(forbidden));
    }
}

#[test]
fn candidate_fixture_round_trips_and_matches_digest() {
    let candidate: CandidateGenomeV1 =
        serde_json::from_str(VALID_FIXTURE).expect("valid fixture should deserialize");
    let round_trip =
        serde_json::to_value(&candidate).expect("candidate should serialize after validation");
    let source: Value = serde_json::from_str(VALID_FIXTURE).expect("fixture should be valid JSON");

    assert_eq!(round_trip, source);
    assert_eq!(
        candidate_id(&candidate).expect("candidate should hash"),
        EXPECTED_DIGEST.trim()
    );
}

#[test]
fn candidate_fixture_rejects_unknown_path_field() {
    assert!(serde_json::from_str::<CandidateGenomeV1>(INVALID_FIXTURE).is_err());
}
