use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{DomainError, ExperimentArm, ExperimentBudget, canonical_json};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FrozenProtocolInputV1 {
    pub experiment_id: String,
    pub model_name: String,
    pub model_version: String,
    pub candidate_id: String,
    pub arm_candidate_ids: BTreeMap<ExperimentArm, String>,
    pub evaluator_digest: String,
    pub benchmark_digest: String,
    pub task_role_manifest_digest: String,
    pub budget: ExperimentBudget,
    pub max_output_tokens: u32,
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FrozenRunV1 {
    pub model_name: String,
    pub model_version: String,
    pub arm_candidate_ids: BTreeMap<ExperimentArm, String>,
    pub evaluator_digest: String,
    pub benchmark_digest: String,
    pub task_role_manifest_digest: String,
    pub max_model_calls: u32,
    pub max_total_tokens: u64,
    pub max_output_tokens: u32,
    pub time_limit_ms: u64,
    pub tools: std::collections::BTreeSet<String>,
    pub safety_policy_digest: String,
    pub seeds: Vec<u64>,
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
    pub fn protocol(&self) -> &FrozenProtocolInputV1 {
        &self.protocol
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
    pub fn authorize_run(&self, run: &FrozenRunV1) -> Result<(), DomainError> {
        self.verify_digest()?;
        let protocol = &self.protocol;
        let authorized = run.model_name == protocol.model_name
            && run.model_version == protocol.model_version
            && run.arm_candidate_ids == protocol.arm_candidate_ids
            && run.evaluator_digest == protocol.evaluator_digest
            && run.benchmark_digest == protocol.benchmark_digest
            && run.task_role_manifest_digest == protocol.task_role_manifest_digest
            && run.max_model_calls == protocol.budget.max_model_calls
            && run.max_total_tokens == protocol.budget.max_total_tokens
            && run.max_output_tokens == protocol.max_output_tokens
            && run.time_limit_ms == protocol.budget.time_limit_ms
            && run.tools == protocol.budget.tools
            && run.safety_policy_digest == protocol.safety_policy_digest
            && run.seeds == protocol.seeds;
        if authorized { Ok(()) } else { Err(invalid()) }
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
    let allowed_mutable_fields = [
        "prompts",
        "context_modules",
        "tool_policy",
        "retrieval_policy",
        "harness_parameters",
        "coordination_protocol",
    ];
    let strings = [
        &value.experiment_id,
        &value.model_name,
        &value.model_version,
    ];
    let valid = strings
        .iter()
        .all(|value| !value.trim().is_empty() && !is_private(value))
        && canonical_candidate_id(&value.candidate_id)
        && value.arm_candidate_ids.len() == 3
        && [
            ExperimentArm::Baseline,
            ExperimentArm::RandomSearch,
            ExperimentArm::Evolution,
        ]
        .iter()
        .all(|arm| {
            value
                .arm_candidate_ids
                .get(arm)
                .is_some_and(|id| canonical_candidate_id(id))
        })
        && value.arm_candidate_ids.get(&ExperimentArm::Evolution) == Some(&value.candidate_id)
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
        && value
            .budget
            .mutable_genome_fields
            .iter()
            .all(|field| allowed_mutable_fields.contains(&field.as_str()))
        && value.budget.candidate_count > 0
        && value.max_output_tokens > 0
        && u64::from(value.max_output_tokens) <= value.budget.max_total_tokens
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
