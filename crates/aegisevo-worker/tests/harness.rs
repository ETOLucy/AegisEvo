use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use aegisevo_control::{ExperimentId, JobId, LeaseToken, LeasedJob, TenantId, WorkerId};
use aegisevo_domain::{CandidateGenomeV1, FailureWhyV1, candidate_id};
use aegisevo_protocol::{EvaluationCaseRoleV1, ModelUsageV1};
use aegisevo_worker::{
    BenchmarkAdapter, BenchmarkCase, BenchmarkError, EvaluationEngine, HarnessBudget,
    HarnessRunner, MaterializedCase, ModelError, ModelGateway, ModelRequest, ModelResponse,
    SandboxCommand, SandboxError, SandboxOutput, SandboxRunner, SandboxTool, VerifierOutcome,
};
use async_trait::async_trait;
use time::OffsetDateTime;

struct ScriptedModel {
    actions: Mutex<Vec<String>>,
    requests: Arc<Mutex<Vec<ModelRequest>>>,
    model_name: String,
    reported_call_count: u32,
}

#[async_trait]
impl ModelGateway for ScriptedModel {
    async fn respond(&self, request: &ModelRequest) -> Result<ModelResponse, ModelError> {
        self.requests.lock().unwrap().push(request.clone());
        let action = self.actions.lock().unwrap().remove(0);
        Ok(ModelResponse {
            model_name: self.model_name.clone(),
            assistant_text: action,
            usage: ModelUsageV1 {
                input_tokens: 10,
                output_tokens: 4,
                cached_tokens: 2,
                reasoning_tokens: 1,
                model_call_count: self.reported_call_count,
            },
            latency_ms: 3,
            estimated_cost: 0.001,
            correlation_id: request.correlation_id.clone(),
        })
    }
}

struct FailingModel(ModelError);

struct SlowModel;

#[async_trait]
impl ModelGateway for SlowModel {
    async fn respond(&self, _request: &ModelRequest) -> Result<ModelResponse, ModelError> {
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        unreachable!()
    }
}

#[async_trait]
impl ModelGateway for FailingModel {
    async fn respond(&self, _request: &ModelRequest) -> Result<ModelResponse, ModelError> {
        Err(self.0)
    }
}

struct FakeBenchmark {
    score: f64,
}

#[async_trait]
impl BenchmarkAdapter for FakeBenchmark {
    async fn materialize(
        &self,
        case: &BenchmarkCase,
        destination: &Path,
    ) -> Result<MaterializedCase, BenchmarkError> {
        Ok(MaterializedCase {
            benchmark_id: case.benchmark_id.clone(),
            case_id: case.case_id.clone(),
            workspace: destination.to_path_buf(),
        })
    }

    async fn verify(&self, case: &MaterializedCase) -> Result<VerifierOutcome, BenchmarkError> {
        Ok(VerifierOutcome {
            passed: self.score > 0.0 && case.workspace.is_dir(),
            score: self.score,
        })
    }
}

struct RecordingSandbox {
    commands: Arc<Mutex<Vec<SandboxCommand>>>,
    remaining_failures: Mutex<u32>,
}

struct ErrorSandbox(SandboxError);

#[async_trait]
impl SandboxRunner for ErrorSandbox {
    async fn run(&self, _command: &SandboxCommand) -> Result<SandboxOutput, SandboxError> {
        Err(self.0)
    }
}

struct RedirectBenchmark {
    workspace: PathBuf,
}

#[async_trait]
impl BenchmarkAdapter for RedirectBenchmark {
    async fn materialize(
        &self,
        case: &BenchmarkCase,
        _destination: &Path,
    ) -> Result<MaterializedCase, BenchmarkError> {
        Ok(MaterializedCase {
            benchmark_id: case.benchmark_id.clone(),
            case_id: case.case_id.clone(),
            workspace: self.workspace.clone(),
        })
    }

    async fn verify(&self, _case: &MaterializedCase) -> Result<VerifierOutcome, BenchmarkError> {
        unreachable!()
    }
}

#[async_trait]
impl SandboxRunner for RecordingSandbox {
    async fn run(&self, command: &SandboxCommand) -> Result<SandboxOutput, SandboxError> {
        self.commands.lock().unwrap().push(command.clone());
        let mut failures = self.remaining_failures.lock().unwrap();
        if *failures > 0 {
            *failures -= 1;
            return Err(SandboxError::Execution);
        }
        Ok(SandboxOutput {
            exit_code: Some(0),
            stdout: b"fixture output".to_vec(),
            stderr: Vec::new(),
            timed_out: false,
            truncated: false,
        })
    }
}

fn genome(max_iterations: u64) -> CandidateGenomeV1 {
    serde_json::from_value(serde_json::json!({
        "schema_version": "1",
        "target_contract": {
            "target_pack_id": "multi-swe-bench",
            "contract_version": "harness/v1"
        },
        "graph": ["inspect", "repair", "verify"],
        "prompts": {"system": "repair from official evidence"},
        "context_modules": {"repository": "Rust workspace context"},
        "skills": {"recovery": "retry after a recoverable tool error"},
        "tool_policy": {"allowed_tools": ["search", "read", "edit", "test"]},
        "retrieval_policy": {"top_k": 3},
        "model_routing": {},
        "harness_parameters": {
            "max_iterations": max_iterations,
            "test_suite": "candidate-suite",
            "recover_on_tool_error": true
        },
        "code_artifacts": {},
        "coordination_protocol": {},
        "metadata": {"owner": "fixture"}
    }))
    .unwrap()
}

fn case() -> BenchmarkCase {
    BenchmarkCase {
        benchmark_id: "multi-swe-bench".to_owned(),
        case_id: "fixture/repo#17".to_owned(),
        target_revision: "a".repeat(40),
        role: EvaluationCaseRoleV1::Development,
        frozen_protocol_digest: None,
    }
}

type RunnerFixture = (
    HarnessRunner,
    Arc<Mutex<Vec<ModelRequest>>>,
    Arc<Mutex<Vec<SandboxCommand>>>,
);

fn runner(root: PathBuf, actions: Vec<&str>, score: f64) -> RunnerFixture {
    runner_with_failures(root, actions, score, 0)
}

fn runner_with_failures(
    root: PathBuf,
    actions: Vec<&str>,
    score: f64,
    failures: u32,
) -> RunnerFixture {
    let requests = Arc::new(Mutex::new(Vec::new()));
    let commands = Arc::new(Mutex::new(Vec::new()));
    let model = ScriptedModel {
        actions: Mutex::new(actions.into_iter().map(str::to_owned).rev().collect()),
        requests: Arc::clone(&requests),
        model_name: "fixture-model".to_owned(),
        reported_call_count: 1,
    };
    (
        HarnessRunner::new(
            Arc::new(model),
            Arc::new(RecordingSandbox {
                commands: Arc::clone(&commands),
                remaining_failures: Mutex::new(failures),
            }),
            Arc::new(FakeBenchmark { score }),
            root,
        )
        .unwrap(),
        requests,
        commands,
    )
}

#[tokio::test]
async fn executes_structured_actions_and_returns_a_typed_private_observation() {
    let root = tempfile::tempdir().unwrap();
    let actions = vec![
        r#"{"action":"finish"}"#,
        r#"{"action":"test","suite":"candidate-suite"}"#,
        r#"{"action":"edit","path":"src/lib.rs","expected_digest":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","replacement":"pub fn fixed() {}\n"}"#,
        r#"{"action":"read","path":"src/lib.rs"}"#,
        r#"{"action":"search","query":"failing symbol"}"#,
    ];
    let (runner, requests, commands) = runner(root.path().to_path_buf(), actions, 0.75);

    let observation = runner
        .evaluate(
            &case(),
            &genome(5),
            HarnessBudget {
                max_model_calls: 5,
                max_total_tokens: 1_000,
                max_output_tokens: 128,
                time_limit_ms: 120_000,
                deterministic_seed: 17,
            },
        )
        .await;

    assert_eq!(observation.task_score, 0.75);
    assert_eq!(observation.usage.input_tokens, 50);
    assert_eq!(observation.usage.output_tokens, 20);
    assert_eq!(observation.usage.cached_tokens, 10);
    assert_eq!(observation.usage.reasoning_tokens, 5);
    assert_eq!(observation.usage.model_call_count, 5);
    assert_eq!(observation.model_name, "fixture-model");
    assert_eq!(observation.failure, None);
    assert_eq!(observation.deterministic_seed, 17);

    let requests = requests.lock().unwrap();
    assert_eq!(requests.len(), 5);
    assert!(
        requests[0]
            .system_instruction
            .contains("repair from official evidence")
    );
    assert!(requests[0].input.contains("Rust workspace context"));
    assert!(requests[1].input.contains("fixture output"));
    assert_eq!(requests[0].max_output_tokens, 128);

    let commands = commands.lock().unwrap();
    assert_eq!(
        commands
            .iter()
            .map(|command| command.tool)
            .collect::<Vec<_>>(),
        [
            SandboxTool::Search,
            SandboxTool::Read,
            SandboxTool::Edit,
            SandboxTool::Test
        ]
    );
    assert_eq!(commands[3].arguments, ["candidate-suite"]);

    let encoded = serde_json::to_string(&observation)
        .unwrap()
        .to_ascii_lowercase();
    for forbidden in [
        "trajectory",
        "assistant_text",
        "endpoint",
        "base_url",
        "proxy",
        "authorization",
    ] {
        if forbidden == "trajectory" {
            assert!(!encoded.contains("raw_trajectory"));
        } else {
            assert!(!encoded.contains(forbidden));
        }
    }
}

#[tokio::test]
async fn normalizes_budget_exhaustion_without_running_extra_actions() {
    let root = tempfile::tempdir().unwrap();
    let (runner, requests, commands) = runner(
        root.path().to_path_buf(),
        vec![
            r#"{"action":"read","path":"src/lib.rs"}"#,
            r#"{"action":"search","query":"first"}"#,
        ],
        1.0,
    );

    let observation = runner
        .evaluate(
            &case(),
            &genome(1),
            HarnessBudget {
                max_model_calls: 5,
                max_total_tokens: 1_000,
                max_output_tokens: 64,
                time_limit_ms: 120_000,
                deterministic_seed: 18,
            },
        )
        .await;

    assert_eq!(observation.failure.unwrap().class, "budget_exceeded");
    assert_eq!(requests.lock().unwrap().len(), 1);
    assert_eq!(commands.lock().unwrap().len(), 1);
    assert_eq!(observation.task_score, 0.0);
}

#[tokio::test]
async fn recovery_policy_controls_whether_a_tool_error_stops_the_loop() {
    let recovered_root = tempfile::tempdir().unwrap();
    let (recovered, recovered_requests, _) = runner_with_failures(
        recovered_root.path().to_path_buf(),
        vec![
            r#"{"action":"finish"}"#,
            r#"{"action":"search","query":"first"}"#,
        ],
        1.0,
        1,
    );
    let recovered_observation = recovered
        .evaluate(
            &case(),
            &genome(2),
            HarnessBudget {
                max_model_calls: 2,
                max_total_tokens: 1_000,
                max_output_tokens: 64,
                time_limit_ms: 120_000,
                deterministic_seed: 20,
            },
        )
        .await;
    assert_eq!(recovered_observation.failure, None);
    assert_eq!(recovered_observation.task_score, 1.0);
    assert_eq!(recovered_requests.lock().unwrap().len(), 2);

    let stopped_root = tempfile::tempdir().unwrap();
    let (stopped, stopped_requests, _) = runner_with_failures(
        stopped_root.path().to_path_buf(),
        vec![
            r#"{"action":"finish"}"#,
            r#"{"action":"search","query":"first"}"#,
        ],
        1.0,
        1,
    );
    let mut stop_genome = genome(2);
    stop_genome.harness_parameters.insert(
        "recover_on_tool_error".to_owned(),
        serde_json::Value::Bool(false),
    );
    let stopped_observation = stopped
        .evaluate(
            &case(),
            &stop_genome,
            HarnessBudget {
                max_model_calls: 2,
                max_total_tokens: 1_000,
                max_output_tokens: 64,
                time_limit_ms: 120_000,
                deterministic_seed: 21,
            },
        )
        .await;
    assert_eq!(
        stopped_observation.failure.unwrap().class,
        "sandbox_execution_failed"
    );
    assert_eq!(stopped_requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn rejects_unknown_actions_without_executing_a_tool() {
    let root = tempfile::tempdir().unwrap();
    let (runner, _, commands) = runner(
        root.path().to_path_buf(),
        vec![r#"{"action":"shell","command":"ignored"}"#],
        1.0,
    );

    let observation = runner
        .evaluate(
            &case(),
            &genome(1),
            HarnessBudget {
                max_model_calls: 1,
                max_total_tokens: 1_000,
                max_output_tokens: 64,
                time_limit_ms: 120_000,
                deterministic_seed: 19,
            },
        )
        .await;

    assert_eq!(observation.failure.unwrap().class, "invalid_action");
    assert!(commands.lock().unwrap().is_empty());
    assert_eq!(observation.pathologies.len(), 1);
}

#[tokio::test]
async fn candidate_tool_policy_denies_an_otherwise_valid_action() {
    let root = tempfile::tempdir().unwrap();
    let (runner, _, commands) = runner(
        root.path().to_path_buf(),
        vec![
            r#"{"action":"edit","path":"src/lib.rs","expected_digest":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","replacement":"ignored"}"#,
        ],
        1.0,
    );
    let mut restricted = genome(1);
    restricted.tool_policy.insert(
        "allowed_tools".to_owned(),
        serde_json::json!(["search", "read"]),
    );

    let observation = runner
        .evaluate(
            &case(),
            &restricted,
            HarnessBudget {
                max_model_calls: 1,
                max_total_tokens: 1_000,
                max_output_tokens: 64,
                time_limit_ms: 120_000,
                deterministic_seed: 22,
            },
        )
        .await;

    assert_eq!(observation.failure.unwrap().class, "policy_denied");
    assert!(commands.lock().unwrap().is_empty());
}

#[tokio::test]
async fn timeout_is_a_hard_stop_even_when_recovery_is_enabled() {
    let root = tempfile::tempdir().unwrap();
    let requests = Arc::new(Mutex::new(Vec::new()));
    let model = ScriptedModel {
        actions: Mutex::new(vec![
            r#"{"action":"search","query":"first"}"#.to_owned(),
            r#"{"action":"finish"}"#.to_owned(),
        ]),
        requests: Arc::clone(&requests),
        model_name: "fixture-model".to_owned(),
        reported_call_count: 1,
    };
    let runner = HarnessRunner::new(
        Arc::new(model),
        Arc::new(ErrorSandbox(SandboxError::Timeout)),
        Arc::new(FakeBenchmark { score: 1.0 }),
        root.path().to_path_buf(),
    )
    .unwrap();

    let observation = runner
        .evaluate(
            &case(),
            &genome(2),
            HarnessBudget {
                max_model_calls: 2,
                max_total_tokens: 1_000,
                max_output_tokens: 64,
                time_limit_ms: 120_000,
                deterministic_seed: 23,
            },
        )
        .await;

    assert_eq!(observation.failure.unwrap().class, "sandbox_timeout");
    assert_eq!(requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn identical_evaluations_receive_isolated_workspaces() {
    let root = tempfile::tempdir().unwrap();
    let (runner, _, _) = runner(
        root.path().to_path_buf(),
        vec![r#"{"action":"finish"}"#, r#"{"action":"finish"}"#],
        1.0,
    );
    let budget = HarnessBudget {
        max_model_calls: 1,
        max_total_tokens: 1_000,
        max_output_tokens: 64,
        time_limit_ms: 120_000,
        deterministic_seed: 24,
    };

    let first = runner.evaluate(&case(), &genome(1), budget).await;
    let second = runner.evaluate(&case(), &genome(1), budget).await;

    assert_eq!(first.failure, None);
    assert_eq!(second.failure, None);
    assert_eq!(first.task_score, 1.0);
    assert_eq!(second.task_score, 1.0);
}

#[tokio::test]
async fn rejects_a_materialized_workspace_outside_the_allocated_task() {
    let root = tempfile::tempdir().unwrap();
    let redirected = tempfile::tempdir().unwrap();
    let requests = Arc::new(Mutex::new(Vec::new()));
    let runner = HarnessRunner::new(
        Arc::new(ScriptedModel {
            actions: Mutex::new(vec![r#"{"action":"finish"}"#.to_owned()]),
            requests: Arc::clone(&requests),
            model_name: "fixture-model".to_owned(),
            reported_call_count: 1,
        }),
        Arc::new(RecordingSandbox {
            commands: Arc::new(Mutex::new(Vec::new())),
            remaining_failures: Mutex::new(0),
        }),
        Arc::new(RedirectBenchmark {
            workspace: redirected.path().to_path_buf(),
        }),
        root.path().to_path_buf(),
    )
    .unwrap();

    let observation = runner
        .evaluate(
            &case(),
            &genome(1),
            HarnessBudget {
                max_model_calls: 1,
                max_total_tokens: 1_000,
                max_output_tokens: 64,
                time_limit_ms: 120_000,
                deterministic_seed: 25,
            },
        )
        .await;

    assert_eq!(
        observation.failure.unwrap().class,
        "benchmark_workspace_invalid"
    );
    assert!(requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn rejects_a_genome_for_a_different_target_pack() {
    let root = tempfile::tempdir().unwrap();
    let (runner, requests, _) = runner(
        root.path().to_path_buf(),
        vec![r#"{"action":"finish"}"#],
        1.0,
    );
    let mut mismatched = genome(1);
    mismatched.target_contract.target_pack_id = "different-benchmark".to_owned();

    let observation = runner
        .evaluate(
            &case(),
            &mismatched,
            HarnessBudget {
                max_model_calls: 1,
                max_total_tokens: 1_000,
                max_output_tokens: 64,
                time_limit_ms: 120_000,
                deterministic_seed: 26,
            },
        )
        .await;

    assert_eq!(
        observation.failure.unwrap().class,
        "target_contract_mismatch"
    );
    assert!(requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn rejects_an_invalid_official_score() {
    let root = tempfile::tempdir().unwrap();
    let (runner, _, _) = runner(
        root.path().to_path_buf(),
        vec![r#"{"action":"finish"}"#],
        f64::NAN,
    );

    let observation = runner
        .evaluate(
            &case(),
            &genome(1),
            HarnessBudget {
                max_model_calls: 1,
                max_total_tokens: 1_000,
                max_output_tokens: 64,
                time_limit_ms: 120_000,
                deterministic_seed: 27,
            },
        )
        .await;

    assert_eq!(
        observation.failure.unwrap().class,
        "verifier_result_invalid"
    );
    assert_eq!(observation.task_score, 0.0);
}

#[tokio::test]
async fn rejects_provider_metadata_that_is_not_a_safe_model_identifier() {
    let root = tempfile::tempdir().unwrap();
    let model_name = ["https", "://", "private.invalid"].concat();
    let runner = HarnessRunner::new(
        Arc::new(ScriptedModel {
            actions: Mutex::new(vec![r#"{"action":"finish"}"#.to_owned()]),
            requests: Arc::new(Mutex::new(Vec::new())),
            model_name: model_name.clone(),
            reported_call_count: 1,
        }),
        Arc::new(RecordingSandbox {
            commands: Arc::new(Mutex::new(Vec::new())),
            remaining_failures: Mutex::new(0),
        }),
        Arc::new(FakeBenchmark { score: 1.0 }),
        root.path().to_path_buf(),
    )
    .unwrap();

    let observation = runner
        .evaluate(
            &case(),
            &genome(1),
            HarnessBudget {
                max_model_calls: 1,
                max_total_tokens: 1_000,
                max_output_tokens: 64,
                time_limit_ms: 120_000,
                deterministic_seed: 28,
            },
        )
        .await;

    assert_eq!(
        observation.failure.as_ref().unwrap().class,
        "model_identity_invalid"
    );
    assert_eq!(observation.model_name, "unavailable");
    assert!(
        !serde_json::to_string(&observation)
            .unwrap()
            .contains(&model_name)
    );
}

#[tokio::test]
async fn rejects_multi_call_usage_from_one_gateway_response() {
    let root = tempfile::tempdir().unwrap();
    let runner = HarnessRunner::new(
        Arc::new(ScriptedModel {
            actions: Mutex::new(vec![r#"{"action":"finish"}"#.to_owned()]),
            requests: Arc::new(Mutex::new(Vec::new())),
            model_name: "fixture-model".to_owned(),
            reported_call_count: 2,
        }),
        Arc::new(RecordingSandbox {
            commands: Arc::new(Mutex::new(Vec::new())),
            remaining_failures: Mutex::new(0),
        }),
        Arc::new(FakeBenchmark { score: 1.0 }),
        root.path().to_path_buf(),
    )
    .unwrap();

    let observation = runner
        .evaluate(
            &case(),
            &genome(1),
            HarnessBudget {
                max_model_calls: 1,
                max_total_tokens: 1_000,
                max_output_tokens: 64,
                time_limit_ms: 120_000,
                deterministic_seed: 29,
            },
        )
        .await;

    assert_eq!(
        observation.failure.as_ref().unwrap().class,
        "model_usage_invalid"
    );
    assert_eq!(observation.usage.model_call_count, 1);
}

#[tokio::test]
async fn provider_budget_exhaustion_uses_the_normalized_budget_pathology() {
    let root = tempfile::tempdir().unwrap();
    let runner = HarnessRunner::new(
        Arc::new(FailingModel(ModelError::BudgetExceeded)),
        Arc::new(RecordingSandbox {
            commands: Arc::new(Mutex::new(Vec::new())),
            remaining_failures: Mutex::new(0),
        }),
        Arc::new(FakeBenchmark { score: 1.0 }),
        root.path().to_path_buf(),
    )
    .unwrap();

    let observation = runner
        .evaluate(
            &case(),
            &genome(1),
            HarnessBudget {
                max_model_calls: 1,
                max_total_tokens: 1_000,
                max_output_tokens: 64,
                time_limit_ms: 120_000,
                deterministic_seed: 30,
            },
        )
        .await;

    assert_eq!(
        observation.failure.as_ref().unwrap().class,
        "budget_exceeded"
    );
    assert_eq!(observation.pathologies[0].why, FailureWhyV1::PolicyDenial);
}

#[tokio::test]
async fn total_wall_clock_budget_cancels_a_slow_model_call() {
    let root = tempfile::tempdir().unwrap();
    let runner = HarnessRunner::new(
        Arc::new(SlowModel),
        Arc::new(RecordingSandbox {
            commands: Arc::new(Mutex::new(Vec::new())),
            remaining_failures: Mutex::new(0),
        }),
        Arc::new(FakeBenchmark { score: 1.0 }),
        root.path().to_path_buf(),
    )
    .unwrap();

    let observation = runner
        .evaluate(
            &case(),
            &genome(1),
            HarnessBudget {
                max_model_calls: 1,
                max_total_tokens: 1_000,
                max_output_tokens: 64,
                time_limit_ms: 10,
                deterministic_seed: 32,
            },
        )
        .await;

    assert_eq!(
        observation.failure.as_ref().unwrap().class,
        "evaluation_timeout"
    );
    assert_eq!(observation.usage.model_call_count, 0);
}

#[tokio::test]
async fn assigned_harness_implements_the_worker_evaluation_engine() {
    let root = tempfile::tempdir().unwrap();
    let genome = genome(1);
    let candidate = candidate_id(&genome).unwrap();
    let (runner, _, _) = runner(
        root.path().to_path_buf(),
        vec![r#"{"action":"finish"}"#],
        1.0,
    );
    let experiment = ExperimentId::parse("exp_00000000000000000000000000000001").unwrap();
    runner
        .assign(
            experiment.as_str(),
            &candidate,
            case(),
            genome,
            HarnessBudget {
                max_model_calls: 1,
                max_total_tokens: 1_000,
                max_output_tokens: 64,
                time_limit_ms: 120_000,
                deterministic_seed: 31,
            },
        )
        .unwrap();
    let lease = LeasedJob {
        tenant_id: TenantId::parse("ten_00000000000000000000000000000001").unwrap(),
        job_id: JobId::parse("job_00000000000000000000000000000001").unwrap(),
        experiment_id: experiment.clone(),
        candidate_id: candidate,
        worker_id: WorkerId::parse("wrk_00000000000000000000000000000001").unwrap(),
        fencing_token: LeaseToken(1),
        version: 1,
        lease_expires_at: OffsetDateTime::UNIX_EPOCH,
    };

    let observation = EvaluationEngine::evaluate_job(&runner, &lease)
        .await
        .unwrap();

    assert_eq!(observation.experiment_id, experiment.as_str());
    assert_eq!(observation.candidate_id, lease.candidate_id);
    assert_eq!(observation.task_score, 1.0);
}
