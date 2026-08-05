// Live joint demo: AegisEvo drives the real RepoAegis runtime through the
// versioned adapter and records the governed evaluation observation.
//
// Run against the local RepoAegis compose stack:
//   cargo run -p aegisevo-worker --example repoaegis_demo -- <api-url> <token> <outfile>

use aegisevo_control::{ExperimentId, JobId, LeaseToken, LeasedJob, TenantId, WorkerId};
use aegisevo_protocol::{
    BenchmarkActionV1, BenchmarkCaseV1, BenchmarkContentDigestsV1, BenchmarkSourceV1,
    BenchmarkToolV1, EvaluationCaseRoleV1,
};
use aegisevo_worker::{
    EvaluationEngine, HttpRepoAegisAdapter, RepoAegisHarnessAssignment, RepoAegisHarnessRunner,
};
use secrecy::SecretString;
use time::OffsetDateTime;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("usage: repoaegis_demo <api-url> <token> <outfile>");
        std::process::exit(2);
    }
    let api_url = &args[1];
    let token = SecretString::from(args[2].clone());
    let outfile = &args[3];

    let repo_id = "ETOLucy/RepoAegis";
    let commit_sha = "852eda6ad3c839e586efe8bd8422b36fad48e148";

    let adapter = HttpRepoAegisAdapter::new(api_url);
    let runner = RepoAegisHarnessRunner::new(
        adapter,
        repo_id,
        commit_sha,
        "main",
        token,
        "demo-evaluator-digest",
    );

    // The demo case must be a well-specified, verifiable task. A vague issue
    // body made the agent invent multi-file plans against non-existent paths
    // (for example BENCHMARK_GUIDE.md), which repeatedly failed patch
    // application and eventually timed out. This case mirrors the locally
    // verified live task: one plain-text paragraph at docs/usage.md, with
    // acceptance criteria the agent can satisfy deterministically.
    let case = BenchmarkCaseV1 {
        schema_version: "benchmark-case/v1".to_string(),
        benchmark_id: "joint-live-demo".to_string(),
        case_id: "add-usage-guide".to_string(),
        role: EvaluationCaseRoleV1::Development,
        source: BenchmarkSourceV1 {
            organization: "ETOLucy".to_string(),
            repository: "RepoAegis".to_string(),
            pull_number: 1001,
            language: "python".to_string(),
        },
        target_commit: commit_sha.to_string(),
        platform: "linux".to_string(),
        setup_actions: Vec::new(),
        official_test: BenchmarkActionV1 {
            tool: BenchmarkToolV1::Cargo,
            arguments: vec!["test".to_string()],
        },
        test_patch: String::new(),
        gold_patch: String::new(),
        content_digests: BenchmarkContentDigestsV1 {
            target_commit: commit_sha.to_string(),
            test_patch: "b".repeat(64),
            gold_patch: "c".repeat(64),
        },
    };

    let candidate_id = "cand_live_demo".to_string();
    let experiment_id = ExperimentId::parse(format!("exp_{}", "a".repeat(32)))?;
    let job = LeasedJob {
        tenant_id: TenantId::parse(format!("ten_{}", "b".repeat(32)))?,
        job_id: JobId::parse(format!("job_{}", "c".repeat(32)))?,
        experiment_id: experiment_id.clone(),
        candidate_id: candidate_id.clone(),
        worker_id: WorkerId::parse(format!("wrk_{}", "d".repeat(32)))?,
        fencing_token: LeaseToken(1),
        version: 1,
        lease_expires_at: OffsetDateTime::now_utc() + time::Duration::seconds(300),
    };

    runner
        .assign(
            experiment_id.as_str(),
            RepoAegisHarnessAssignment {
                candidate_id: candidate_id.clone(),
                case,
                deterministic_seed: 17,
                issue_title: Some("Add a usage guide document".to_string()),
                issue_body: Some(
                    "Create docs/usage.md with a short usage summary for RepoAegis (one paragraph, plain text)."
                        .to_string(),
                ),
            },
        )
        .await
        .expect("assign");

    let observation = runner.evaluate_job(&job).await?;
    let serialized = serde_json::to_string_pretty(&observation)?;
    std::fs::write(outfile, &serialized)?;
    println!("observation written to {outfile}");
    println!("{serialized}");
    Ok(())
}
