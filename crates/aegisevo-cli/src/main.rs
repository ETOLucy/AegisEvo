use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    process::ExitCode,
};

use aegisevo_domain::{DomainError, run_fixture_experiment};
use aegisevo_protocol::{ProtocolError, export_contracts};
use clap::{Args, Parser, Subcommand};
use thiserror::Error;

#[derive(Debug, Parser)]
#[command(
    name = "aegisevo",
    about = "Governed, deterministic agent harness evolution"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    Demo(DemoArgs),
    Contracts {
        #[command(subcommand)]
        command: ContractsCommand,
    },
}

#[derive(Debug, Args)]
struct DemoArgs {
    #[arg(long)]
    seed: u64,
    #[arg(long)]
    output: PathBuf,
    #[arg(long)]
    force: bool,
}

#[derive(Debug, Subcommand)]
enum ContractsCommand {
    Export(ExportArgs),
}

#[derive(Debug, Args)]
struct ExportArgs {
    #[arg(long)]
    output: PathBuf,
}

#[derive(Debug, Error)]
enum CliError {
    #[error(transparent)]
    Domain(#[from] DomainError),
    #[error(transparent)]
    Protocol(#[from] ProtocolError),
    #[error("failed to serialize demo report: {0}")]
    Serialize(#[from] serde_json::Error),
    #[error("output already exists; pass --force to replace it: {0}")]
    OutputExists(PathBuf),
    #[error("failed to create output directory {path}: {source}")]
    CreateDirectory {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("failed to write output {path}: {source}")]
    Write {
        path: PathBuf,
        source: std::io::Error,
    },
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<(), CliError> {
    match cli.command {
        Command::Demo(args) => run_demo(args),
        Command::Contracts {
            command: ContractsCommand::Export(args),
        } => export_contracts(&args.output).map_err(CliError::from),
    }
}

fn run_demo(args: DemoArgs) -> Result<(), CliError> {
    let report = run_fixture_experiment(args.seed)?;
    let mut bytes = serde_json::to_vec_pretty(&report)?;
    bytes.push(b'\n');
    write_output(&args.output, &bytes, args.force)?;
    println!(
        "wrote {} candidates across {} cases and {} pathology niches to {}",
        report.candidate_count,
        report.case_count,
        report.niche_count,
        args.output.display()
    );
    Ok(())
}

fn write_output(path: &Path, bytes: &[u8], force: bool) -> Result<(), CliError> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent).map_err(|source| CliError::CreateDirectory {
            path: parent.to_path_buf(),
            source,
        })?;
    }

    if force {
        return fs::write(path, bytes).map_err(|source| CliError::Write {
            path: path.to_path_buf(),
            source,
        });
    }

    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|source| {
            if source.kind() == std::io::ErrorKind::AlreadyExists {
                CliError::OutputExists(path.to_path_buf())
            } else {
                CliError::Write {
                    path: path.to_path_buf(),
                    source,
                }
            }
        })?;
    output.write_all(bytes).map_err(|source| CliError::Write {
        path: path.to_path_buf(),
        source,
    })
}
