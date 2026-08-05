use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::{DomainError, canonical_json};

pub const TARGET_PACK_SCHEMA_V2: &str = "repoaegis-target-pack/v2";
const _SENSITIVE_PATTERNS: [&str; 6] = [
    "openai_api_key",
    "experimental_bearer_token",
    "ghp_",
    "sk-",
    "begin private key",
    "begin rsa private key",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TargetPackRuntimeV2 {
    pub commit_sha: String,
    pub source_digest: String,
    pub pyproject_digest: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TargetPackPolicyV2 {
    pub permissions_digest: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TargetPackV2 {
    pub schema_version: String,
    pub target_id: String,
    pub runtime: TargetPackRuntimeV2,
    pub images: BTreeMap<String, String>,
    pub policy: TargetPackPolicyV2,
    pub digest: String,
}

impl TargetPackV2 {
    pub fn parse(value: Value) -> Result<Self, DomainError> {
        let pack: TargetPackV2 = serde_json::from_value(value)
            .map_err(|error| DomainError::InvalidTargetPack(error.to_string()))?;
        pack.validate()?;
        Ok(pack)
    }

    pub fn validate(&self) -> Result<(), DomainError> {
        if self.schema_version != TARGET_PACK_SCHEMA_V2 {
            return Err(DomainError::InvalidTargetPack(
                "unsupported target pack schema version".to_string(),
            ));
        }
        if self.target_id.is_empty() {
            return Err(DomainError::InvalidTargetPack(
                "target id must not be empty".to_string(),
            ));
        }
        if !is_sha256_hex(&self.digest) {
            return Err(DomainError::InvalidTargetPack(
                "target pack digest must be 64 lowercase hex".to_string(),
            ));
        }
        let serialized = serde_json::to_string(self)
            .map_err(|error| DomainError::Serialization(error.to_string()))?;
        let lowered = serialized.to_ascii_lowercase();
        for pattern in _SENSITIVE_PATTERNS {
            if lowered.contains(pattern) {
                return Err(DomainError::InvalidTargetPack(
                    "target pack contains sensitive material".to_string(),
                ));
            }
        }
        let computed = self.content_digest()?;
        if computed != self.digest {
            return Err(DomainError::InvalidTargetPack(
                "target pack digest does not match its content".to_string(),
            ));
        }
        Ok(())
    }

    /// Recompute the content-addressed digest over the canonical manifest,
    /// excluding the `digest` field itself.
    pub fn content_digest(&self) -> Result<String, DomainError> {
        let mut value = serde_json::to_value(self)
            .map_err(|error| DomainError::Serialization(error.to_string()))?;
        let object = value.as_object_mut().ok_or_else(|| {
            DomainError::InvalidTargetPack("target pack is not an object".to_string())
        })?;
        object.remove("digest");
        let canonical = canonical_json(&value)?;
        let digest = Sha256::digest(canonical);
        Ok(hex::encode(digest))
    }
}

fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, 'a'..='f'))
}
