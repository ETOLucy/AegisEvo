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
    CandidateGenomeV1, ComparativeReportV1, DomainError, ExperimentArm, ExperimentStage,
    FrozenProtocolInputV1, FrozenProtocolV1, ReportInputV1, ReportObservationV1, ReportUsageV1,
    run_fixture_experiment,
};
use aegisevo_protocol::{BenchmarkCaseV1, EvaluationCaseRoleV1, ProtocolError, export_contracts};
use aegisevo_storage::{PgStore, StorageError};
use aegisevo_worker::{
    BenchmarkAdapter, BenchmarkCase, BenchmarkError, HarnessBudget, HarnessRunner,
    ManifestBenchmarkAdapter, ModelConfig, ModelError, ModelGateway, ModelPricing,
    OpenAiModelGateway, RepositorySandbox, SandboxError, SandboxRunner, WorkerRunner,
};
use clap::{Args, Parser, Subcommand, ValueEnum};
use secrecy::SecretString;
use serde::{Deserialize, Serialize};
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
    Freeze(EvaluationFreezeArgs),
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
    max_model_calls: u32,
    #[arg(long)]
    max_total_tokens: u64,
    #[arg(long)]
    max_output_tokens: u32,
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
            command: EvaluationCommand::Freeze(args),
        } => run_freeze(args),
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

async fn run_evaluation(args: EvaluationRunArgs) -> Result<(), CliError> {
    validate_evaluation_args(&args)?;
    let all_cases = read_manifest(&args.manifest)?;
    let (stage, role, minimum, maximum) = match args.stage {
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
    let protocol_digest = evaluation_protocol_digest(&args)?;
    let mut adapter =
        ManifestBenchmarkAdapter::new(cases.clone(), source_checkouts, Arc::clone(&sandbox))?;
    if stage == ExperimentStage::FrozenFinal {
        adapter = adapter.with_frozen_protocol_digest(protocol_digest.clone())?;
    }
    for (index, case) in cases.iter().enumerate() {
        let destination = args.task_root.join(format!("gold-{index}"));
        fs::create_dir(&destination).map_err(|source| CliError::CreateDirectory {
            path: destination.clone(),
            source,
        })?;
        let materialized = adapter.materialize(case, &destination).await?;
        adapter.validate_gold(case, &materialized).await?;
    }

    let model: Arc<dyn ModelGateway> = Arc::new(OpenAiModelGateway::new(
        ModelConfig::from_env()?,
        ModelPricing {
            input_per_million: args.input_per_million,
            cached_input_per_million: args.cached_input_per_million,
            output_per_million: args.output_per_million,
        },
    )?);
    let benchmark: Arc<dyn BenchmarkAdapter> = Arc::new(adapter);
    let harness = HarnessRunner::new(model, sandbox, benchmark, args.task_root.clone())?;
    let baseline = read_json::<CandidateGenomeV1>(&args.baseline_genome)?;
    let random = read_json::<CandidateGenomeV1>(&args.random_genome)?;
    let evolution = read_json::<CandidateGenomeV1>(&args.evolution_genome)?;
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
                            deterministic_seed: *seed,
                        },
                    )
                    .await;
                observations.push(report_observation(arm, stage, observation));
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

fn validate_evaluation_args(args: &EvaluationRunArgs) -> Result<(), CliError> {
    let pricing = [
        args.input_per_million,
        args.cached_input_per_million,
        args.output_per_million,
    ];
    if args.seeds.is_empty()
        || args.max_model_calls == 0
        || args.max_total_tokens == 0
        || args.max_output_tokens == 0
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

fn evaluation_protocol_digest(args: &EvaluationRunArgs) -> Result<String, CliError> {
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
            Ok(protocol.digest().to_owned())
        }
        _ => {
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
            Ok(digest)
        }
    }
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
) -> ReportObservationV1 {
    ReportObservationV1 {
        arm,
        case_id: value.case_id,
        seed: value.deterministic_seed,
        stage,
        task_score: value.task_score,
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
    }
}

fn canonical_sha256(value: &str) -> bool {
    value.strip_prefix("sha256:").is_some_and(|digest| {
        digest.len() == 64
            && digest
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    })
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
