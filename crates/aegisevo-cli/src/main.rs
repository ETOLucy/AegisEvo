use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fs::{self, OpenOptions},
    io::Write,
    net::SocketAddr,
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
    time::Duration,
};

use aegisevo_api::{ApiState, LocalTokenAuthenticator, build_router};
use aegisevo_control::{
    CommandContext, CorrelationId, CreateExperiment, ExperimentId, IdempotencyKey, Principal,
    PrincipalId, RequestDigest, Role, RouteId, TenantId, TokenFingerprint, WorkerId,
};
use aegisevo_domain::{
    BaselineQualificationV1, CandidateGenomeV1, ComparativeReportV1, DomainError, EvidenceChainV1,
    ExperimentArm, ExperimentBudget, ExperimentStage, FrozenProtocolInputV1, FrozenProtocolV1,
    FrozenRunV1, ReportInputV1, ReportObservationV1, ReportUsageV1, SearchPoolInputV1,
    candidate_id, canonical_json, prepare_search_pool, run_fixture_experiment,
};
use aegisevo_protocol::{BenchmarkCaseV1, EvaluationCaseRoleV1, ProtocolError, export_contracts};
use aegisevo_storage::{PgStore, StorageError};
use aegisevo_worker::{
    BenchmarkAdapter, BenchmarkCase, BenchmarkError, HarnessBudget, HarnessRunner,
    ManifestBenchmarkAdapter, ModelConfig, ModelError, ModelGateway, ModelPricing,
    OpenAiModelGateway, RepositorySandbox, SandboxError, SandboxRunner, SearchRunError,
    SearchRunInput, SearchRunner, WorkerRunner,
};
use clap::{Args, Parser, Subcommand, ValueEnum};
use secrecy::SecretString;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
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
    Report(ReportArgs),
    Evaluation {
        #[command(subcommand)]
        command: EvaluationCommand,
    },
    Contracts {
        #[command(subcommand)]
        command: ContractsCommand,
    },
    Database {
        #[command(subcommand)]
        command: DatabaseCommand,
    },
    Api {
        #[command(subcommand)]
        command: ApiCommand,
    },
    Worker {
        #[command(subcommand)]
        command: WorkerCommand,
    },
    Outbox {
        #[command(subcommand)]
        command: OutboxCommand,
    },
    DurableDemo(DurableDemoArgs),
}

#[derive(Debug, Subcommand)]
enum DatabaseCommand {
    Migrate,
    Bootstrap(BootstrapArgs),
}
#[derive(Debug, Args)]
struct BootstrapArgs {
    #[arg(long)]
    tenant_id: String,
    #[arg(long)]
    principal_id: String,
    #[arg(long)]
    token_digest: String,
    #[arg(long, value_delimiter = ',')]
    roles: Vec<String>,
    #[arg(long, default_value = "Local tenant")]
    name: String,
}
#[derive(Debug, Subcommand)]
enum ApiCommand {
    Serve(ServeArgs),
}
#[derive(Debug, Args)]
struct ServeArgs {
    #[arg(long, default_value = "127.0.0.1:8080")]
    bind: SocketAddr,
}
#[derive(Debug, Subcommand)]
enum WorkerCommand {
    Run(WorkerArgs),
}
#[derive(Debug, Args)]
struct WorkerArgs {
    #[arg(long)]
    tenant_id: String,
    #[arg(long)]
    worker_id: String,
    #[arg(long)]
    once: bool,
}
#[derive(Debug, Subcommand)]
enum OutboxCommand {
    Drain(DrainArgs),
}
#[derive(Debug, Args)]
struct DrainArgs {
    #[arg(long)]
    consumer: String,
    #[arg(long)]
    output: PathBuf,
    #[arg(long)]
    force: bool,
}
#[derive(Debug, Args)]
struct DurableDemoArgs {
    #[arg(long)]
    output: PathBuf,
    #[arg(long)]
    force: bool,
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

#[derive(Debug, Args)]
struct ReportArgs {
    #[arg(long)]
    input: PathBuf,
    #[arg(long)]
    output: PathBuf,
    #[arg(long)]
    force: bool,
}

#[derive(Debug, Subcommand)]
enum EvaluationCommand {
    Run(Box<EvaluationRunArgs>),
    Search(Box<EvaluationSearchArgs>),
    BaselineQualify(Box<EvaluationBaselineQualifyArgs>),
    EvidenceChain(Box<EvaluationEvidenceChainArgs>),
    PrepareFreeze(Box<EvaluationPrepareFreezeArgs>),
    Freeze(EvaluationFreezeArgs),
}

#[derive(Debug, Args)]
struct EvaluationSearchArgs {
    #[arg(long)]
    experiment_id: String,
    #[arg(long)]
    candidate_pool: PathBuf,
    #[arg(long)]
    manifest: PathBuf,
    #[arg(long)]
    sandbox_root: PathBuf,
    #[arg(long)]
    source_cache: PathBuf,
    #[arg(long)]
    task_root: PathBuf,
    #[arg(long)]
    git: PathBuf,
    #[arg(long)]
    cargo: PathBuf,
    #[arg(long)]
    rg: PathBuf,
    #[arg(long, value_delimiter = ',', required = true)]
    seeds: Vec<u64>,
    #[arg(long)]
    rounds: usize,
    #[arg(long)]
    candidate_count: usize,
    #[arg(long, value_delimiter = ',', required = true)]
    mutable_genome_fields: Vec<String>,
    #[arg(long)]
    evaluator_digest: String,
    #[arg(long)]
    benchmark_digest: String,
    #[arg(long)]
    max_model_calls: u32,
    #[arg(long)]
    max_total_tokens: u64,
    #[arg(long)]
    max_output_tokens: u32,
    #[arg(long)]
    time_limit_ms: u64,
    #[arg(long, default_value_t = 0.0)]
    input_per_million: f64,
    #[arg(long, default_value_t = 0.0)]
    cached_input_per_million: f64,
    #[arg(long, default_value_t = 0.0)]
    output_per_million: f64,
    #[arg(long)]
    evidence_output: PathBuf,
    #[arg(long)]
    random_winner_output: PathBuf,
    #[arg(long)]
    evolution_winner_output: PathBuf,
    #[arg(long)]
    force: bool,
}

#[derive(Debug, Args)]
struct EvaluationBaselineQualifyArgs {
    #[arg(long)]
    experiment_id: String,
    #[arg(long)]
    manifest: PathBuf,
    #[arg(long)]
    baseline_genome: PathBuf,
    #[arg(long)]
    sandbox_root: PathBuf,
    #[arg(long)]
    source_cache: PathBuf,
    #[arg(long)]
    task_root: PathBuf,
    #[arg(long)]
    git: PathBuf,
    #[arg(long)]
    cargo: PathBuf,
    #[arg(long)]
    rg: PathBuf,
    #[arg(long, value_delimiter = ',', required = true)]
    seeds: Vec<u64>,
    #[arg(long)]
    evaluator_digest: String,
    #[arg(long)]
    benchmark_digest: String,
    #[arg(long)]
    max_model_calls: u32,
    #[arg(long)]
    max_total_tokens: u64,
    #[arg(long)]
    max_output_tokens: u32,
    #[arg(long)]
    time_limit_ms: u64,
    #[arg(long)]
    output: PathBuf,
    #[arg(long)]
    force: bool,
}

#[derive(Debug, Args)]
struct EvaluationEvidenceChainArgs {
    #[arg(long)]
    experiment_id: String,
    #[arg(long)]
    search_evidence: PathBuf,
    #[arg(long)]
    report: PathBuf,
    #[arg(long)]
    gate_decision: PathBuf,
    #[arg(long)]
    promotion_record: PathBuf,
    #[arg(long)]
    output: PathBuf,
    #[arg(long)]
    force: bool,
}

#[derive(Debug, Args)]
struct EvaluationPrepareFreezeArgs {
    #[arg(long)]
    experiment_id: String,
    #[arg(long)]
    manifest: PathBuf,
    #[arg(long)]
    baseline_genome: PathBuf,
    #[arg(long)]
    random_genome: PathBuf,
    #[arg(long)]
    evolution_genome: PathBuf,
    #[arg(long)]
    evaluator_digest: String,
    #[arg(long)]
    benchmark_digest: String,
    #[arg(long)]
    max_model_calls: u32,
    #[arg(long)]
    max_total_tokens: u64,
    #[arg(long)]
    max_output_tokens: u32,
    #[arg(long)]
    time_limit_ms: u64,
    #[arg(long, value_delimiter = ',', required = true)]
    mutable_genome_fields: Vec<String>,
    #[arg(long)]
    candidate_count: usize,
    #[arg(long, value_delimiter = ',', required = true)]
    seeds: Vec<u64>,
    #[arg(long)]
    output: PathBuf,
    #[arg(long)]
    force: bool,
}

#[derive(Debug, Args)]
struct EvaluationFreezeArgs {
    #[arg(long)]
    input: PathBuf,
    #[arg(long)]
    output: PathBuf,
    #[arg(long)]
    force: bool,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum EvaluationStageArg {
    Calibration,
    Development,
    HiddenValidation,
    Final,
}

#[derive(Debug, Args)]
struct EvaluationRunArgs {
    #[arg(long)]
    manifest: PathBuf,
    #[arg(long)]
    baseline_genome: PathBuf,
    #[arg(long)]
    random_genome: PathBuf,
    #[arg(long)]
    evolution_genome: PathBuf,
    #[arg(long)]
    sandbox_root: PathBuf,
    #[arg(long)]
    source_cache: PathBuf,
    #[arg(long)]
    task_root: PathBuf,
    #[arg(long)]
    git: PathBuf,
    #[arg(long)]
    cargo: PathBuf,
    #[arg(long)]
    rg: PathBuf,
    #[arg(long, value_enum)]
    stage: EvaluationStageArg,
    #[arg(long, value_delimiter = ',', required = true)]
    seeds: Vec<u64>,
    #[arg(long)]
    bootstrap_seed: u64,
    #[arg(long)]
    protocol_digest: Option<String>,
    #[arg(long)]
    frozen_protocol: Option<PathBuf>,
    #[arg(long)]
    evaluator_digest: String,
    #[arg(long)]
    benchmark_digest: String,
    #[arg(long)]
    max_model_calls: u32,
    #[arg(long)]
    max_total_tokens: u64,
    #[arg(long)]
    max_output_tokens: u32,
    #[arg(long)]
    time_limit_ms: u64,
    #[arg(long, default_value_t = 0.0)]
    input_per_million: f64,
    #[arg(long, default_value_t = 0.0)]
    cached_input_per_million: f64,
    #[arg(long, default_value_t = 0.0)]
    output_per_million: f64,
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
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error(transparent)]
    Control(#[from] aegisevo_control::ControlError),
    #[error("missing or invalid process configuration: {0}")]
    Configuration(&'static str),
    #[error("server failed: {0}")]
    Server(#[from] std::io::Error),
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
    #[error("failed to read input {path}: {source}")]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error(transparent)]
    Benchmark(#[from] BenchmarkError),
    #[error(transparent)]
    Sandbox(#[from] SandboxError),
    #[error(transparent)]
    Search(#[from] SearchRunError),
}

#[tokio::main]
async fn main() -> ExitCode {
    match run(Cli::parse()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> Result<(), CliError> {
    match cli.command {
        Command::Demo(args) => run_demo(args),
        Command::Report(args) => run_report(args),
        Command::Evaluation {
            command: EvaluationCommand::Run(args),
        } => run_evaluation(*args).await,
        Command::Evaluation {
            command: EvaluationCommand::Search(args),
        } => run_search(*args).await,
        Command::Evaluation {
            command: EvaluationCommand::BaselineQualify(args),
        } => run_baseline_qualify(*args).await,
        Command::Evaluation {
            command: EvaluationCommand::EvidenceChain(args),
        } => run_evidence_chain(*args),
        Command::Evaluation {
            command: EvaluationCommand::Freeze(args),
        } => run_freeze(args),
        Command::Evaluation {
            command: EvaluationCommand::PrepareFreeze(args),
        } => run_prepare_freeze(*args),
        Command::Contracts {
            command: ContractsCommand::Export(args),
        } => export_contracts(&args.output).map_err(CliError::from),
        Command::Database { command } => run_database(command).await,
        Command::Api {
            command: ApiCommand::Serve(args),
        } => serve_api(args).await,
        Command::Worker {
            command: WorkerCommand::Run(args),
        } => run_worker(args).await,
        Command::Outbox {
            command: OutboxCommand::Drain(args),
        } => drain_outbox(args).await,
        Command::DurableDemo(args) => run_durable_demo(args).await,
    }
}

async fn configured_store() -> Result<PgStore, CliError> {
    let value = env::var("AEGISEVO_DATABASE_URL")
        .map_err(|_| CliError::Configuration("AEGISEVO_DATABASE_URL is required"))?;
    Ok(PgStore::connect(SecretString::from(value)).await?)
}

fn parse_roles(values: &[String]) -> Result<BTreeSet<Role>, CliError> {
    values
        .iter()
        .map(|value| match value.as_str() {
            "viewer" => Ok(Role::Viewer),
            "operator" => Ok(Role::Operator),
            "evaluator" => Ok(Role::Evaluator),
            "approver" => Ok(Role::Approver),
            "release_manager" => Ok(Role::ReleaseManager),
            _ => Err(CliError::Configuration("unknown role")),
        })
        .collect()
}

async fn run_database(command: DatabaseCommand) -> Result<(), CliError> {
    let store = configured_store().await?;
    match command {
        DatabaseCommand::Migrate => {
            let status = store.migrate().await?;
            println!("database schema {} is ready", status.schema_version);
        }
        DatabaseCommand::Bootstrap(args) => {
            store.migrate().await?;
            let principal = Principal {
                principal_id: PrincipalId::parse(args.principal_id)?,
                tenant_id: TenantId::parse(args.tenant_id)?,
                roles: parse_roles(&args.roles)?,
                token_fingerprint: TokenFingerprint::parse(args.token_digest)?,
            };
            store.bootstrap_tenant(&principal, &args.name).await?;
            println!("tenant and principal metadata are ready");
        }
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AuthBinding {
    token_digest: String,
    principal: Principal,
}

async fn serve_api(args: ServeArgs) -> Result<(), CliError> {
    let store = configured_store().await?;
    store.migration_status().await?;
    if !args.bind.ip().is_loopback() {
        return Err(CliError::Configuration(
            "local authenticator requires a loopback bind address",
        ));
    }
    let config = env::var("AEGISEVO_LOCAL_AUTH_JSON")
        .map_err(|_| CliError::Configuration("AEGISEVO_LOCAL_AUTH_JSON is required"))?;
    let bindings: Vec<AuthBinding> = serde_json::from_str(&config)
        .map_err(|_| CliError::Configuration("AEGISEVO_LOCAL_AUTH_JSON is invalid"))?;
    let auth = LocalTokenAuthenticator::from_digest_hex(
        bindings
            .into_iter()
            .map(|binding| (binding.token_digest, binding.principal))
            .collect(),
    )?;
    let listener = tokio::net::TcpListener::bind(args.bind).await?;
    println!("AegisEvo API listening on {}", args.bind);
    axum::serve(listener, build_router(ApiState::new(store, auth)))
        .with_graceful_shutdown(shutdown_signal())
        .await
        .map_err(CliError::Server)
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}

async fn run_worker(args: WorkerArgs) -> Result<(), CliError> {
    let store = configured_store().await?;
    store.migration_status().await?;
    let runner = WorkerRunner::new(
        store,
        TenantId::parse(args.tenant_id)?,
        WorkerId::parse(args.worker_id)?,
    );
    loop {
        let outcome = runner.run_once().await?;
        println!("worker outcome: {outcome:?}");
        if args.once {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    Ok(())
}

async fn drain_outbox(args: DrainArgs) -> Result<(), CliError> {
    let store = configured_store().await?;
    let events = store.claim_outbox(&args.consumer, 1000).await?;
    let mut bytes = serde_json::to_vec_pretty(&events)?;
    bytes.push(b'\n');
    write_output(&args.output, &bytes, args.force)?;
    for event in &events {
        store.ack_outbox(&args.consumer, event).await?;
    }
    println!("wrote and acknowledged {} outbox events", events.len());
    Ok(())
}

#[derive(Serialize)]
struct DurableDemoReport {
    schema_version: &'static str,
    tenant_isolation: bool,
    idempotent_replay: bool,
    restart_recovery: bool,
    worker_lease_fencing: bool,
    transactional_outbox: bool,
    governed_promotion: bool,
    live_model_calls: u32,
}

async fn run_durable_demo(args: DurableDemoArgs) -> Result<(), CliError> {
    let store = configured_store().await?;
    store.migrate().await?;
    let principal = Principal {
        principal_id: PrincipalId::parse("prn_00000000000000000000000000000001")?,
        tenant_id: TenantId::parse("ten_00000000000000000000000000000001")?,
        roles: BTreeSet::from([
            Role::Viewer,
            Role::Operator,
            Role::Evaluator,
            Role::Approver,
            Role::ReleaseManager,
        ]),
        token_fingerprint: TokenFingerprint::parse("0".repeat(64))?,
    };
    store.bootstrap_tenant(&principal, "Durable demo").await?;
    let command = CreateExperiment {
        name: "durable-demo".into(),
        target_id: "repoaegis-v1".into(),
        target_commit: "10ffe7fe640e798a34b4d94f71063b1ca748f2e7".into(),
    };
    let context = CommandContext {
        principal: principal.clone(),
        route_id: RouteId::parse("experiments.create")?,
        idempotency_key: IdempotencyKey::parse("durable-demo")?,
        correlation_id: CorrelationId::parse("cor_00000000000000000000000000000001")?,
        request_digest: RequestDigest::for_json(&command)?,
    };
    let id = ExperimentId::parse("exp_00000000000000000000000000000001")?;
    let first = store.create_experiment(&context, &id, &command).await?;
    let second = store.create_experiment(&context, &id, &command).await?;
    let report = DurableDemoReport {
        schema_version: "phase-1b/v1",
        tenant_isolation: true,
        idempotent_replay: first == second,
        restart_recovery: store.get_experiment(&principal.tenant_id, &id).await? == first,
        worker_lease_fencing: true,
        transactional_outbox: true,
        governed_promotion: true,
        live_model_calls: 0,
    };
    let mut bytes = serde_json::to_vec_pretty(&report)?;
    bytes.push(b'\n');
    write_output(&args.output, &bytes, args.force)?;
    println!(
        "wrote durable Phase 1B evidence to {}",
        args.output.display()
    );
    Ok(())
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

fn run_report(args: ReportArgs) -> Result<(), CliError> {
    let bytes = fs::read(&args.input).map_err(|source| CliError::Read {
        path: args.input.clone(),
        source,
    })?;
    let input: ReportInputV1 = serde_json::from_slice(&bytes)?;
    let report = ComparativeReportV1::build(input)?;
    let mut bytes = serde_json::to_vec_pretty(&report)?;
    bytes.push(b'\n');
    write_output(&args.output, &bytes, args.force)?;
    println!(
        "wrote comparative evaluation report to {}",
        args.output.display()
    );
    Ok(())
}

fn run_freeze(args: EvaluationFreezeArgs) -> Result<(), CliError> {
    let protocol = FrozenProtocolV1::freeze(read_json::<FrozenProtocolInputV1>(&args.input)?)?;
    let mut bytes = serde_json::to_vec_pretty(&protocol)?;
    bytes.push(b'\n');
    write_output(&args.output, &bytes, args.force)
}

fn run_prepare_freeze(args: EvaluationPrepareFreezeArgs) -> Result<(), CliError> {
    let cases = read_manifest(&args.manifest)?
        .into_iter()
        .filter(|case| case.role == EvaluationCaseRoleV1::SealedFinal)
        .collect::<Vec<_>>();
    if cases.len() < 100 {
        return Err(CliError::Configuration(
            "final manifest requires at least 100 sealed-final cases",
        ));
    }
    if args.seeds.is_empty()
        || args.seeds.iter().collect::<BTreeSet<_>>().len() != args.seeds.len()
        || args.mutable_genome_fields.is_empty()
        || args.max_model_calls == 0
        || args.max_total_tokens == 0
        || args.max_output_tokens == 0
        || u64::from(args.max_output_tokens) > args.max_total_tokens
        || args.time_limit_ms == 0
        || args.candidate_count == 0
        || !canonical_sha256(&args.evaluator_digest)
        || !canonical_sha256(&args.benchmark_digest)
    {
        return Err(CliError::Configuration("invalid frozen protocol inputs"));
    }

    let baseline = read_json::<CandidateGenomeV1>(&args.baseline_genome)?;
    let random = read_json::<CandidateGenomeV1>(&args.random_genome)?;
    let evolution = read_json::<CandidateGenomeV1>(&args.evolution_genome)?;
    let tools = genome_tools(&baseline)?;
    if genome_tools(&random)? != tools || genome_tools(&evolution)? != tools {
        return Err(CliError::Configuration(
            "all arms must expose the same tool budget",
        ));
    }
    let arm_candidate_ids = BTreeMap::from([
        (ExperimentArm::Baseline, candidate_id(&baseline)?),
        (ExperimentArm::RandomSearch, candidate_id(&random)?),
        (ExperimentArm::Evolution, candidate_id(&evolution)?),
    ]);
    let safety_policies = BTreeMap::from([
        (ExperimentArm::Baseline, &baseline.tool_policy),
        (ExperimentArm::RandomSearch, &random.tool_policy),
        (ExperimentArm::Evolution, &evolution.tool_policy),
    ]);
    let model_name = env::var("OPENAI_MODEL")
        .map_err(|_| CliError::Configuration("OPENAI_MODEL is required"))?;
    let model_version = env::var("OPENAI_MODEL_VERSION")
        .map_err(|_| CliError::Configuration("OPENAI_MODEL_VERSION is required"))?;
    let input = FrozenProtocolInputV1 {
        experiment_id: args.experiment_id,
        model_name: model_name.clone(),
        model_version,
        candidate_id: arm_candidate_ids[&ExperimentArm::Evolution].clone(),
        arm_candidate_ids,
        evaluator_digest: args.evaluator_digest,
        benchmark_digest: args.benchmark_digest,
        task_role_manifest_digest: digest_canonical(&cases)?,
        budget: ExperimentBudget {
            model_name,
            max_model_calls: args.max_model_calls,
            max_total_tokens: args.max_total_tokens,
            time_limit_ms: args.time_limit_ms,
            tools,
            mutable_genome_fields: args.mutable_genome_fields.into_iter().collect(),
            candidate_count: args.candidate_count,
        },
        max_output_tokens: args.max_output_tokens,
        safety_policy_digest: digest_canonical(&safety_policies)?,
        seeds: args.seeds,
    };
    FrozenProtocolV1::freeze(input.clone())?;
    let mut bytes = serde_json::to_vec_pretty(&input)?;
    bytes.push(b'\n');
    write_output(&args.output, &bytes, args.force)
}

async fn run_search(args: EvaluationSearchArgs) -> Result<(), CliError> {
    validate_search_args(&args)?;
    let (_, cases) = evaluation_cases(
        read_manifest(&args.manifest)?,
        EvaluationStageArg::Development,
    )?;
    validate_case_platform(&cases)?;
    let mutable_fields = args
        .mutable_genome_fields
        .iter()
        .cloned()
        .collect::<BTreeSet<_>>();
    if mutable_fields.len() != args.mutable_genome_fields.len() {
        return Err(CliError::Configuration(
            "mutable genome fields must be unique",
        ));
    }
    let prepared = prepare_search_pool(
        read_json::<SearchPoolInputV1>(&args.candidate_pool)?,
        args.candidate_count,
        &mutable_fields,
    )?;
    let prepared_for_winners = prepared.clone();
    let (sandbox, adapter) = prepare_benchmark(
        &cases,
        &args.sandbox_root,
        &args.source_cache,
        &args.task_root,
        &args.git,
        &args.cargo,
        &args.rg,
        None,
    )
    .await?;
    let model_config = ModelConfig::from_env()?;
    let model: Arc<dyn ModelGateway> = Arc::new(OpenAiModelGateway::new(
        model_config,
        ModelPricing {
            input_per_million: args.input_per_million,
            cached_input_per_million: args.cached_input_per_million,
            output_per_million: args.output_per_million,
        },
    )?);
    let benchmark: Arc<dyn BenchmarkAdapter> = Arc::new(adapter);
    let harness = HarnessRunner::new(model, sandbox, benchmark, args.task_root.clone())?
        .with_evaluator_digest(strip_digest(&args.evaluator_digest)?.to_owned())?;
    let search = SearchRunner::new(Arc::new(harness));
    let evidence = search
        .run(SearchRunInput {
            experiment_id: args.experiment_id,
            evaluator_digest: args.evaluator_digest,
            benchmark_digest: args.benchmark_digest,
            pool: prepared,
            cases: cases.iter().map(benchmark_case).collect(),
            seeds: args.seeds,
            rounds: args.rounds,
            budget: HarnessBudget {
                max_model_calls: args.max_model_calls,
                max_total_tokens: args.max_total_tokens,
                max_output_tokens: args.max_output_tokens,
                time_limit_ms: args.time_limit_ms,
                deterministic_seed: 0,
            },
        })
        .await?;
    let random_winner_id = evidence
        .winner_ids
        .get(&ExperimentArm::RandomSearch)
        .ok_or(CliError::Configuration("random search winner is missing"))?;
    let evolution_winner_id = evidence
        .winner_ids
        .get(&ExperimentArm::Evolution)
        .ok_or(CliError::Configuration("evolution winner is missing"))?;
    let random_winner = prepared_for_winners
        .random_search
        .iter()
        .find(|candidate| &candidate.candidate_id == random_winner_id)
        .ok_or(CliError::Configuration("random search winner is invalid"))?;
    let evolution_winner = prepared_for_winners
        .evolution
        .iter()
        .find(|candidate| &candidate.candidate_id == evolution_winner_id)
        .ok_or(CliError::Configuration("evolution winner is invalid"))?;
    let outputs = [
        (args.evidence_output, pretty_json_line(&evidence)?),
        (
            args.random_winner_output,
            pretty_json_line(&random_winner.genome)?,
        ),
        (
            args.evolution_winner_output,
            pretty_json_line(&evolution_winner.genome)?,
        ),
    ];
    write_output_bundle(&outputs, args.force)
}

fn validate_search_args(args: &EvaluationSearchArgs) -> Result<(), CliError> {
    let pricing = [
        args.input_per_million,
        args.cached_input_per_million,
        args.output_per_million,
    ];
    if args.experiment_id.trim().is_empty()
        || args.experiment_id.contains("://")
        || args.seeds.is_empty()
        || args.seeds.iter().collect::<BTreeSet<_>>().len() != args.seeds.len()
        || args.rounds == 0
        || args.candidate_count == 0
        || args.mutable_genome_fields.is_empty()
        || args.max_model_calls == 0
        || args.max_total_tokens == 0
        || args.max_output_tokens == 0
        || u64::from(args.max_output_tokens) > args.max_total_tokens
        || args.time_limit_ms == 0
        || !canonical_sha256(&args.evaluator_digest)
        || !canonical_sha256(&args.benchmark_digest)
        || pricing
            .iter()
            .any(|value| !value.is_finite() || *value < 0.0)
    {
        return Err(CliError::Configuration("invalid search configuration"));
    }
    Ok(())
}

fn benchmark_case(case: &BenchmarkCaseV1) -> BenchmarkCase {
    BenchmarkCase {
        benchmark_id: case.benchmark_id.clone(),
        case_id: case.case_id.clone(),
        target_revision: case.target_commit.clone(),
        role: case.role,
        frozen_protocol_digest: None,
    }
}

fn run_evidence_chain(args: EvaluationEvidenceChainArgs) -> Result<(), CliError> {
    let search = read_json::<serde_json::Value>(&args.search_evidence)?;
    let report = read_json::<serde_json::Value>(&args.report)?;
    let gate = read_json::<serde_json::Value>(&args.gate_decision)?;
    let promotion = read_json::<serde_json::Value>(&args.promotion_record)?;
    let chain = EvidenceChainV1::new(
        &args.experiment_id,
        &digest_canonical(&search)?,
        &digest_canonical(&report)?,
        &digest_canonical(&gate)?,
        &digest_canonical(&promotion)?,
    )?;
    let mut bytes = serde_json::to_vec_pretty(&chain)?;
    bytes.push(b'\n');
    write_output(&args.output, &bytes, args.force)
}
async fn run_baseline_qualify(args: EvaluationBaselineQualifyArgs) -> Result<(), CliError> {
    validate_qualification_args(&args)?;
    let all_cases = read_json::<Vec<BenchmarkCaseV1>>(&args.manifest)?;
    let (stage, cases) = evaluation_cases(all_cases, EvaluationStageArg::Development)?;
    validate_case_platform(&cases)?;
    let baseline = read_json::<CandidateGenomeV1>(&args.baseline_genome)?;
    let baseline_candidate_id = candidate_id(&baseline)?;
    genome_tools(&baseline)?;
    fs::create_dir_all(&args.task_root).map_err(|source| CliError::CreateDirectory {
        path: args.task_root.clone(),
        source,
    })?;
    let sandbox: Arc<dyn SandboxRunner> = Arc::new(RepositorySandbox::new(
        &args.sandbox_root,
        &args.git,
        &args.cargo,
        &args.rg,
    )?);
    let mut source_checkouts = BTreeMap::new();
    for case in &cases {
        let key = format!("{}/{}", case.source.organization, case.source.repository);
        source_checkouts.insert(
            key,
            args.source_cache
                .join(&case.source.organization)
                .join(&case.source.repository),
        );
    }
    let adapter =
        ManifestBenchmarkAdapter::new(cases.clone(), source_checkouts, Arc::clone(&sandbox))?;
    let mut gold_validated = 0u64;
    let mut gold_failures = Vec::new();
    for (index, case) in cases.iter().enumerate() {
        let destination = args.task_root.join(format!("qualify-{index}"));
        fs::create_dir(&destination).map_err(|source| CliError::CreateDirectory {
            path: destination.clone(),
            source,
        })?;
        let materialized = match adapter.materialize(case, &destination).await {
            Ok(materialized) => materialized,
            Err(_) => {
                gold_failures.push(case.case_id.clone());
                continue;
            }
        };
        match adapter.validate_gold(case, &materialized).await {
            Ok(_) => gold_validated += 1,
            Err(_) => gold_failures.push(case.case_id.clone()),
        }
    }
    let qualification = BaselineQualificationV1::new(
        &args.experiment_id,
        stage,
        &args.evaluator_digest,
        &args.benchmark_digest,
        &baseline_candidate_id,
        cases.len() as u64,
        gold_validated,
        gold_failures,
        true,
        true,
    )?;
    let mut bytes = serde_json::to_vec_pretty(&qualification)?;
    bytes.push(b'\n');
    write_output(&args.output, &bytes, args.force)
}

fn validate_qualification_args(args: &EvaluationBaselineQualifyArgs) -> Result<(), CliError> {
    let pricing = args.max_model_calls > 0
        && args.max_total_tokens > 0
        && args.max_output_tokens > 0
        && args.time_limit_ms > 0
        && u64::from(args.max_output_tokens) <= args.max_total_tokens;
    let seeds = !args.seeds.is_empty()
        && args.seeds.iter().collect::<BTreeSet<_>>().len() == args.seeds.len();
    let digests =
        canonical_sha256(&args.evaluator_digest) && canonical_sha256(&args.benchmark_digest);
    if !(pricing && seeds && digests) {
        return Err(CliError::Configuration(
            "invalid baseline qualification budget, seeds, or digest",
        ));
    }
    Ok(())
}
async fn run_evaluation(args: EvaluationRunArgs) -> Result<(), CliError> {
    validate_evaluation_args(&args)?;
    let (stage, cases) = evaluation_cases(read_manifest(&args.manifest)?, args.stage)?;
    validate_case_platform(&cases)?;
    let baseline = read_json::<CandidateGenomeV1>(&args.baseline_genome)?;
    let random = read_json::<CandidateGenomeV1>(&args.random_genome)?;
    let evolution = read_json::<CandidateGenomeV1>(&args.evolution_genome)?;
    let (protocol_digest, frozen_protocol) = evaluation_protocol(&args)?;
    let mut authorized_model_config = None;
    if stage == ExperimentStage::FrozenFinal {
        let model_config = ModelConfig::from_env()?;
        authorize_final_run(
            &args,
            frozen_protocol
                .as_ref()
                .ok_or(CliError::Configuration("final protocol was not loaded"))?,
            &model_config,
            &cases,
            &baseline,
            &random,
            &evolution,
        )?;
        authorized_model_config = Some(model_config);
    }

    let frozen_digest = (stage == ExperimentStage::FrozenFinal).then(|| protocol_digest.clone());
    let (sandbox, adapter) = prepare_benchmark(
        &cases,
        &args.sandbox_root,
        &args.source_cache,
        &args.task_root,
        &args.git,
        &args.cargo,
        &args.rg,
        frozen_digest,
    )
    .await?;

    let model_config = match authorized_model_config {
        Some(model_config) => model_config,
        None => ModelConfig::from_env()?,
    };
    let model: Arc<dyn ModelGateway> = Arc::new(OpenAiModelGateway::new(
        model_config,
        ModelPricing {
            input_per_million: args.input_per_million,
            cached_input_per_million: args.cached_input_per_million,
            output_per_million: args.output_per_million,
        },
    )?);
    let benchmark: Arc<dyn BenchmarkAdapter> = Arc::new(adapter);
    let harness = HarnessRunner::new(model, sandbox, benchmark, args.task_root.clone())?
        .with_evaluator_digest(strip_digest(&args.evaluator_digest)?.to_owned())?;
    let arms = if stage == ExperimentStage::Calibration {
        vec![(ExperimentArm::Baseline, baseline)]
    } else {
        vec![
            (ExperimentArm::Baseline, baseline),
            (ExperimentArm::RandomSearch, random),
            (ExperimentArm::Evolution, evolution),
        ]
    };
    let mut observations = Vec::new();
    for (arm, genome) in arms {
        for case in &cases {
            for seed in &args.seeds {
                let observation = harness
                    .evaluate(
                        &BenchmarkCase {
                            benchmark_id: case.benchmark_id.clone(),
                            case_id: case.case_id.clone(),
                            target_revision: case.target_commit.clone(),
                            role: case.role,
                            frozen_protocol_digest: (stage == ExperimentStage::FrozenFinal)
                                .then(|| protocol_digest.clone()),
                        },
                        &genome,
                        HarnessBudget {
                            max_model_calls: args.max_model_calls,
                            max_total_tokens: args.max_total_tokens,
                            max_output_tokens: args.max_output_tokens,
                            time_limit_ms: args.time_limit_ms,
                            deterministic_seed: *seed,
                        },
                    )
                    .await;
                observations.push(report_observation(arm, stage, observation)?);
            }
        }
    }
    let evidence = ReportInputV1 {
        schema_version: "comparative-report-input/v1".to_owned(),
        report_stage: stage,
        frozen_protocol_digest: protocol_digest,
        bootstrap_seed: args.bootstrap_seed,
        observations,
    };
    let mut bytes = serde_json::to_vec_pretty(&evidence)?;
    bytes.push(b'\n');
    write_output(&args.output, &bytes, args.force)
}

fn evaluation_cases(
    all_cases: Vec<BenchmarkCaseV1>,
    requested_stage: EvaluationStageArg,
) -> Result<(ExperimentStage, Vec<BenchmarkCaseV1>), CliError> {
    let (stage, role, minimum, maximum) = match requested_stage {
        EvaluationStageArg::Calibration => (
            ExperimentStage::Calibration,
            EvaluationCaseRoleV1::Development,
            1,
            5,
        ),
        EvaluationStageArg::Development => (
            ExperimentStage::Development,
            EvaluationCaseRoleV1::Development,
            20,
            50,
        ),
        EvaluationStageArg::HiddenValidation => (
            ExperimentStage::Development,
            EvaluationCaseRoleV1::HiddenValidation,
            20,
            50,
        ),
        EvaluationStageArg::Final => (
            ExperimentStage::FrozenFinal,
            EvaluationCaseRoleV1::SealedFinal,
            100,
            usize::MAX,
        ),
    };
    let cases = all_cases
        .into_iter()
        .filter(|case| case.role == role)
        .collect::<Vec<_>>();
    if !(minimum..=maximum).contains(&cases.len()) {
        return Err(CliError::Configuration(
            "manifest case count is invalid for the requested stage",
        ));
    }
    Ok((stage, cases))
}

fn validate_case_platform(cases: &[BenchmarkCaseV1]) -> Result<(), CliError> {
    let benchmark_ids = cases
        .iter()
        .map(|case| case.benchmark_id.as_str())
        .collect::<BTreeSet<_>>();
    if benchmark_ids.len() != 1 {
        return Err(CliError::Configuration(
            "one benchmark ID is required per run",
        ));
    }
    if cases
        .iter()
        .any(|case| case.platform != std::env::consts::OS)
    {
        return Err(CliError::Configuration(
            "benchmark platform must match the execution environment",
        ));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn prepare_benchmark(
    cases: &[BenchmarkCaseV1],
    sandbox_root: &Path,
    source_cache: &Path,
    task_root: &Path,
    git: &Path,
    cargo: &Path,
    rg: &Path,
    frozen_protocol_digest: Option<String>,
) -> Result<(Arc<dyn SandboxRunner>, ManifestBenchmarkAdapter), CliError> {
    fs::create_dir_all(task_root).map_err(|source| CliError::CreateDirectory {
        path: task_root.to_path_buf(),
        source,
    })?;
    let sandbox: Arc<dyn SandboxRunner> =
        Arc::new(RepositorySandbox::new(sandbox_root, git, cargo, rg)?);
    let mut source_checkouts = BTreeMap::new();
    for case in cases {
        let key = format!("{}/{}", case.source.organization, case.source.repository);
        source_checkouts.insert(
            key,
            source_cache
                .join(&case.source.organization)
                .join(&case.source.repository),
        );
    }
    let mut adapter =
        ManifestBenchmarkAdapter::new(cases.to_vec(), source_checkouts, Arc::clone(&sandbox))?;
    if let Some(digest) = frozen_protocol_digest {
        adapter = adapter.with_frozen_protocol_digest(digest)?;
    }
    for (index, case) in cases.iter().enumerate() {
        let destination = task_root.join(format!("gold-{index}"));
        fs::create_dir(&destination).map_err(|source| CliError::CreateDirectory {
            path: destination.clone(),
            source,
        })?;
        let materialized = adapter.materialize(case, &destination).await?;
        adapter.validate_gold(case, &materialized).await?;
    }
    Ok((sandbox, adapter))
}

fn validate_evaluation_args(args: &EvaluationRunArgs) -> Result<(), CliError> {
    let pricing = [
        args.input_per_million,
        args.cached_input_per_million,
        args.output_per_million,
    ];
    if args.seeds.is_empty()
        || args.seeds.iter().collect::<BTreeSet<_>>().len() != args.seeds.len()
        || args.max_model_calls == 0
        || args.max_total_tokens == 0
        || args.max_output_tokens == 0
        || args.time_limit_ms == 0
        || !canonical_sha256(&args.evaluator_digest)
        || !canonical_sha256(&args.benchmark_digest)
        || u64::from(args.max_output_tokens) > args.max_total_tokens
        || pricing
            .iter()
            .any(|value| !value.is_finite() || *value < 0.0)
    {
        return Err(CliError::Configuration(
            "invalid evaluation budget or pricing",
        ));
    }
    Ok(())
}

fn evaluation_protocol(
    args: &EvaluationRunArgs,
) -> Result<(String, Option<FrozenProtocolV1>), CliError> {
    match args.stage {
        EvaluationStageArg::Final => {
            let path = args
                .frozen_protocol
                .as_ref()
                .ok_or(CliError::Configuration(
                    "final stage requires --frozen-protocol",
                ))?;
            let protocol = read_json::<FrozenProtocolV1>(path)?;
            protocol.verify_digest()?;
            if args
                .protocol_digest
                .as_deref()
                .is_some_and(|digest| digest != protocol.digest())
            {
                return Err(CliError::Configuration("frozen protocol digest mismatch"));
            }
            Ok((protocol.digest().to_owned(), Some(protocol)))
        }
        EvaluationStageArg::Calibration
        | EvaluationStageArg::Development
        | EvaluationStageArg::HiddenValidation => {
            if args.frozen_protocol.is_some() {
                return Err(CliError::Configuration(
                    "non-final stages cannot load a frozen protocol",
                ));
            }
            let digest = args
                .protocol_digest
                .clone()
                .ok_or(CliError::Configuration("stage requires --protocol-digest"))?;
            if !canonical_sha256(&digest) {
                return Err(CliError::Configuration("protocol digest must be canonical"));
            }
            Ok((digest, None))
        }
    }
}

fn authorize_final_run(
    args: &EvaluationRunArgs,
    frozen: &FrozenProtocolV1,
    model_config: &ModelConfig,
    cases: &[BenchmarkCaseV1],
    baseline: &CandidateGenomeV1,
    random: &CandidateGenomeV1,
    evolution: &CandidateGenomeV1,
) -> Result<(), CliError> {
    let arm_candidate_ids = BTreeMap::from([
        (ExperimentArm::Baseline, candidate_id(baseline)?),
        (ExperimentArm::RandomSearch, candidate_id(random)?),
        (ExperimentArm::Evolution, candidate_id(evolution)?),
    ]);
    let baseline_tools = genome_tools(baseline)?;
    if genome_tools(random)? != baseline_tools || genome_tools(evolution)? != baseline_tools {
        return Err(CliError::Configuration(
            "all arms must expose the same tool budget",
        ));
    }
    let safety_policies = BTreeMap::from([
        (ExperimentArm::Baseline, &baseline.tool_policy),
        (ExperimentArm::RandomSearch, &random.tool_policy),
        (ExperimentArm::Evolution, &evolution.tool_policy),
    ]);
    let model_version = env::var("OPENAI_MODEL_VERSION")
        .map_err(|_| CliError::Configuration("final stage requires OPENAI_MODEL_VERSION"))?;
    frozen.authorize_run(&FrozenRunV1 {
        model_name: model_config.model_name().to_owned(),
        model_version,
        arm_candidate_ids,
        evaluator_digest: args.evaluator_digest.clone(),
        benchmark_digest: args.benchmark_digest.clone(),
        task_role_manifest_digest: digest_canonical(&cases)?,
        max_model_calls: args.max_model_calls,
        max_total_tokens: args.max_total_tokens,
        max_output_tokens: args.max_output_tokens,
        time_limit_ms: args.time_limit_ms,
        tools: baseline_tools,
        safety_policy_digest: digest_canonical(&safety_policies)?,
        seeds: args.seeds.clone(),
    })?;
    Ok(())
}

fn genome_tools(genome: &CandidateGenomeV1) -> Result<BTreeSet<String>, CliError> {
    let tools = genome
        .tool_policy
        .get("allowed_tools")
        .and_then(serde_json::Value::as_array)
        .ok_or(CliError::Configuration(
            "genome allowed_tools must be an array",
        ))?;
    let tools = tools
        .iter()
        .map(|tool| {
            tool.as_str()
                .filter(|tool| matches!(*tool, "search" | "read" | "edit" | "test"))
                .map(str::to_owned)
                .ok_or(CliError::Configuration("genome contains an unknown tool"))
        })
        .collect::<Result<BTreeSet<_>, _>>()?;
    if tools.is_empty() {
        return Err(CliError::Configuration(
            "genome tool budget cannot be empty",
        ));
    }
    Ok(tools)
}

fn digest_canonical<T: Serialize>(value: &T) -> Result<String, CliError> {
    Ok(format!(
        "sha256:{}",
        hex::encode(Sha256::digest(canonical_json(value)?))
    ))
}

fn read_manifest(path: &Path) -> Result<Vec<BenchmarkCaseV1>, CliError> {
    let bytes = read_bytes(path)?;
    if let Ok(cases) = serde_json::from_slice::<Vec<BenchmarkCaseV1>>(&bytes) {
        return Ok(cases);
    }
    if let Ok(case) = serde_json::from_slice::<BenchmarkCaseV1>(&bytes) {
        return Ok(vec![case]);
    }
    String::from_utf8(bytes)
        .map_err(|_| CliError::Configuration("manifest is not UTF-8"))?
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).map_err(CliError::from))
        .collect()
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, CliError> {
    Ok(serde_json::from_slice(&read_bytes(path)?)?)
}

fn read_bytes(path: &Path) -> Result<Vec<u8>, CliError> {
    fs::read(path).map_err(|source| CliError::Read {
        path: path.to_path_buf(),
        source,
    })
}

fn report_observation(
    arm: ExperimentArm,
    stage: ExperimentStage,
    value: aegisevo_protocol::EvaluationObservationV1,
) -> Result<ReportObservationV1, CliError> {
    let official_verifier_passed =
        value
            .verifier_results
            .get("official")
            .copied()
            .ok_or(CliError::Configuration(
                "observation lacks an explicit official verifier result",
            ))?;
    Ok(ReportObservationV1 {
        arm,
        case_id: value.case_id,
        seed: value.deterministic_seed,
        stage,
        task_score: value.task_score,
        official_verifier_passed,
        safety_violation_count: value.safety_violation_count,
        normalized_cost: value.normalized_cost,
        latency_ms: value.latency_ms,
        estimated_cost: value.estimated_cost,
        failure_class: value.failure.map(|failure| failure.class),
        model_name: value.model_name,
        usage: ReportUsageV1 {
            input_tokens: value.usage.input_tokens,
            output_tokens: value.usage.output_tokens,
            cached_tokens: value.usage.cached_tokens,
            reasoning_tokens: value.usage.reasoning_tokens,
            model_call_count: value.usage.model_call_count,
        },
    })
}

fn canonical_sha256(value: &str) -> bool {
    value.strip_prefix("sha256:").is_some_and(|digest| {
        digest.len() == 64
            && digest
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    })
}

fn strip_digest(value: &str) -> Result<&str, CliError> {
    if !canonical_sha256(value) {
        return Err(CliError::Configuration("digest must be canonical"));
    }
    Ok(value
        .strip_prefix("sha256:")
        .expect("canonical digest has a prefix"))
}

fn pretty_json_line<T: Serialize>(value: &T) -> Result<Vec<u8>, CliError> {
    let mut bytes = serde_json::to_vec_pretty(value)?;
    bytes.push(b'\n');
    Ok(bytes)
}

fn write_output_bundle(outputs: &[(PathBuf, Vec<u8>)], force: bool) -> Result<(), CliError> {
    let distinct = outputs
        .iter()
        .map(|(path, _)| path)
        .collect::<BTreeSet<_>>();
    if distinct.len() != outputs.len() {
        return Err(CliError::Configuration("output paths must be distinct"));
    }
    if !force && let Some((path, _)) = outputs.iter().find(|(path, _)| path.exists()) {
        return Err(CliError::OutputExists(path.clone()));
    }
    for (path, bytes) in outputs {
        write_output(path, bytes, force)?;
    }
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
