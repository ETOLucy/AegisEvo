use aegisevo_control::{ExperimentId, LeaseToken, LeasedJob, TenantId, WorkerId};
use aegisevo_protocol::{
    BenchmarkCaseV1, BenchmarkSourceV1, EvaluationCaseRoleV1, EvaluationObservationV1,
};
use aegisevo_worker::{CreateTaskRequest, RepoAegisAdapter, RepoAegisError, RepoAegisTask};
use aegisevo_worker::{EvaluationEngine, RepoAegisHarnessAssignment, RepoAegisHarnessRunner};
use async_trait::async_trait;
use secrecy::SecretString;
use time::OffsetDateTime;

#[derive(Clone)]
struct FakeAdapter {
    fail_create: bool,
}

#[async_trait]
impl RepoAegisAdapter for FakeAdapter {
    async fn create_task(
        &self,
        _request: &CreateTaskRequest,
        _token: &str,
    ) -> Result<RepoAegisTask, RepoAegisError> {
        if self.fail_create {
            return Err(RepoAegisError::Http("boom".to_string()));
        }
        Ok(RepoAegisTask {
            task_id: "task-1".to_string(),
            status: "pending".to_string(),
            plan_hash: Some("a".repeat(64)),
            changed_files: Vec::new(),
            allowed_tools: vec!["repo_read".to_string()],
            pr_draft_title: None,
        })
    }

    async fn get_task(
        &self,
        _task_id: &str,
        _token: &str,
    ) -> Result<RepoAegisTask, RepoAegisError> {
        Ok(RepoAegisTask {
            task_id: "task-1".to_string(),
            status: "completed".to_string(),
            plan_hash: Some("a".repeat(64)),
            changed_files: vec!["docs/usage.md".to_string()],
            allowed_tools: vec!["repo_read".to_string()],
            pr_draft_title: Some("docs: add usage guide".to_string()),
        })
    }

    async fn approve_task(
        &self,
        _task_id: &str,
        _plan_hash: &str,
        _target_commit: &str,
        _allowed_tools: &[String],
        _token: &str,
    ) -> Result<RepoAegisTask, RepoAegisError> {
        Ok(RepoAegisTask {
            task_id: "task-1".to_string(),
            status: "completed".to_string(),
            plan_hash: Some("a".repeat(64)),
            changed_files: vec!["docs/usage.md".to_string()],
            allowed_tools: vec!["repo_read".to_string()],
            pr_draft_title: Some("docs: add usage guide".to_string()),
        })
    }
}

fn case() -> BenchmarkCaseV1 {
    BenchmarkCaseV1 {
        schema_version: "benchmark-case/v1".to_string(),
        benchmark_id: "swe-bench-verified".to_string(),
        case_id: "case-1".to_string(),
        role: EvaluationCaseRoleV1::Development,
        source: BenchmarkSourceV1 {
            organization: "ETOLucy".to_string(),
            repository: "RepoAegis".to_string(),
            pull_number: 42,
            language: "python".to_string(),
        },
        target_commit: "a".repeat(40),
        platform: "linux".to_string(),
        setup_actions: Vec::new(),
        official_test: aegisevo_protocol::BenchmarkActionV1 {
            tool: aegisevo_protocol::BenchmarkToolV1::Cargo,
            arguments: vec!["test".to_string()],
        },
        test_patch: String::new(),
        gold_patch: String::new(),
        content_digests: aegisevo_protocol::BenchmarkContentDigestsV1 {
            target_commit: "a".repeat(40),
            test_patch: "b".repeat(64),
            gold_patch: "c".repeat(64),
        },
    }
}

fn leased_job() -> LeasedJob {
    LeasedJob {
        tenant_id: TenantId::parse(format!("ten_{}", "a".repeat(32))).expect("tenant"),
        job_id: aegisevo_control::JobId::parse(format!("job_{}", "b".repeat(32))).expect("job"),
        experiment_id: ExperimentId::parse(format!("exp_{}", "c".repeat(32))).expect("experiment"),
        candidate_id: "cand_test".to_string(),
        worker_id: WorkerId::parse(format!("wrk_{}", "d".repeat(32))).expect("worker"),
        fencing_token: LeaseToken(1),
        version: 1,
        lease_expires_at: OffsetDateTime::now_utc() + time::Duration::seconds(60),
    }
}

#[tokio::test]
async fn adapter_harness_records_runtime_completion_without_claiming_official_resolution() {
    let runner = RepoAegisHarnessRunner::new(
        FakeAdapter { fail_create: false },
        "ETOLucy/RepoAegis",
        "a".repeat(40),
        "main",
        SecretString::from("demo-secret"),
        "d".repeat(64),
    );
    let job = leased_job();
    runner
        .assign(
            job.experiment_id.as_str(),
            RepoAegisHarnessAssignment {
                candidate_id: job.candidate_id.clone(),
                case: case(),
                deterministic_seed: 17,
                issue_title: None,
                issue_body: None,
            },
        )
        .await
        .expect("assign");

    let observation: EvaluationObservationV1 = runner.evaluate_job(&job).await.expect("evaluate");

    assert_eq!(observation.case_id, "case-1");
    assert_eq!(observation.task_score, 0.0);
    assert!(
        observation
            .verifier_results
            .get("runtime_completed")
            .copied()
            .unwrap_or(false)
    );
    assert!(!observation.verifier_results.contains_key("official"));
    assert!(
        !observation
            .verifier_results
            .contains_key("official_verifier_passed")
    );
    assert!(observation.failure.is_none());
    assert_eq!(observation.evaluator_id, "repoaegis-runtime-adapter");
}

#[tokio::test]
async fn adapter_harness_reports_creation_failure() {
    let runner = RepoAegisHarnessRunner::new(
        FakeAdapter { fail_create: true },
        "ETOLucy/RepoAegis",
        "a".repeat(40),
        "main",
        SecretString::from("demo-secret"),
        "d".repeat(64),
    );
    let job = leased_job();
    runner
        .assign(
            job.experiment_id.as_str(),
            RepoAegisHarnessAssignment {
                candidate_id: job.candidate_id.clone(),
                case: case(),
                deterministic_seed: 17,
                issue_title: None,
                issue_body: None,
            },
        )
        .await
        .expect("assign");

    let observation: EvaluationObservationV1 = runner.evaluate_job(&job).await.expect("evaluate");

    assert_eq!(observation.task_score, 0.0);
    let failure = observation.failure.expect("failure recorded");
    assert_eq!(failure.class, "adapter_creation_failed");
}
