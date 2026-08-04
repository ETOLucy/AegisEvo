use std::{collections::BTreeMap, path::PathBuf};

use async_trait::async_trait;
use thiserror::Error;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum SandboxTool {
    Search,
    Read,
    Edit,
    Test,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SandboxCommand {
    pub tool: SandboxTool,
    pub arguments: Vec<String>,
    pub working_directory: PathBuf,
    pub environment: BTreeMap<String, String>,
    pub timeout_ms: u64,
    pub output_limit_bytes: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SandboxOutput {
    pub exit_code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub timed_out: bool,
    pub truncated: bool,
}

#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum SandboxError {
    #[error("sandbox policy denied")]
    PolicyDenied,
    #[error("sandbox working directory is invalid")]
    InvalidWorkingDirectory,
    #[error("sandbox process failed")]
    Execution,
    #[error("sandbox process timed out")]
    Timeout,
}

#[async_trait]
pub trait SandboxRunner: Send + Sync {
    async fn run(&self, command: &SandboxCommand) -> Result<SandboxOutput, SandboxError>;
}
