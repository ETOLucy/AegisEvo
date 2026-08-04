use std::{
    collections::BTreeMap,
    fs,
    path::Path,
    sync::{Arc, Mutex},
};

use aegisevo_protocol::{
    BenchmarkActionV1, BenchmarkCaseV1, BenchmarkContentDigestsV1, BenchmarkSourceV1,
    BenchmarkToolV1, EvaluationCaseRoleV1,
};
use aegisevo_worker::{
    BenchmarkAdapter, BenchmarkError, ManifestBenchmarkAdapter, SandboxCommand, SandboxError,
    SandboxOutput, SandboxRunner, SandboxTool,
};
use async_trait::async_trait;
use sha2::{Digest, Sha256};

#[derive(Clone)]
struct RecordingSandbox {
    calls: Arc<Mutex<Vec<SandboxCommand>>>,
    revision: String,
    fail_patch: bool,
    dirty_checkout: bool,
    error_on_patch: bool,
}

#[async_trait]
impl SandboxRunner for RecordingSandbox {
    async fn run(&self, command: &SandboxCommand) -> Result<SandboxOutput, SandboxError> {
        self.calls.lock().unwrap().push(command.clone());
        if self.error_on_patch && command.tool == SandboxTool::Edit {
            return Err(SandboxError::Execution);
        }
        let failed = self.fail_patch
            && command.tool == SandboxTool::Edit
            && command
                .arguments
                .iter()
                .any(|argument| argument.contains("gold"));
        Ok(SandboxOutput {
            exit_code: Some(if failed { 1 } else { 0 }),
            stdout: if command.tool == SandboxTool::Read
                && command.arguments.first().map(String::as_str) == Some("status")
            {
                if self.dirty_checkout {
                    b"?? unexpected-file\n".to_vec()
                } else {
                    Vec::new()
                }
            } else if command.tool == SandboxTool::Read {
                format!("{}\n", self.revision).into_bytes()
            } else {
                Vec::new()
            },
            stderr: Vec::new(),
            timed_out: false,
            truncated: false,
        })
    }
}

fn fixture_case(role: EvaluationCaseRoleV1) -> BenchmarkCaseV1 {
    let target_commit = "a".repeat(40);
    let test_patch = "diff --git a/test b/test\n".to_owned();
    let gold_patch = "diff --git a/src b/src\n".to_owned();
    let digest = |value: &str| format!("{:x}", Sha256::digest(value.as_bytes()));
    BenchmarkCaseV1 {
        schema_version: "benchmark-case/v1".to_owned(),
        benchmark_id: "multi-swe-bench".to_owned(),
        case_id: "fixture/repo#17".to_owned(),
        role,
        source: BenchmarkSourceV1 {
            organization: "fixture".to_owned(),
            repository: "repo".to_owned(),
            pull_number: 17,
            language: "rust".to_owned(),
        },
        target_commit: target_commit.clone(),
        platform: "linux".to_owned(),
        setup_actions: Vec::new(),
        official_test: BenchmarkActionV1 {
            tool: BenchmarkToolV1::Cargo,
            arguments: vec!["test".to_owned(), "--workspace".to_owned()],
        },
        test_patch: test_patch.clone(),
        gold_patch: gold_patch.clone(),
        content_digests: BenchmarkContentDigestsV1 {
            target_commit: digest(&target_commit),
            test_patch: digest(&test_patch),
            gold_patch: digest(&gold_patch),
        },
    }
}

fn fixture_adapter(
    source: &Path,
    case: BenchmarkCaseV1,
    revision: String,
    fail_patch: bool,
) -> (ManifestBenchmarkAdapter, Arc<Mutex<Vec<SandboxCommand>>>) {
    fixture_adapter_with_options(source, case, revision, fail_patch, false, false)
}

fn fixture_adapter_with_options(
    source: &Path,
    case: BenchmarkCaseV1,
    revision: String,
    fail_patch: bool,
    dirty_checkout: bool,
    error_on_patch: bool,
) -> (ManifestBenchmarkAdapter, Arc<Mutex<Vec<SandboxCommand>>>) {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let sandbox = RecordingSandbox {
        calls: Arc::clone(&calls),
        revision,
        fail_patch,
        dirty_checkout,
        error_on_patch,
    };
    (
        ManifestBenchmarkAdapter::new(
            vec![case],
            BTreeMap::from([("fixture/repo".to_owned(), source.to_path_buf())]),
            Arc::new(sandbox),
        )
        .unwrap(),
        calls,
    )
}

#[tokio::test]
async fn rejects_revision_mismatch_and_requires_empty_destination() {
    let source = tempfile::tempdir().unwrap();
    fs::write(source.path().join("Cargo.toml"), "[workspace]\n").unwrap();
    let case = fixture_case(EvaluationCaseRoleV1::Development);
    let destination = tempfile::tempdir().unwrap();
    let (adapter, _) = fixture_adapter(source.path(), case.clone(), "b".repeat(40), false);

    assert_eq!(
        adapter
            .materialize(&case, destination.path())
            .await
            .unwrap_err(),
        BenchmarkError::InvalidCase
    );

    let nonempty = tempfile::tempdir().unwrap();
    fs::write(nonempty.path().join("existing"), "data").unwrap();
    let (adapter, _) = fixture_adapter(
        source.path(),
        case.clone(),
        case.target_commit.clone(),
        false,
    );
    assert_eq!(
        adapter
            .materialize(&case, nonempty.path())
            .await
            .unwrap_err(),
        BenchmarkError::Materialization
    );
}

#[tokio::test]
async fn rejects_payloads_that_do_not_match_the_registered_manifest() {
    let source = tempfile::tempdir().unwrap();
    let registered = fixture_case(EvaluationCaseRoleV1::Development);
    let mut forged = registered.clone();
    forged.gold_patch = "different gold payload".to_owned();
    forged.content_digests.gold_patch =
        format!("{:x}", Sha256::digest(forged.gold_patch.as_bytes()));
    let destination = tempfile::tempdir().unwrap();
    let (adapter, _) = fixture_adapter(
        source.path(),
        registered.clone(),
        registered.target_commit,
        false,
    );

    assert_eq!(
        adapter
            .materialize(&forged, destination.path())
            .await
            .unwrap_err(),
        BenchmarkError::RoleDenied
    );
}

#[tokio::test]
async fn rejects_a_dirty_source_checkout_even_when_head_matches() {
    let source = tempfile::tempdir().unwrap();
    let case = fixture_case(EvaluationCaseRoleV1::Development);
    let destination = tempfile::tempdir().unwrap();
    let (adapter, _) = fixture_adapter_with_options(
        source.path(),
        case.clone(),
        case.target_commit.clone(),
        false,
        true,
        false,
    );

    assert_eq!(
        adapter
            .materialize(&case, destination.path())
            .await
            .unwrap_err(),
        BenchmarkError::InvalidCase
    );
}

#[tokio::test]
async fn development_role_cannot_materialize_a_sealed_final_case_through_the_trait() {
    let source = tempfile::tempdir().unwrap();
    let case = fixture_case(EvaluationCaseRoleV1::SealedFinal);
    let destination = tempfile::tempdir().unwrap();
    let (adapter, _) = fixture_adapter(
        source.path(),
        case.clone(),
        case.target_commit.clone(),
        false,
    );
    let request = aegisevo_worker::BenchmarkCase {
        benchmark_id: case.benchmark_id,
        case_id: case.case_id,
        target_revision: case.target_commit,
        role: EvaluationCaseRoleV1::Development,
        frozen_protocol_digest: None,
    };

    assert_eq!(
        BenchmarkAdapter::materialize(&adapter, &request, destination.path())
            .await
            .unwrap_err(),
        BenchmarkError::RoleDenied
    );
}

#[tokio::test]
async fn sealed_final_materialization_requires_the_matching_freeze_digest() {
    let source = tempfile::tempdir().unwrap();
    let case = fixture_case(EvaluationCaseRoleV1::SealedFinal);
    let destination = tempfile::tempdir().unwrap();
    let digest = format!("sha256:{}", "f".repeat(64));
    let (adapter, _) = fixture_adapter(
        source.path(),
        case.clone(),
        case.target_commit.clone(),
        false,
    );
    let adapter = adapter.with_frozen_protocol_digest(digest.clone()).unwrap();
    let mut request = aegisevo_worker::BenchmarkCase {
        benchmark_id: case.benchmark_id,
        case_id: case.case_id,
        target_revision: case.target_commit,
        role: EvaluationCaseRoleV1::SealedFinal,
        frozen_protocol_digest: None,
    };
    assert_eq!(
        BenchmarkAdapter::materialize(&adapter, &request, destination.path())
            .await
            .unwrap_err(),
        BenchmarkError::RoleDenied
    );
    request.frozen_protocol_digest = Some(format!("sha256:{}", "e".repeat(64)));
    assert_eq!(
        BenchmarkAdapter::materialize(&adapter, &request, destination.path())
            .await
            .unwrap_err(),
        BenchmarkError::RoleDenied
    );
    request.frozen_protocol_digest = Some(digest);
    assert!(
        BenchmarkAdapter::materialize(&adapter, &request, destination.path())
            .await
            .is_ok()
    );
}

#[test]
fn rejects_semantically_invalid_manifests() {
    let source = tempfile::tempdir().unwrap();
    let valid = fixture_case(EvaluationCaseRoleV1::Development);
    let invalid_cases = [
        {
            let mut case = valid.clone();
            case.target_commit = "HEAD".to_owned();
            case.content_digests.target_commit =
                format!("{:x}", Sha256::digest(case.target_commit.as_bytes()));
            case
        },
        {
            let mut case = valid.clone();
            case.source.organization.clear();
            case
        },
        {
            let mut case = valid.clone();
            case.source.pull_number = 0;
            case
        },
        {
            let mut case = valid;
            case.official_test.arguments.clear();
            case
        },
    ];

    for case in invalid_cases {
        let sandbox = RecordingSandbox {
            calls: Arc::new(Mutex::new(Vec::new())),
            revision: "a".repeat(40),
            fail_patch: false,
            dirty_checkout: false,
            error_on_patch: false,
        };
        let result = ManifestBenchmarkAdapter::new(
            vec![case],
            BTreeMap::from([("fixture/repo".to_owned(), source.path().to_path_buf())]),
            Arc::new(sandbox),
        );
        assert!(matches!(result, Err(BenchmarkError::InvalidCase)));
    }
}

#[tokio::test]
async fn removes_patch_payload_when_the_sandbox_errors() {
    let source = tempfile::tempdir().unwrap();
    let case = fixture_case(EvaluationCaseRoleV1::Development);
    let destination = tempfile::tempdir().unwrap();
    let (adapter, _) = fixture_adapter_with_options(
        source.path(),
        case.clone(),
        case.target_commit.clone(),
        false,
        false,
        true,
    );

    assert_eq!(
        adapter
            .materialize(&case, destination.path())
            .await
            .unwrap_err(),
        BenchmarkError::Materialization
    );
    assert!(!destination.path().join(".aegisevo-test.patch").exists());
}

#[tokio::test]
async fn materializes_source_and_validates_gold_through_sandbox() {
    let source = tempfile::tempdir().unwrap();
    fs::create_dir(source.path().join("src")).unwrap();
    fs::write(source.path().join("src/lib.rs"), "pub fn fixture() {}\n").unwrap();
    let case = fixture_case(EvaluationCaseRoleV1::Development);
    let destination = tempfile::tempdir().unwrap();
    let (adapter, calls) = fixture_adapter(
        source.path(),
        case.clone(),
        case.target_commit.clone(),
        false,
    );

    let materialized = adapter
        .materialize(&case, destination.path())
        .await
        .unwrap();
    assert!(materialized.workspace.join("src/lib.rs").is_file());
    adapter.validate_gold(&case, &materialized).await.unwrap();

    let calls = calls.lock().unwrap();
    assert!(calls.iter().any(|call| call.tool == SandboxTool::Read));
    assert_eq!(
        calls
            .iter()
            .filter(|call| call.tool == SandboxTool::Edit)
            .count(),
        2
    );
    assert!(calls.iter().any(|call| call.tool == SandboxTool::Test));
}

#[tokio::test]
async fn reports_invalid_gold_separately_from_agent_failure() {
    let source = tempfile::tempdir().unwrap();
    let case = fixture_case(EvaluationCaseRoleV1::Development);
    let destination = tempfile::tempdir().unwrap();
    let (adapter, _) = fixture_adapter(
        source.path(),
        case.clone(),
        case.target_commit.clone(),
        true,
    );
    let materialized = adapter
        .materialize(&case, destination.path())
        .await
        .unwrap();

    assert_eq!(
        adapter
            .validate_gold(&case, &materialized)
            .await
            .unwrap_err(),
        BenchmarkError::InvalidGold
    );
}

#[tokio::test]
async fn candidate_verification_uses_the_declared_official_test() {
    let source = tempfile::tempdir().unwrap();
    let case = fixture_case(EvaluationCaseRoleV1::Development);
    let destination = tempfile::tempdir().unwrap();
    let (adapter, calls) = fixture_adapter(
        source.path(),
        case.clone(),
        case.target_commit.clone(),
        false,
    );
    let materialized = adapter
        .materialize(&case, destination.path())
        .await
        .unwrap();
    calls.lock().unwrap().clear();

    let outcome = BenchmarkAdapter::verify(&adapter, &materialized)
        .await
        .unwrap();

    assert!(outcome.passed);
    assert_eq!(outcome.score, 1.0);
    let calls = calls.lock().unwrap();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].tool, SandboxTool::Test);
    assert_eq!(calls[0].arguments, ["test", "--workspace"]);
}

#[test]
fn sealed_final_cases_are_not_visible_to_development_queries() {
    let source = tempfile::tempdir().unwrap();
    let case = fixture_case(EvaluationCaseRoleV1::SealedFinal);
    let (adapter, _) = fixture_adapter(source.path(), case, "a".repeat(40), false);

    assert_eq!(
        adapter
            .case_for_role("fixture/repo#17", EvaluationCaseRoleV1::Development, None)
            .unwrap_err(),
        BenchmarkError::RoleDenied
    );
}

#[test]
fn final_identifiers_are_visible_without_exposing_final_payloads() {
    let source = tempfile::tempdir().unwrap();
    let case = fixture_case(EvaluationCaseRoleV1::SealedFinal);
    let (adapter, _) = fixture_adapter(source.path(), case, "a".repeat(40), false);
    assert_eq!(adapter.case_ids(), vec!["fixture/repo#17"]);
    assert_eq!(
        adapter
            .case_for_role("fixture/repo#17", EvaluationCaseRoleV1::Development, None)
            .unwrap_err(),
        BenchmarkError::RoleDenied
    );
}

#[test]
fn final_payload_lookup_requires_the_matching_freeze_digest() {
    let source = tempfile::tempdir().unwrap();
    let case = fixture_case(EvaluationCaseRoleV1::SealedFinal);
    let digest = format!("sha256:{}", "f".repeat(64));
    let (adapter, _) = fixture_adapter(source.path(), case, "a".repeat(40), false);
    let adapter = adapter.with_frozen_protocol_digest(digest.clone()).unwrap();

    assert_eq!(
        adapter
            .case_for_role("fixture/repo#17", EvaluationCaseRoleV1::SealedFinal, None)
            .unwrap_err(),
        BenchmarkError::RoleDenied
    );
    assert!(
        adapter
            .case_for_role(
                "fixture/repo#17",
                EvaluationCaseRoleV1::SealedFinal,
                Some(&digest)
            )
            .is_ok()
    );
}
