use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use async_trait::async_trait;
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    process::Command,
    time::timeout,
};

use crate::{SandboxCommand, SandboxError, SandboxOutput, SandboxRunner, SandboxTool};

const MAX_ARGUMENTS: usize = 128;
const MAX_ARGUMENT_BYTES: usize = 262_144;
const MAX_ENVIRONMENT_ENTRIES: usize = 128;
const MAX_ENVIRONMENT_BYTES: usize = 262_144;

pub struct ProcessSandbox {
    workspace_root: PathBuf,
    executables: BTreeMap<SandboxTool, PathBuf>,
}

impl ProcessSandbox {
    pub fn new(
        workspace_root: &Path,
        executables: BTreeMap<SandboxTool, PathBuf>,
    ) -> Result<Self, SandboxError> {
        let workspace_root = workspace_root
            .canonicalize()
            .map_err(|_| SandboxError::InvalidWorkingDirectory)?;
        if executables.is_empty() {
            return Err(SandboxError::PolicyDenied);
        }
        Ok(Self {
            workspace_root,
            executables,
        })
    }
}

fn is_sensitive_environment_key(key: &str) -> bool {
    let key = key.to_ascii_uppercase();
    [
        "API_KEY",
        "TOKEN",
        "SECRET",
        "AUTHORIZATION",
        "PROXY",
        "BASE_URL",
        "API_BASE",
        "DATABASE_URL",
    ]
    .iter()
    .any(|marker| key.contains(marker))
}

async fn read_bounded<R>(reader: R, limit: usize) -> Result<(Vec<u8>, bool), SandboxError>
where
    R: AsyncRead + Unpin,
{
    let read_limit = u64::try_from(limit).unwrap_or(u64::MAX).saturating_add(1);
    let mut bytes = Vec::with_capacity(limit.min(8_192));
    reader
        .take(read_limit)
        .read_to_end(&mut bytes)
        .await
        .map_err(|_| SandboxError::Execution)?;
    let truncated = bytes.len() > limit;
    bytes.truncate(limit);
    Ok((bytes, truncated))
}

#[async_trait]
impl SandboxRunner for ProcessSandbox {
    async fn run(&self, command: &SandboxCommand) -> Result<SandboxOutput, SandboxError> {
        let executable = self
            .executables
            .get(&command.tool)
            .ok_or(SandboxError::PolicyDenied)?;
        let working_directory = command
            .working_directory
            .canonicalize()
            .map_err(|_| SandboxError::InvalidWorkingDirectory)?;
        if !working_directory.starts_with(&self.workspace_root) {
            return Err(SandboxError::InvalidWorkingDirectory);
        }
        if command.arguments.len() > MAX_ARGUMENTS
            || command.arguments.iter().map(String::len).sum::<usize>() > MAX_ARGUMENT_BYTES
            || command.environment.len() > MAX_ENVIRONMENT_ENTRIES
            || command
                .environment
                .iter()
                .map(|(key, value)| key.len().saturating_add(value.len()))
                .sum::<usize>()
                > MAX_ENVIRONMENT_BYTES
            || command.timeout_ms == 0
            || command.output_limit_bytes == 0
        {
            return Err(SandboxError::PolicyDenied);
        }

        let mut child = Command::new(executable);
        child
            .args(&command.arguments)
            .current_dir(working_directory)
            .env_clear()
            .envs(
                command
                    .environment
                    .iter()
                    .filter(|(key, _)| !is_sensitive_environment_key(key)),
            )
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let mut child = child.spawn().map_err(|_| SandboxError::Execution)?;
        let stdout = child.stdout.take().ok_or(SandboxError::Execution)?;
        let stderr = child.stderr.take().ok_or(SandboxError::Execution)?;
        let completion = async {
            let (stdout, stderr, status) = tokio::join!(
                read_bounded(stdout, command.output_limit_bytes),
                read_bounded(stderr, command.output_limit_bytes),
                child.wait()
            );
            let (stdout, stdout_truncated) = stdout?;
            let (stderr, stderr_truncated) = stderr?;
            let status = status.map_err(|_| SandboxError::Execution)?;
            Ok(SandboxOutput {
                exit_code: status.code(),
                stdout,
                stderr,
                timed_out: false,
                truncated: stdout_truncated || stderr_truncated,
            })
        };
        timeout(Duration::from_millis(command.timeout_ms), completion)
            .await
            .map_err(|_| SandboxError::Timeout)?
    }
}
