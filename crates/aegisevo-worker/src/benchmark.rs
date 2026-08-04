use std::path::{Path, PathBuf};

use aegisevo_protocol::EvaluationCaseRoleV1;
use async_trait::async_trait;
use thiserror::Error;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BenchmarkCase {
    pub benchmark_id: String,
    pub case_id: String,
    pub target_revision: String,
    pub role: EvaluationCaseRoleV1,
    pub frozen_protocol_digest: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MaterializedCase {
    pub benchmark_id: String,
    pub case_id: String,
    pub workspace: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VerifierOutcome {
    pub passed: bool,
    pub score: f64,
}

#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum BenchmarkError {
    #[error("invalid benchmark case")]
    InvalidCase,
    #[error("benchmark materialization failed")]
    Materialization,
    #[error("benchmark verification failed")]
    Verification,
    #[error("benchmark gold patch is invalid")]
    InvalidGold,
    #[error("benchmark role is not authorized")]
    RoleDenied,
}

#[async_trait]
pub trait BenchmarkAdapter: Send + Sync {
    async fn materialize(
        &self,
        case: &BenchmarkCase,
        destination: &Path,
    ) -> Result<MaterializedCase, BenchmarkError>;

    async fn verify(&self, case: &MaterializedCase) -> Result<VerifierOutcome, BenchmarkError>;
}
