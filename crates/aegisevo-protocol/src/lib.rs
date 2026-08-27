use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use aegisevo_domain::{CandidateGenomeV1, FailurePathologyV1};
use schemars::{JsonSchema, schema_for};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Clone, Copy, Debug, Deserialize, Eq, JsonSchema, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EvaluationCaseRoleV1 {
    Development,
    HiddenValidation,
    SealedFinal,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, JsonSchema, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BenchmarkToolV1 {
    Cargo,
    Python,
    Pip,
    Pytest,
    Shell,
}

#[derive(Clone, Debug, Deserialize, Eq, JsonSchema, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BenchmarkActionV1 {
    pub tool: BenchmarkToolV1,
    pub arguments: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, JsonSchema, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BenchmarkSourceV1 {
    pub organization: String,
    pub repository: String,
    pub pull_number: u64,
    pub language: String,
}

#[derive(Clone, Debug, Deserialize, Eq, JsonSchema, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BenchmarkContentDigestsV1 {
    pub target_commit: String,
    pub test_patch: String,
    pub gold_patch: String,
}

#[derive(Clone, Debug, Deserialize, Eq, JsonSchema, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BenchmarkCaseV1 {
    pub schema_version: String,
    pub benchmark_id: String,
    pub case_id: String,
    pub role: EvaluationCaseRoleV1,
    pub source: BenchmarkSourceV1,
    pub target_commit: String,
    pub platform: String,
    pub setup_actions: Vec<BenchmarkActionV1>,
    pub official_test: BenchmarkActionV1,
    pub test_patch: String,
    pub gold_patch: String,
    pub content_digests: BenchmarkContentDigestsV1,
}

#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ModelUsageV1 {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cached_tokens: u64,
    pub reasoning_tokens: u64,
    pub model_call_count: u32,
}

#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EvaluationFailureV1 {
    pub class: String,
    pub retryable: bool,
}

#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EvaluationObservationV1 {
    pub schema_version: String,
    pub experiment_id: String,
    pub target_pack_id: String,
    pub target_digest: String,
    pub candidate_id: String,
    pub evaluator_id: String,
    pub evaluator_digest: String,
    pub case_id: String,
    pub role: EvaluationCaseRoleV1,
    pub deterministic_seed: u64,
    pub normalized_trajectory_digest: String,
    pub verifier_results: BTreeMap<String, bool>,
    pub pathologies: Vec<FailurePathologyV1>,
    pub task_score: f64,
    pub safety_violation_count: u32,
    pub capability_coverage: f64,
    pub normalized_cost: f64,
    pub latency_ms: u64,
    pub model_name: String,
    pub usage: ModelUsageV1,
    pub estimated_cost: f64,
    #[schemars(required, schema_with = "nullable_evaluation_failure_schema")]
    pub failure: Option<EvaluationFailureV1>,
    pub environment_fingerprint: BTreeMap<String, String>,
    pub started_at_workflow_ms: u64,
    pub completed_at_workflow_ms: u64,
    pub worker_version: String,
}

fn nullable_evaluation_failure_schema(
    generator: &mut schemars::SchemaGenerator,
) -> schemars::Schema {
    generator.subschema_for::<Option<EvaluationFailureV1>>()
}

#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProblemV1 {
    #[serde(rename = "type")]
    pub type_uri: String,
    pub title: String,
    pub status: u16,
    pub code: String,
    pub correlation_id: String,
}

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("failed to create contract directory {path}: {source}")]
    CreateDirectory {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("failed to serialize contract {name}: {source}")]
    Serialize {
        name: &'static str,
        source: serde_json::Error,
    },
    #[error("failed to write contract {path}: {source}")]
    Write {
        path: PathBuf,
        source: std::io::Error,
    },
}

pub fn export_contracts(output_dir: &Path) -> Result<(), ProtocolError> {
    fs::create_dir_all(output_dir).map_err(|source| ProtocolError::CreateDirectory {
        path: output_dir.to_path_buf(),
        source,
    })?;
    write_schema(
        output_dir,
        "candidate-genome.schema.json",
        &schema_for!(CandidateGenomeV1),
    )?;
    write_schema(
        output_dir,
        "benchmark-case.schema.json",
        &schema_for!(BenchmarkCaseV1),
    )?;
    write_schema(
        output_dir,
        "evaluation-observation.schema.json",
        &schema_for!(EvaluationObservationV1),
    )?;
    write_schema(output_dir, "problem.schema.json", &schema_for!(ProblemV1))
}

fn write_schema<T: Serialize>(
    output_dir: &Path,
    name: &'static str,
    schema: &T,
) -> Result<(), ProtocolError> {
    let mut bytes = serde_json::to_vec_pretty(schema)
        .map_err(|source| ProtocolError::Serialize { name, source })?;
    bytes.push(b'\n');
    let path = output_dir.join(name);
    fs::write(&path, bytes).map_err(|source| ProtocolError::Write { path, source })
}


