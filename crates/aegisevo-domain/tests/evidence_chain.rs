use aegisevo_domain::EvidenceChainV1;

fn digest(byte: u8) -> String {
    format!("sha256:{}", format!("{byte:02x}").repeat(32))
}

fn chain() -> EvidenceChainV1 {
    EvidenceChainV1::new(
        "development-001",
        &digest(0xaa),
        &digest(0xbb),
        &digest(0xcc),
        &digest(0xdd),
    )
    .unwrap()
}

#[test]
fn builds_a_content_addressed_chain() {
    let result = chain();
    assert_eq!(result.schema_version, "evidence-chain/v1");
    assert_eq!(result.search_evidence_digest, digest(0xaa));
    assert_eq!(result.report_digest, digest(0xbb));
    assert_eq!(result.gate_decision_digest, digest(0xcc));
    assert_eq!(result.promotion_record_digest, digest(0xdd));
    assert!(result.chain_digest.starts_with("sha256:"));
    assert_eq!(result.chain_digest.len(), "sha256:".len() + 64);
}

#[test]
fn chain_digest_is_deterministic() {
    assert_eq!(chain().chain_digest, chain().chain_digest);
}

#[test]
fn chain_digest_changes_when_a_link_changes() {
    let changed = EvidenceChainV1::new(
        "development-001",
        &digest(0xaa),
        &digest(0xbe),
        &digest(0xcc),
        &digest(0xdd),
    )
    .unwrap();
    assert_ne!(chain().chain_digest, changed.chain_digest);
}

#[test]
fn rejects_non_canonical_digests() {
    for value in [
        "not-a-digest".to_owned(),
        format!("sha256:{}", "z".repeat(64)),
        format!("sha256:{}", "a".repeat(63)),
        "sha256:".to_owned(),
    ] {
        let result = EvidenceChainV1::new(
            "development-001",
            &value,
            &digest(0xbb),
            &digest(0xcc),
            &digest(0xdd),
        );
        assert!(result.is_err());
    }
}

#[test]
fn rejects_empty_or_private_experiment_id() {
    let empty = EvidenceChainV1::new(
        "",
        &digest(0xaa),
        &digest(0xbb),
        &digest(0xcc),
        &digest(0xdd),
    );
    assert!(empty.is_err());
    let private = EvidenceChainV1::new(
        "https://private.invalid",
        &digest(0xaa),
        &digest(0xbb),
        &digest(0xcc),
        &digest(0xdd),
    );
    assert!(private.is_err());
}
