use std::{
    collections::BTreeMap,
    env,
    path::{Component, Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use async_trait::async_trait;
use sha2::{Digest, Sha256};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    process::Command,
    time::timeout,
};

use crate::{SandboxCommand, SandboxError, SandboxOutput, SandboxRunner, SandboxTool};

pub struct RepositorySandbox {
    root: PathBuf,
    git: PathBuf,
    cargo: PathBuf,
    rg: PathBuf,
}

impl RepositorySandbox {
    pub fn new(root: &Path, git: &Path, cargo: &Path, rg: &Path) -> Result<Self, SandboxError> {
        Ok(Self {
            root: canonical_dir(root)?,
            git: canonical_file(git)?,
            cargo: canonical_file(cargo)?,
            rg: canonical_file(rg)?,
        })
    }
}

#[async_trait]
impl SandboxRunner for RepositorySandbox {
    async fn run(&self, command: &SandboxCommand) -> Result<SandboxOutput, SandboxError> {
        validate_command(&self.root, command)?;
        match command.tool {
            SandboxTool::Read if is_git_read(&command.arguments) => {
                run_process(&self.git, &command.arguments, command).await
            }
            SandboxTool::Read => read_file(command),
            SandboxTool::Edit if is_git_apply(&command.arguments) => {
                run_process(&self.git, &command.arguments, command).await
            }
            SandboxTool::Edit => edit_file(command),
            SandboxTool::Search => {
                let query = command
                    .arguments
                    .first()
                    .ok_or(SandboxError::PolicyDenied)?;
                let mut output = run_process(
                    &self.rg,
                    &[
                        "--fixed-strings".to_owned(),
                        "--line-number".to_owned(),
                        "--".to_owned(),
                        query.clone(),
                        ".".to_owned(),
                    ],
                    command,
                )
                .await?;
                if output.exit_code == Some(1) {
                    output.exit_code = Some(0);
                }
                Ok(output)
            }
            SandboxTool::Test => {
                let arguments = match command.arguments.as_slice() {
                    [suite] if suite == "workspace" => {
                        vec!["test".to_owned(), "--workspace".to_owned()]
                    }
                    [first, ..] if first == "test" => command.arguments.clone(),
                    _ => return Err(SandboxError::PolicyDenied),
                };
                run_process(&self.cargo, &arguments, command).await
            }
        }
    }
}

fn validate_command(root: &Path, command: &SandboxCommand) -> Result<(), SandboxError> {
    let cwd = command
        .working_directory
        .canonicalize()
        .map_err(|_| SandboxError::InvalidWorkingDirectory)?;
    if !cwd.starts_with(root)
        || command.arguments.is_empty()
        || command.arguments.len() > 128
        || command.arguments.iter().map(String::len).sum::<usize>() > 262_144
        || !command.environment.is_empty()
        || command.timeout_ms == 0
        || command.output_limit_bytes == 0
    {
        return Err(SandboxError::PolicyDenied);
    }
    Ok(())
}

fn is_git_read(arguments: &[String]) -> bool {
    matches!(
        arguments.first().map(String::as_str),
        Some("rev-parse" | "status")
    )
}

fn is_git_apply(arguments: &[String]) -> bool {
    arguments.len() == 2 && arguments.first().map(String::as_str) == Some("apply")
}

fn read_file(command: &SandboxCommand) -> Result<SandboxOutput, SandboxError> {
    let [relative] = command.arguments.as_slice() else {
        return Err(SandboxError::PolicyDenied);
    };
    let path = contained_path(&command.working_directory, relative)?;
    let mut bytes = std::fs::read(path).map_err(|_| SandboxError::Execution)?;
    let truncated = bytes.len() > command.output_limit_bytes;
    bytes.truncate(command.output_limit_bytes);
    Ok(output(Some(0), bytes, Vec::new(), truncated))
}

fn edit_file(command: &SandboxCommand) -> Result<SandboxOutput, SandboxError> {
    let [relative, expected_digest, replacement] = command.arguments.as_slice() else {
        return Err(SandboxError::PolicyDenied);
    };
    if expected_digest.len() != 64 || !expected_digest.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(SandboxError::PolicyDenied);
    }
    let path = contained_path(&command.working_directory, relative)?;
    let current = std::fs::read(&path).map_err(|_| SandboxError::Execution)?;
    if format!("{:x}", Sha256::digest(current)) != expected_digest.to_ascii_lowercase() {
        return Ok(output(Some(1), Vec::new(), Vec::new(), false));
    }
    std::fs::write(path, replacement.as_bytes()).map_err(|_| SandboxError::Execution)?;
    Ok(output(Some(0), Vec::new(), Vec::new(), false))
}

fn contained_path(root: &Path, relative: &str) -> Result<PathBuf, SandboxError> {
    let relative = Path::new(relative);
    if relative.is_absolute()
        || !relative
            .components()
            .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
    {
        return Err(SandboxError::PolicyDenied);
    }
    let root = root
        .canonicalize()
        .map_err(|_| SandboxError::InvalidWorkingDirectory)?;
    let path = root
        .join(relative)
        .canonicalize()
        .map_err(|_| SandboxError::Execution)?;
    if !path.starts_with(root) || !path.is_file() {
        return Err(SandboxError::PolicyDenied);
    }
    Ok(path)
}

async fn run_process(
    executable: &Path,
    arguments: &[String],
    command: &SandboxCommand,
) -> Result<SandboxOutput, SandboxError> {
    let mut child = Command::new(executable)
        .args(arguments)
        .current_dir(&command.working_directory)
        .env_clear()
        .envs(safe_process_environment())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| SandboxError::Execution)?;
    let stdout = child.stdout.take().ok_or(SandboxError::Execution)?;
    let stderr = child.stderr.take().ok_or(SandboxError::Execution)?;
    timeout(Duration::from_millis(command.timeout_ms), async {
        let (stdout, stderr, status) = tokio::join!(
            read_bounded(stdout, command.output_limit_bytes),
            read_bounded(stderr, command.output_limit_bytes),
            child.wait()
        );
        let (stdout, stdout_cut) = stdout?;
        let (stderr, stderr_cut) = stderr?;
        Ok(output(
            status.map_err(|_| SandboxError::Execution)?.code(),
            stdout,
            stderr,
            stdout_cut || stderr_cut,
        ))
    })
    .await
    .map_err(|_| SandboxError::Timeout)?
}

fn safe_process_environment() -> BTreeMap<String, String> {
    [
        "PATH",
        "PATHEXT",
        "SystemRoot",
        "TEMP",
        "TMP",
        "HOME",
        "USERPROFILE",
        "CARGO_HOME",
        "RUSTUP_HOME",
        "RUSTC",
    ]
    .into_iter()
    .filter_map(|key| env::var(key).ok().map(|value| (key.to_owned(), value)))
    .collect()
}

async fn read_bounded<R: AsyncRead + Unpin>(
    reader: R,
    limit: usize,
) -> Result<(Vec<u8>, bool), SandboxError> {
    let mut bytes = Vec::new();
    reader
        .take(u64::try_from(limit).unwrap_or(u64::MAX).saturating_add(1))
        .read_to_end(&mut bytes)
        .await
        .map_err(|_| SandboxError::Execution)?;
    let truncated = bytes.len() > limit;
    bytes.truncate(limit);
    Ok((bytes, truncated))
}

fn output(
    exit_code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    truncated: bool,
) -> SandboxOutput {
    SandboxOutput {
        exit_code,
        stdout,
        stderr,
        timed_out: false,
        truncated,
    }
}

fn canonical_dir(path: &Path) -> Result<PathBuf, SandboxError> {
    let value = path
        .canonicalize()
        .map_err(|_| SandboxError::InvalidWorkingDirectory)?;
    if value.is_dir() {
        Ok(value)
    } else {
        Err(SandboxError::InvalidWorkingDirectory)
    }
}
fn canonical_file(path: &Path) -> Result<PathBuf, SandboxError> {
    let value = path
        .canonicalize()
        .map_err(|_| SandboxError::PolicyDenied)?;
    if value.is_file() {
        Ok(value)
    } else {
        Err(SandboxError::PolicyDenied)
    }
}
