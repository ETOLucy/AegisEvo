use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{DomainError, canonical_json};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceChainV1 {
    pub schema_version: String,
    pub experiment_id: String,
    pub search_evidence_digest: String,
    pub report_digest: String,
    pub gate_decision_digest: String,
    pub promotion_record_digest: String,
    pub chain_digest: String,
}

impl EvidenceChainV1 {
    pub fn new(
        experiment_id: &str,
        search_evidence_digest: &str,
        report_digest: &str,
        gate_decision_digest: &str,
        promotion_record_digest: &str,
    ) -> Result<Self, DomainError> {
        let digests = [
            ("search_evidence", search_evidence_digest),
            ("report", report_digest),
            ("gate_decision", gate_decision_digest),
            ("promotion_record", promotion_record_digest),
        ];
        if experiment_id.is_empty() || private(experiment_id) {
            return Err(invalid());
        }
        if digests.iter().any(|(_, digest)| !canonical_digest(digest)) {
            return Err(invalid());
        }
        let mut chain = Self {
            schema_version: "evidence-chain/v1".to_owned(),
            experiment_id: experiment_id.to_owned(),
            search_evidence_digest: search_evidence_digest.to_owned(),
            report_digest: report_digest.to_owned(),
            gate_decision_digest: gate_decision_digest.to_owned(),
            promotion_record_digest: promotion_record_digest.to_owned(),
            chain_digest: String::new(),
        };
        let chain_digest = Sha256::digest(canonical_json(&chain)?);
        chain.chain_digest = format!("sha256:{}", hex::encode(chain_digest));
        Ok(chain)
    }
}

fn canonical_digest(value: &str) -> bool {
    value
        .strip_prefix("sha256:")
        .is_some_and(|digest| digest.len() == 64 && lower_hex(digest))
}

fn lower_hex(value: &str) -> bool {
    value
        .bytes()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn private(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    [
        "://",
        "authorization",
        "bearer ",
        "api_key",
        "base_url",
        "proxy",
        "raw_transport",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
}

fn invalid() -> DomainError {
    DomainError::InvalidEvidenceChain("invalid evidence chain input".to_owned())
}
