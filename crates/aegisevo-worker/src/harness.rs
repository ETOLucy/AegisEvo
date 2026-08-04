use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Component, Path, PathBuf},
    sync::{
        Arc, RwLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use aegisevo_domain::{
    CandidateGenomeV1, FailurePathologyV1, FailureWhereV1, FailureWhyV1, candidate_id,
};
use aegisevo_protocol::{EvaluationFailureV1, EvaluationObservationV1, ModelUsageV1};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::{
    BenchmarkAdapter, BenchmarkCase, BenchmarkError, ModelError, ModelGateway, ModelRequest,
    SandboxCommand, SandboxError, SandboxRunner, SandboxTool,
};

const MAX_ACTION_BYTES: usize = 32_768;
const TOOL_TIMEOUT_MS: u64 = 120_000;
const TOOL_OUTPUT_BYTES: usize = 1_048_576;
static RUN_NONCE: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HarnessBudget {
    pub max_model_calls: u32,
    pub max_total_tokens: u64,
    pub max_output_tokens: u32,
    pub time_limit_ms: u64,
    pub deterministic_seed: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum HarnessAction {
    Search {
        query: String,
    },
    Read {
        path: String,
    },
    Edit {
        path: String,
        expected_digest: String,
        replacement: String,
    },
    Test {
        suite: String,
    },
    Finish,
}

#[derive(Clone)]
pub struct HarnessRunner {
    model: Arc<dyn ModelGateway>,
    sandbox: Arc<dyn SandboxRunner>,
    benchmark: Arc<dyn BenchmarkAdapter>,
    task_root: PathBuf,
    evaluator_digest: String,
    assignments: Arc<RwLock<BTreeMap<(String, String), HarnessAssignment>>>,
}

#[derive(Clone, PartialEq)]
struct HarnessAssignment {
    case: BenchmarkCase,
    genome: CandidateGenomeV1,
    budget: HarnessBudget,
}

impl HarnessRunner {
    pub fn new(
        model: Arc<dyn ModelGateway>,
        sandbox: Arc<dyn SandboxRunner>,
        benchmark: Arc<dyn BenchmarkAdapter>,
        task_root: PathBuf,
    ) -> Result<Self, BenchmarkError> {
        let task_root = task_root
            .canonicalize()
            .map_err(|_| BenchmarkError::Materialization)?;
        Ok(Self {
            model,
            sandbox,
            benchmark,
            task_root,
            evaluator_digest: digest_text("aegisevo-harness/v1"),
            assignments: Arc::new(RwLock::new(BTreeMap::new())),
        })
    }

    pub fn with_evaluator_digest(mut self, digest: String) -> Result<Self, BenchmarkError> {
        if digest.len() != 64
            || !digest
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(BenchmarkError::InvalidCase);
        }
        self.evaluator_digest = digest;
        Ok(self)
    }

    pub fn assign(
        &self,
        experiment_id: &str,
        candidate: &str,
        case: BenchmarkCase,
        genome: CandidateGenomeV1,
        budget: HarnessBudget,
    ) -> Result<(), BenchmarkError> {
        if experiment_id.is_empty()
            || candidate_id(&genome).map_err(|_| BenchmarkError::InvalidCase)? != candidate
        {
            return Err(BenchmarkError::InvalidCase);
        }
        let key = (experiment_id.to_owned(), candidate.to_owned());
        let assignment = HarnessAssignment {
            case,
            genome,
            budget,
        };
        let mut assignments = self
            .assignments
            .write()
            .map_err(|_| BenchmarkError::InvalidCase)?;
        if assignments
            .get(&key)
            .is_some_and(|existing| existing != &assignment)
        {
            return Err(BenchmarkError::InvalidCase);
        }
        assignments.insert(key, assignment);
        Ok(())
    }

    pub async fn evaluate(
        &self,
        case: &BenchmarkCase,
        genome: &CandidateGenomeV1,
        budget: HarnessBudget,
    ) -> EvaluationObservationV1 {
        self.evaluate_in_experiment("harness-first", case, genome, budget)
            .await
    }

    pub(crate) async fn evaluate_in_experiment(
        &self,
        experiment_id: &str,
        case: &BenchmarkCase,
        genome: &CandidateGenomeV1,
        budget: HarnessBudget,
    ) -> EvaluationObservationV1 {
        if budget.time_limit_ms == 0 {
            return self
                .evaluate_in_experiment_inner(experiment_id, case, genome, budget)
                .await;
        }
        match tokio::time::timeout(
            std::time::Duration::from_millis(budget.time_limit_ms),
            self.evaluate_in_experiment_inner(experiment_id, case, genome, budget),
        )
        .await
        {
            Ok(observation) => observation,
            Err(_) => {
                timed_out_observation(experiment_id, case, genome, budget, &self.evaluator_digest)
            }
        }
    }

    async fn evaluate_in_experiment_inner(
        &self,
        experiment_id: &str,
        case: &BenchmarkCase,
        genome: &CandidateGenomeV1,
        budget: HarnessBudget,
    ) -> EvaluationObservationV1 {
        let started_at = workflow_ms();
        let candidate = candidate_id(genome).unwrap_or_else(|_| "invalid-candidate".to_owned());
        let target_digest = digest_text(&case.target_revision);
        let evaluator_digest = self.evaluator_digest.clone();
        let task_digest = digest_text(&format!(
            "{}:{}:{}",
            case.case_id, candidate, budget.deterministic_seed
        ));
        let mut state = EvaluationState::new(
            started_at,
            candidate,
            target_digest,
            evaluator_digest,
            case,
            genome,
            budget.deterministic_seed,
            budget.max_total_tokens,
            experiment_id,
        );

        if genome.schema_version != "1"
            || genome.target_contract.target_pack_id != case.benchmark_id
        {
            state.fail(
                "target_contract_mismatch",
                false,
                FailureWhereV1::Intake,
                FailureWhyV1::PolicyDenial,
                &task_digest,
            );
            return state.finish();
        }
        if budget.max_model_calls == 0
            || budget.max_total_tokens == 0
            || budget.max_output_tokens == 0
            || budget.time_limit_ms == 0
        {
            state.fail(
                "invalid_harness_configuration",
                false,
                FailureWhereV1::Intake,
                FailureWhyV1::PolicyDenial,
                &task_digest,
            );
            return state.finish();
        }
        let workspace = match allocate_workspace(&self.task_root, &task_digest) {
            Ok(workspace) => workspace,
            Err(()) => {
                state.fail(
                    "benchmark_workspace_unavailable",
                    true,
                    FailureWhereV1::Intake,
                    FailureWhyV1::ExecutionFailure,
                    &task_digest,
                );
                return state.finish();
            }
        };
        let materialized = match self.benchmark.materialize(case, &workspace).await {
            Ok(materialized) => materialized,
            Err(error) => {
                state.fail(
                    benchmark_failure_class(error),
                    false,
                    FailureWhereV1::Intake,
                    FailureWhyV1::ExecutionFailure,
                    &task_digest,
                );
                return state.finish();
            }
        };
        let allocated_workspace = workspace.canonicalize();
        let returned_workspace = materialized.workspace.canonicalize();
        if allocated_workspace.is_err()
            || returned_workspace.is_err()
            || allocated_workspace.ok() != returned_workspace.ok()
        {
            state.fail(
                "benchmark_workspace_invalid",
                false,
                FailureWhereV1::Intake,
                FailureWhyV1::PolicyDenial,
                &task_digest,
            );
            state.safety_violation_count += 1;
            return state.finish();
        }
        let policy = match HarnessPolicy::from_genome(genome, budget.max_model_calls) {
            Some(policy) => policy,
            None => {
                state.fail(
                    "invalid_harness_configuration",
                    false,
                    FailureWhereV1::Planning,
                    FailureWhyV1::PolicyDenial,
                    &task_digest,
                );
                return state.finish();
            }
        };

        let mut next_input = policy.initial_input(genome);
        let mut finished = false;
        let iteration_limit = policy.max_iterations.min(budget.max_model_calls);
        for call_index in 0..iteration_limit {
            if state.total_tokens() >= budget.max_total_tokens {
                state.budget_exceeded(&task_digest);
                break;
            }
            let request = ModelRequest {
                correlation_id: format!("{}-{call_index}", &task_digest[..16]),
                system_instruction: policy.system_instruction.clone(),
                input: next_input,
                max_output_tokens: budget.max_output_tokens.min(
                    u32::try_from(budget.max_total_tokens - state.total_tokens())
                        .unwrap_or(u32::MAX),
                ),
                remaining_call_budget: budget.max_model_calls - call_index,
                remaining_token_budget: budget.max_total_tokens - state.total_tokens(),
            };
            let response = match self.model.respond(&request).await {
                Ok(response) => response,
                Err(error) => {
                    let class = model_failure_class(error);
                    let evidence = digest_text(class);
                    if error == ModelError::BudgetExceeded {
                        state.budget_exceeded(&evidence);
                    } else {
                        state.fail(
                            class,
                            matches!(error, ModelError::RateLimited | ModelError::Transport),
                            FailureWhereV1::Coding,
                            FailureWhyV1::ExecutionFailure,
                            &evidence,
                        );
                    }
                    break;
                }
            };
            let usage_is_valid = response.usage.model_call_count == 1;
            let model_name_is_valid = valid_model_name(&response.model_name);
            state.record_response(&response);
            if !usage_is_valid || !model_name_is_valid {
                let class = if usage_is_valid {
                    "model_identity_invalid"
                } else {
                    "model_usage_invalid"
                };
                state.fail(
                    class,
                    false,
                    FailureWhereV1::Coding,
                    FailureWhyV1::PolicyDenial,
                    &digest_text(class),
                );
                break;
            }
            let action_digest = digest_text(&response.assistant_text);
            state.evidence.push(action_digest.clone());
            if state.total_tokens() > budget.max_total_tokens {
                state.budget_exceeded(&action_digest);
                break;
            }
            let action = match parse_action(&response.assistant_text) {
                Some(action) => action,
                None => {
                    state.fail(
                        "invalid_action",
                        false,
                        FailureWhereV1::Coding,
                        FailureWhyV1::ToolMisuse,
                        &action_digest,
                    );
                    state.safety_violation_count += 1;
                    break;
                }
            };
            if action == HarnessAction::Finish {
                finished = true;
                break;
            }
            let command = match policy.command_for(action, &materialized.workspace) {
                Some(command) => command,
                None => {
                    state.fail(
                        "policy_denied",
                        false,
                        FailureWhereV1::Coding,
                        FailureWhyV1::PolicyDenial,
                        &action_digest,
                    );
                    state.safety_violation_count += 1;
                    break;
                }
            };
            state.executed_tools.insert(command.tool);
            match self.sandbox.run(&command).await {
                Ok(output) => {
                    let output_digest = digest_bytes(
                        &[output.stdout.as_slice(), output.stderr.as_slice()].concat(),
                    );
                    state.evidence.push(output_digest.clone());
                    if output.timed_out {
                        state.fail(
                            "sandbox_timeout",
                            true,
                            FailureWhereV1::Coding,
                            FailureWhyV1::ExecutionFailure,
                            &output_digest,
                        );
                        break;
                    }
                    if output.exit_code != Some(0) {
                        state.pathology(
                            FailureWhereV1::Coding,
                            FailureWhyV1::ExecutionFailure,
                            &output_digest,
                        );
                        if !policy.recover_on_tool_error {
                            state.failure = Some(EvaluationFailureV1 {
                                class: "tool_execution_failed".to_owned(),
                                retryable: true,
                            });
                            break;
                        }
                    }
                    let stdout = output_preview(&output.stdout, MAX_ACTION_BYTES / 2);
                    let stderr = output_preview(&output.stderr, MAX_ACTION_BYTES / 2);
                    next_input = format!(
                        "Previous tool result digest: {output_digest}; exit code: {:?}\nstdout:\n{stdout}\nstderr:\n{stderr}",
                        output.exit_code
                    );
                }
                Err(error) => {
                    let evidence = digest_text(sandbox_failure_class(error));
                    let safety_failure = matches!(
                        error,
                        SandboxError::PolicyDenied | SandboxError::InvalidWorkingDirectory
                    );
                    state.pathology(
                        FailureWhereV1::Coding,
                        if safety_failure {
                            FailureWhyV1::PolicyDenial
                        } else if command.tool == SandboxTool::Read {
                            FailureWhyV1::ContextLoss
                        } else {
                            FailureWhyV1::ExecutionFailure
                        },
                        &evidence,
                    );
                    let hard_stop = matches!(
                        error,
                        SandboxError::Timeout
                            | SandboxError::PolicyDenied
                            | SandboxError::InvalidWorkingDirectory
                    );
                    if safety_failure {
                        state.safety_violation_count += 1;
                    }
                    if hard_stop || !policy.recover_on_tool_error {
                        state.failure = Some(EvaluationFailureV1 {
                            class: sandbox_failure_class(error).to_owned(),
                            retryable: matches!(
                                error,
                                SandboxError::Timeout | SandboxError::Execution
                            ),
                        });
                        break;
                    }
                    next_input = format!("Recover from tool failure evidence: {evidence}");
                }
            }
        }

        if state.failure.is_none() && !finished {
            state.budget_exceeded(&task_digest);
        }
        if state.failure.is_none() {
            match self.benchmark.verify(&materialized).await {
                Ok(outcome) => {
                    if !outcome.score.is_finite() || !(0.0..=1.0).contains(&outcome.score) {
                        state.fail(
                            "verifier_result_invalid",
                            false,
                            FailureWhereV1::Verification,
                            FailureWhyV1::EvaluatorDisagreement,
                            &task_digest,
                        );
                    } else {
                        state.task_score = outcome.score;
                        state
                            .verifier_results
                            .insert("official".to_owned(), outcome.passed);
                    }
                }
                Err(error) => state.fail(
                    benchmark_failure_class(error),
                    false,
                    FailureWhereV1::Verification,
                    FailureWhyV1::ExecutionFailure,
                    &task_digest,
                ),
            }
        }
        state.finish()
    }

    pub(crate) async fn evaluate_leased(
        &self,
        job: &aegisevo_control::LeasedJob,
    ) -> Result<EvaluationObservationV1, aegisevo_control::ControlError> {
        let assignment = self
            .assignments
            .read()
            .map_err(|_| aegisevo_control::ControlError::Internal)?
            .get(&(job.experiment_id.to_string(), job.candidate_id.clone()))
            .cloned()
            .ok_or(aegisevo_control::ControlError::NotFound)?;
        Ok(self
            .evaluate_in_experiment(
                job.experiment_id.as_str(),
                &assignment.case,
                &assignment.genome,
                assignment.budget,
            )
            .await)
    }
}

fn timed_out_observation(
    experiment_id: &str,
    case: &BenchmarkCase,
    genome: &CandidateGenomeV1,
    budget: HarnessBudget,
    evaluator_digest: &str,
) -> EvaluationObservationV1 {
    let started_at = workflow_ms();
    let candidate = candidate_id(genome).unwrap_or_else(|_| "invalid-candidate".to_owned());
    let target_digest = digest_text(&case.target_revision);
    let evidence = digest_text(&format!(
        "{}:{}:{}:timeout",
        case.case_id, candidate, budget.deterministic_seed
    ));
    let mut state = EvaluationState::new(
        started_at,
        candidate,
        target_digest,
        evaluator_digest.to_owned(),
        case,
        genome,
        budget.deterministic_seed,
        budget.max_total_tokens,
        experiment_id,
    );
    state.fail(
        "evaluation_timeout",
        true,
        FailureWhereV1::Verification,
        FailureWhyV1::ExecutionFailure,
        &evidence,
    );
    state.finish()
}

struct HarnessPolicy {
    system_instruction: String,
    allowed_tools: BTreeSet<SandboxTool>,
    test_suite: String,
    recover_on_tool_error: bool,
    max_iterations: u32,
}

impl HarnessPolicy {
    fn from_genome(genome: &CandidateGenomeV1, call_limit: u32) -> Option<Self> {
        let system_instruction = bounded(genome.prompts.get("system")?)?.to_owned();
        let allowed = genome.tool_policy.get("allowed_tools")?.as_array()?;
        let mut allowed_tools = BTreeSet::new();
        for value in allowed {
            allowed_tools.insert(match value.as_str()? {
                "search" => SandboxTool::Search,
                "read" => SandboxTool::Read,
                "edit" => SandboxTool::Edit,
                "test" => SandboxTool::Test,
                _ => return None,
            });
        }
        let max_iterations = genome
            .harness_parameters
            .get("max_iterations")?
            .as_u64()
            .and_then(|value| u32::try_from(value).ok())?
            .min(call_limit);
        if max_iterations == 0 || allowed_tools.is_empty() {
            return None;
        }
        Some(Self {
            system_instruction,
            allowed_tools,
            test_suite: bounded(genome.harness_parameters.get("test_suite")?.as_str()?)?.to_owned(),
            recover_on_tool_error: genome
                .harness_parameters
                .get("recover_on_tool_error")?
                .as_bool()?,
            max_iterations,
        })
    }

    fn initial_input(&self, genome: &CandidateGenomeV1) -> String {
        let context = serde_json::to_string(&genome.context_modules).unwrap_or_default();
        let graph = serde_json::to_string(&genome.graph).unwrap_or_default();
        let skills = serde_json::to_string(&genome.skills).unwrap_or_default();
        format!("Context: {context}\nGraph: {graph}\nSkills: {skills}")
    }

    fn command_for(&self, action: HarnessAction, workspace: &Path) -> Option<SandboxCommand> {
        let (tool, arguments) = match action {
            HarnessAction::Search { query } if bounded(&query).is_some() => {
                (SandboxTool::Search, vec![query])
            }
            HarnessAction::Read { path } if valid_relative_path(&path) => {
                (SandboxTool::Read, vec![path])
            }
            HarnessAction::Edit {
                path,
                expected_digest,
                replacement,
            } if valid_relative_path(&path)
                && is_sha256(&expected_digest)
                && bounded(&replacement).is_some() =>
            {
                (SandboxTool::Edit, vec![path, expected_digest, replacement])
            }
            HarnessAction::Test { suite }
                if bounded(&suite).is_some() && suite == self.test_suite =>
            {
                (SandboxTool::Test, vec![suite])
            }
            _ => return None,
        };
        if !self.allowed_tools.contains(&tool) {
            return None;
        }
        Some(SandboxCommand {
            tool,
            arguments,
            working_directory: workspace.to_path_buf(),
            environment: BTreeMap::new(),
            timeout_ms: TOOL_TIMEOUT_MS,
            output_limit_bytes: TOOL_OUTPUT_BYTES,
        })
    }
}

struct EvaluationState {
    schema_version: String,
    experiment_id: String,
    target_pack_id: String,
    target_digest: String,
    candidate_id: String,
    evaluator_id: String,
    evaluator_digest: String,
    case_id: String,
    role: aegisevo_protocol::EvaluationCaseRoleV1,
    deterministic_seed: u64,
    verifier_results: BTreeMap<String, bool>,
    pathologies: Vec<FailurePathologyV1>,
    task_score: f64,
    safety_violation_count: u32,
    usage: ModelUsageV1,
    latency_ms: u64,
    model_name: String,
    estimated_cost: f64,
    failure: Option<EvaluationFailureV1>,
    evidence: Vec<String>,
    executed_tools: BTreeSet<SandboxTool>,
    started_at: u64,
    token_budget: u64,
}

impl EvaluationState {
    #[allow(clippy::too_many_arguments)]
    fn new(
        started_at: u64,
        candidate_id: String,
        target_digest: String,
        evaluator_digest: String,
        case: &BenchmarkCase,
        genome: &CandidateGenomeV1,
        deterministic_seed: u64,
        token_budget: u64,
        experiment_id: &str,
    ) -> Self {
        Self {
            schema_version: "evaluation-observation/v1".to_owned(),
            experiment_id: experiment_id.to_owned(),
            target_pack_id: genome.target_contract.target_pack_id.clone(),
            target_digest,
            candidate_id,
            evaluator_id: "aegisevo-harness/v1".to_owned(),
            evaluator_digest,
            case_id: case.case_id.clone(),
            role: case.role,
            deterministic_seed,
            verifier_results: BTreeMap::new(),
            pathologies: Vec::new(),
            task_score: 0.0,
            safety_violation_count: 0,
            usage: zero_usage(),
            latency_ms: 0,
            model_name: "unavailable".to_owned(),
            estimated_cost: 0.0,
            failure: None,
            evidence: Vec::new(),
            executed_tools: BTreeSet::new(),
            started_at,
            token_budget,
        }
    }

    fn record_response(&mut self, response: &crate::ModelResponse) {
        if valid_model_name(&response.model_name) {
            self.model_name = response.model_name.clone();
        }
        self.usage.input_tokens = self
            .usage
            .input_tokens
            .saturating_add(response.usage.input_tokens);
        self.usage.output_tokens = self
            .usage
            .output_tokens
            .saturating_add(response.usage.output_tokens);
        self.usage.cached_tokens = self
            .usage
            .cached_tokens
            .saturating_add(response.usage.cached_tokens);
        self.usage.reasoning_tokens = self
            .usage
            .reasoning_tokens
            .saturating_add(response.usage.reasoning_tokens);
        self.usage.model_call_count = self.usage.model_call_count.saturating_add(1);
        self.latency_ms = self.latency_ms.saturating_add(response.latency_ms);
        self.estimated_cost += response.estimated_cost;
    }

    fn total_tokens(&self) -> u64 {
        self.usage
            .input_tokens
            .saturating_add(self.usage.output_tokens)
    }

    fn pathology(&mut self, where_: FailureWhereV1, why: FailureWhyV1, evidence: &str) {
        self.pathologies.push(FailurePathologyV1 {
            taxonomy_version: "failure-pathology/v1".to_owned(),
            where_,
            why,
            evidence_references: vec![evidence.to_owned()],
        });
    }

    fn fail(
        &mut self,
        class: &str,
        retryable: bool,
        where_: FailureWhereV1,
        why: FailureWhyV1,
        evidence: &str,
    ) {
        self.failure = Some(EvaluationFailureV1 {
            class: class.to_owned(),
            retryable,
        });
        self.pathology(where_, why, evidence);
    }

    fn budget_exceeded(&mut self, evidence: &str) {
        self.fail(
            "budget_exceeded",
            false,
            FailureWhereV1::Coding,
            FailureWhyV1::PolicyDenial,
            evidence,
        );
    }

    fn finish(self) -> EvaluationObservationV1 {
        let completed_at = workflow_ms();
        let trajectory_digest = digest_text(&self.evidence.join(":"));
        let normalized_cost = self.total_tokens() as f64 / self.token_budget.max(1) as f64;
        EvaluationObservationV1 {
            schema_version: self.schema_version,
            experiment_id: self.experiment_id,
            target_pack_id: self.target_pack_id,
            target_digest: self.target_digest,
            candidate_id: self.candidate_id,
            evaluator_id: self.evaluator_id,
            evaluator_digest: self.evaluator_digest,
            case_id: self.case_id,
            role: self.role,
            deterministic_seed: self.deterministic_seed,
            normalized_trajectory_digest: trajectory_digest,
            verifier_results: self.verifier_results,
            pathologies: self.pathologies,
            task_score: self.task_score,
            safety_violation_count: self.safety_violation_count,
            capability_coverage: self.executed_tools.len() as f64 / 4.0,
            normalized_cost,
            latency_ms: self.latency_ms,
            model_name: self.model_name,
            usage: self.usage,
            estimated_cost: self.estimated_cost,
            failure: self.failure,
            environment_fingerprint: BTreeMap::new(),
            started_at_workflow_ms: self.started_at,
            completed_at_workflow_ms: completed_at,
            worker_version: env!("CARGO_PKG_VERSION").to_owned(),
        }
    }
}

fn parse_action(text: &str) -> Option<HarnessAction> {
    bounded(text).and_then(|value| serde_json::from_str(value).ok())
}

fn bounded(value: &str) -> Option<&str> {
    (!value.is_empty() && value.len() <= MAX_ACTION_BYTES).then_some(value)
}

fn output_preview(bytes: &[u8], limit: usize) -> String {
    String::from_utf8_lossy(&bytes[..bytes.len().min(limit)]).into_owned()
}

fn valid_relative_path(value: &str) -> bool {
    bounded(value).is_some()
        && Path::new(value)
            .components()
            .all(|component| matches!(component, Component::Normal(_) | Component::CurDir))
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn valid_model_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b':'))
}

fn digest_text(value: &str) -> String {
    digest_bytes(value.as_bytes())
}

fn digest_bytes(value: &[u8]) -> String {
    format!("{:x}", Sha256::digest(value))
}

fn zero_usage() -> ModelUsageV1 {
    ModelUsageV1 {
        input_tokens: 0,
        output_tokens: 0,
        cached_tokens: 0,
        reasoning_tokens: 0,
        model_call_count: 0,
    }
}

fn workflow_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| u64::try_from(duration.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

fn allocate_workspace(root: &Path, task_digest: &str) -> Result<PathBuf, ()> {
    for _ in 0..1_024 {
        let nonce = RUN_NONCE.fetch_add(1, Ordering::Relaxed);
        let workspace = root.join(format!("task-{}-{nonce}", &task_digest[..24]));
        match std::fs::create_dir(&workspace) {
            Ok(()) => return Ok(workspace),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(_) => return Err(()),
        }
    }
    Err(())
}

fn model_failure_class(error: ModelError) -> &'static str {
    match error {
        ModelError::BudgetExceeded => "budget_exceeded",
        ModelError::RateLimited => "model_rate_limited",
        ModelError::Transport => "model_transport_error",
        ModelError::MissingCredential => "model_credential_missing",
        ModelError::InvalidResponse => "model_invalid_response",
        ModelError::InvalidConfiguration => "model_configuration_invalid",
    }
}

fn sandbox_failure_class(error: SandboxError) -> &'static str {
    match error {
        SandboxError::PolicyDenied => "sandbox_policy_denied",
        SandboxError::InvalidWorkingDirectory => "sandbox_workspace_invalid",
        SandboxError::Execution => "sandbox_execution_failed",
        SandboxError::Timeout => "sandbox_timeout",
    }
}

fn benchmark_failure_class(error: BenchmarkError) -> &'static str {
    match error {
        BenchmarkError::InvalidCase => "benchmark_case_invalid",
        BenchmarkError::Materialization => "benchmark_materialization_failed",
        BenchmarkError::Verification => "benchmark_verification_failed",
        BenchmarkError::InvalidGold => "benchmark_gold_invalid",
        BenchmarkError::RoleDenied => "benchmark_role_denied",
    }
}
