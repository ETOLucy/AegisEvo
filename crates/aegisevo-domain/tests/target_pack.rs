use std::collections::BTreeMap;

use aegisevo_domain::{
    DomainError, TARGET_PACK_SCHEMA_V2, TargetPackPolicyV2, TargetPackRuntimeV2, TargetPackV2,
};
use serde_json::json;

fn valid_pack() -> TargetPackV2 {
    let mut pack = TargetPackV2 {
        schema_version: TARGET_PACK_SCHEMA_V2.to_string(),
        target_id: "repoaegis-v2".to_string(),
        runtime: TargetPackRuntimeV2 {
            commit_sha: "a".repeat(40),
            source_digest: "b".repeat(64),
            pyproject_digest: "c".repeat(64),
        },
        images: BTreeMap::from([(
            "python-3.12".to_string(),
            "python@sha256:496a05315a012e6f51a465cd89b8d1cae53d01b6c8cf098291a4094706f3e0d4"
                .to_string(),
        )]),
        policy: TargetPackPolicyV2 {
            permissions_digest: "d".repeat(64),
        },
        digest: String::new(),
    };
    pack.digest = pack.content_digest().expect("digest");
    pack
}

#[test]
fn parses_valid_target_pack() {
    let pack = valid_pack();
    let value = serde_json::to_value(pack).expect("serialize");
    let parsed = TargetPackV2::parse(value).expect("parse");
    assert_eq!(parsed.digest.len(), 64);
    assert_eq!(parsed.target_id, "repoaegis-v2");
}

#[test]
fn rejects_digest_mismatch() {
    let mut pack = valid_pack();
    pack.digest = "0".repeat(64);
    let value = serde_json::to_value(pack).expect("serialize");
    let error = TargetPackV2::parse(value).expect_err("must reject");
    assert!(matches!(error, DomainError::InvalidTargetPack(_)));
}

#[test]
fn rejects_tampered_runtime() {
    let mut pack = valid_pack();
    pack.runtime.commit_sha = "e".repeat(40);
    let value = serde_json::to_value(pack).expect("serialize");
    let error = TargetPackV2::parse(value).expect_err("must reject");
    assert!(matches!(error, DomainError::InvalidTargetPack(_)));
}

#[test]
fn rejects_unsupported_schema() {
    let mut pack = valid_pack();
    pack.schema_version = "repoaegis-target-pack/v1".to_string();
    let value = serde_json::to_value(pack).expect("serialize");
    let error = TargetPackV2::parse(value).expect_err("must reject");
    assert!(matches!(error, DomainError::InvalidTargetPack(_)));
}

#[test]
fn rejects_sensitive_material() {
    let mut pack = valid_pack();
    pack.images
        .insert("runtime".to_string(), "sk-secret-in-image".to_string());
    pack.digest = pack.content_digest().expect("digest");
    let value = serde_json::to_value(pack).expect("serialize");
    let error = TargetPackV2::parse(value).expect_err("must reject");
    assert!(matches!(error, DomainError::InvalidTargetPack(_)));
}

#[test]
fn digest_is_content_addressed() {
    let first = valid_pack();
    let second = valid_pack();
    assert_eq!(first.digest, second.digest);
    assert_eq!(json!(first.digest), json!(second.digest));
}

#[test]
#[ignore = "requires Python-exported target pack fixture"]
fn cross_language_digest_matches_python_export() {
    let raw = std::fs::read_to_string("/work/.target-pack-test.json").expect("fixture file");
    let value: serde_json::Value = serde_json::from_str(&raw).expect("fixture json");
    let pack = TargetPackV2::parse(value).expect("parse python export");
    let exported_digest = raw
        .lines()
        .find(|line| line.contains("\"digest\""))
        .and_then(|line| line.split(':').nth(1))
        .map(|part| part.trim().trim_matches(','))
        .unwrap_or_default()
        .trim_matches('"');
    assert_eq!(
        pack.digest, exported_digest,
        "Rust recomputed digest must match Python export"
    );
}
