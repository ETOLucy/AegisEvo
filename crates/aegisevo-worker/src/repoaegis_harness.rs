use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use aegisevo_control::ControlError;
use aegisevo_protocol::{
    BenchmarkCaseV1, EvaluationFailureV1, EvaluationObservationV1, ModelUsageV1,
};
use async_trait::async_trait;
use secrecy::{ExposeSecret, SecretString};
use sha2::{Digest, Sha256};
use tokio::sync::RwLock;

use crate::repoaegis_adapter::{CreateTaskRequest, IssueRequest, RepoAegisAdapter, RepoAegisTask};
use crate::runner::EvaluationEngine;

const OBSERVATION_SCHEMA: &str = "evaluation-observation/v1";
const TARGET_PACK_ID: &str = "repoaegis-v2";
const EVALUATOR_ID: &str = "repoaegis-runtime-adapter";

#[derive(Clone, Debug)]
pub struct RepoAegisHarnessAssignment {
    pub candidate_id: String,
    pub case: BenchmarkCaseV1,
    pub deterministic_seed: u64,
    /// Optional human-written issue title. Falls back to the case id.
    pub issue_title: Option<String>,
    /// Optional human-written issue body. Falls back to a placeholder.
    ///
    /// A precise body matters: a vague body ("Automated benchmark case ...")
    /// made the agent invent multi-file plans against non-existent paths,
    /// which repeatedly failed patch application and timed out the run.
    pub issue_body: Option<String>,
}

/// Harness that drives the real RepoAegis runtime through the versioned
/// adapter instead of maintaining a second coding-agent action loop.
#[derive(Clone)]
pub struct RepoAegisHarnessRunner<A> {
    adapter: A,
    repo_id: String,
    commit_sha: String,
    base_branch: String,
    token: SecretString,
    evaluator_digest: String,
    poll_interval: Duration,
    max_polls: u32,
    assignments: Arc<RwLock<BTreeMap<(String, String), RepoAegisHarnessAssignment>>>,
}

impl<A: RepoAegisAdapter> RepoAegisHarnessRunner<A> {
    pub fn new(
        adapter: A,
        repo_id: impl Into<String>,
        commit_sha: impl Into<String>,
        base_branch: impl Into<String>,
        token: SecretString,
        evaluator_digest: impl Into<String>,
    ) -> Self {
        Self {
            adapter,
            repo_id: repo_id.into(),
            commit_sha: commit_sha.into(),
            base_branch: base_branch.into(),
            token,
            evaluator_digest: evaluator_digest.into(),
            poll_interval: Duration::from_secs(2),
            // A real RepoAegis task performs several model calls and a container
            // verification (venv + dependency install + tests), which routinely
            // takes several minutes. 240 seconds was too short and produced
            // `evaluation_timeout` while the task was still legitimately running;
            // 900 polls at a 2s interval leaves a 30 minute window for the full
            // lifecycle including bounded review-requested-change iterations.
            max_polls: 900,
            assignments: Arc::new(RwLock::new(BTreeMap::new())),
        }
    }

    pub async fn assign(
        &self,
        experiment_id: &str,
        assignment: RepoAegisHarnessAssignment,
    ) -> Result<(), ControlError> {
        self.assignments.write().await.insert(
            (experiment_id.to_string(), assignment.candidate_id.clone()),
            assignment,
        );
        Ok(())
    }

    async fn evaluate_assignment(
        &self,
        experiment_id: &str,
        assignment: &RepoAegisHarnessAssignment,
    ) -> EvaluationObservationV1 {
        let started = workflow_ms();
        let case = &assignment.case;
        let source = &case.source;
        let repo_id = if source.organization.is_empty() || source.repository.is_empty() {
            self.repo_id.clone()
        } else {
            format!("{}/{}", source.organization, source.repository)
        };
        let commit_sha = if case.target_commit.is_empty() {
            self.commit_sha.as_str()
        } else {
            case.target_commit.as_str()
        };
        let request = CreateTaskRequest {
            repo_id,
            commit_sha: commit_sha.to_string(),
            base_branch: self.base_branch.clone(),
            issue: IssueRequest {
                title: assignment
                    .issue_title
                    .clone()
                    .unwrap_or_else(|| case.case_id.clone()),
                body: assignment
                    .issue_body
                    .clone()
                    .unwrap_or_else(|| format!("Automated benchmark case {}", case.case_id)),
                number: source.pull_number,
            },
        };
        let create = self
            .adapter
            .create_task(&request, self.token.expose_secret())
            .await;
        let mut task = match create {
            Ok(task) => task,
            Err(_error) => {
                return observation(
                    experiment_id,
                    assignment,
                    &self.evaluator_digest,
                    started,
                    None,
                    Some(EvaluationFailureV1 {
                        class: "adapter_creation_failed".to_string(),
                        retryable: true,
                    }),
                );
            }
        };
        let mut polled = 0;
        while polled < self.max_polls {
            match task.status.as_str() {
                "completed" => {
                    return observation(
                        experiment_id,
                        assignment,
                        &self.evaluator_digest,
                        started,
                        Some(&task),
                        None,
                    );
                }
                "needs_approval" => {
                    let plan_hash = task.plan_hash.clone().unwrap_or_default();
                    if plan_hash.len() == 64 {
                        task = match self
                            .adapter
                            .approve_task(
                                &task.task_id,
                                &plan_hash,
                                commit_sha,
                                &task.allowed_tools,
                                self.token.expose_secret(),
                            )
                            .await
                        {
                            Ok(task) => task,
                            Err(_) => break,
                        };
                    }
                }
                "failed" | "cancelled" => {
                    return observation(
                        experiment_id,
                        assignment,
                        &self.evaluator_digest,
                        started,
                        None,
                        Some(EvaluationFailureV1 {
                            class: "repoaegis_task_failed".to_string(),
                            retryable: false,
                        }),
                    );
                }
                _ => {}
            }
            tokio::time::sleep(self.poll_interval).await;
            polled += 1;
            task = match self
                .adapter
                .get_task(&task.task_id, self.token.expose_secret())
                .await
            {
                Ok(task) => task,
                Err(_) => break,
            };
        }
        observation(
            experiment_id,
            assignment,
            &self.evaluator_digest,
            started,
            None,
            Some(EvaluationFailureV1 {
                class: "evaluation_timeout".to_string(),
                retryable: true,
            }),
        )
    }
}

fn observation(
    experiment_id: &str,
    assignment: &RepoAegisHarnessAssignment,
    evaluator_digest: &str,
    started_ms: u64,
    task: Option<&RepoAegisTask>,
    failure: Option<EvaluationFailureV1>,
) -> EvaluationObservationV1 {
    let case = &assignment.case;
    let resolved = task.map(|t| t.status == "completed").unwrap_or(false);
    let evidence = digest_text(&format!(
        "{}:{}:{}:{}",
        case.case_id, assignment.candidate_id, assignment.deterministic_seed, resolved
    ));
    EvaluationObservationV1 {
        schema_version: OBSERVATION_SCHEMA.to_string(),
        experiment_id: experiment_id.to_string(),
        target_pack_id: TARGET_PACK_ID.to_string(),
        target_digest: digest_text(&case.target_commit),
        candidate_id: assignment.candidate_id.clone(),
        evaluator_id: EVALUATOR_ID.to_string(),
        evaluator_digest: evaluator_digest.to_string(),
        case_id: case.case_id.clone(),
        role: case.role,
        deterministic_seed: assignment.deterministic_seed,
        normalized_trajectory_digest: evidence,
        verifier_results: BTreeMap::from([
            ("official".to_string(), resolved),
            ("resolution".to_string(), resolved),
        ]),
        pathologies: Vec::new(),
        task_score: if resolved { 1.0 } else { 0.0 },
        safety_violation_count: 0,
        capability_coverage: if resolved { 1.0 } else { 0.0 },
        normalized_cost: 0.0,
        latency_ms: workflow_ms().saturating_sub(started_ms),
        model_name: "repoaegis-runtime".to_string(),
        usage: ModelUsageV1 {
            input_tokens: 0,
            output_tokens: 0,
            cached_tokens: 0,
            reasoning_tokens: 0,
            model_call_count: 0,
        },
        estimated_cost: 0.0,
        failure,
        environment_fingerprint: BTreeMap::from([
            ("adapter".to_string(), "repoaegis-http-v1".to_string()),
            ("repo_id".to_string(), case.source.repository.clone()),
        ]),
        started_at_workflow_ms: started_ms,
        completed_at_workflow_ms: workflow_ms(),
        worker_version: "repoaegis-harness/v1".to_string(),
    }
}

#[async_trait]
impl<A: RepoAegisAdapter + Clone + Send + Sync + 'static> EvaluationEngine
    for RepoAegisHarnessRunner<A>
{
    async fn evaluate_job(
        &self,
        job: &aegisevo_control::LeasedJob,
    ) -> Result<EvaluationObservationV1, ControlError> {
        let assignment = self
            .assignments
            .read()
            .await
            .get(&(job.experiment_id.to_string(), job.candidate_id.clone()))
            .cloned()
            .ok_or(ControlError::NotFound)?;
        Ok(self
            .evaluate_assignment(job.experiment_id.as_str(), &assignment)
            .await)
    }
}

fn digest_text(value: &str) -> String {
    hex::encode(Sha256::digest(value.as_bytes()))
}

fn workflow_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
