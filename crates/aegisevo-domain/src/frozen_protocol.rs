use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{DomainError, ExperimentBudget, canonical_json};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FrozenProtocolInputV1 {
    pub experiment_id: String,
    pub model_name: String,
    pub model_version: String,
    pub candidate_id: String,
    pub evaluator_digest: String,
    pub benchmark_digest: String,
    pub task_role_manifest_digest: String,
    pub budget: ExperimentBudget,
    pub safety_policy_digest: String,
    pub seeds: Vec<u64>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FrozenProtocolV1 {
    schema_version: String,
    protocol: FrozenProtocolInputV1,
    digest: String,
}

impl FrozenProtocolV1 {
    pub fn freeze(protocol: FrozenProtocolInputV1) -> Result<Self, DomainError> {
        validate(&protocol)?;
        let digest = content_digest(&protocol)?;
        Ok(Self {
            schema_version: "frozen-protocol/v1".to_owned(),
            protocol,
            digest,
        })
    }

    pub fn digest(&self) -> &str {
        &self.digest
    }
    pub fn experiment_id(&self) -> &str {
        &self.protocol.experiment_id
    }
    pub fn verify_digest(&self) -> Result<(), DomainError> {
        if self.schema_version == "frozen-protocol/v1"
            && content_digest(&self.protocol)? == self.digest
        {
            Ok(())
        } else {
            Err(invalid())
        }
    }

    pub fn reopen(&self, new_experiment_id: &str) -> Result<Self, DomainError> {
        if new_experiment_id == self.protocol.experiment_id {
            return Err(invalid());
        }
        let mut protocol = self.protocol.clone();
        protocol.experiment_id = new_experiment_id.to_owned();
        Self::freeze(protocol)
    }
}

fn validate(value: &FrozenProtocolInputV1) -> Result<(), DomainError> {
    let strings = [
        &value.experiment_id,
        &value.model_name,
        &value.model_version,
    ];
    let valid = strings
        .iter()
        .all(|value| !value.trim().is_empty() && !is_private(value))
        && canonical_candidate_id(&value.candidate_id)
        && [
            &value.evaluator_digest,
            &value.benchmark_digest,
            &value.task_role_manifest_digest,
            &value.safety_policy_digest,
        ]
        .iter()
        .all(|digest| canonical_digest(digest))
        && value.budget.model_name == value.model_name
        && value.budget.max_model_calls > 0
        && value.budget.max_total_tokens > 0
        && value.budget.time_limit_ms > 0
        && !value.budget.tools.is_empty()
        && !value.budget.mutable_genome_fields.is_empty()
        && value.budget.candidate_count > 0
        && !value.seeds.is_empty();
    if valid { Ok(()) } else { Err(invalid()) }
}

fn canonical_candidate_id(value: &str) -> bool {
    value
        .strip_prefix("cand_")
        .is_some_and(|digest| digest.len() == 64 && is_lower_hex(digest))
}

fn canonical_digest(value: &str) -> bool {
    value
        .strip_prefix("sha256:")
        .is_some_and(|digest| digest.len() == 64 && is_lower_hex(digest))
}

fn is_lower_hex(value: &str) -> bool {
    value
        .bytes()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn is_private(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    [
        "://",
        "authorization",
        "bearer ",
        "api_key",
        "api-key",
        "base_url",
        "proxy=",
        "127.0.0.1",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
}

fn content_digest<T: Serialize>(value: &T) -> Result<String, DomainError> {
    Ok(format!(
        "sha256:{}",
        hex::encode(Sha256::digest(canonical_json(value)?))
    ))
}

fn invalid() -> DomainError {
    DomainError::StatisticalInput("invalid frozen protocol".to_owned())
}
