use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use aegisevo_protocol::{BenchmarkActionV1, BenchmarkCaseV1, EvaluationCaseRoleV1};
use async_trait::async_trait;
use sha2::{Digest, Sha256};

use crate::{
    BenchmarkAdapter, BenchmarkCase, BenchmarkError, MaterializedCase, SandboxCommand,
    SandboxRunner, SandboxTool, VerifierOutcome,
};

const COMMAND_TIMEOUT_MS: u64 = 120_000;
const OUTPUT_LIMIT_BYTES: usize = 1_048_576;

pub struct ManifestBenchmarkAdapter {
    cases: BTreeMap<String, BenchmarkCaseV1>,
    source_checkouts: BTreeMap<String, PathBuf>,
    sandbox: Arc<dyn SandboxRunner>,
    frozen_protocol_digest: Option<String>,
}

#[async_trait]
impl BenchmarkAdapter for ManifestBenchmarkAdapter {
    async fn materialize(
        &self,
        requested: &BenchmarkCase,
        destination: &Path,
    ) -> Result<MaterializedCase, BenchmarkError> {
        let case = self
            .cases
            .get(&requested.case_id)
            .ok_or(BenchmarkError::InvalidCase)?;
        if case.benchmark_id != requested.benchmark_id
            || case.target_commit != requested.target_revision
        {
            return Err(BenchmarkError::InvalidCase);
        }
        if case.role != requested.role {
            return Err(BenchmarkError::RoleDenied);
        }
        if case.role == EvaluationCaseRoleV1::SealedFinal
            && requested.frozen_protocol_digest.as_deref() != self.frozen_protocol_digest.as_deref()
        {
            return Err(BenchmarkError::RoleDenied);
        }
        if case.role == EvaluationCaseRoleV1::SealedFinal && self.frozen_protocol_digest.is_none() {
            return Err(BenchmarkError::RoleDenied);
        }
        ManifestBenchmarkAdapter::materialize(self, case, destination).await
    }

    async fn verify(
        &self,
        materialized: &MaterializedCase,
    ) -> Result<VerifierOutcome, BenchmarkError> {
        let case = self
            .cases
            .get(&materialized.case_id)
            .ok_or(BenchmarkError::InvalidCase)?;
        if case.benchmark_id != materialized.benchmark_id {
            return Err(BenchmarkError::InvalidCase);
        }
        let output = run_action(
            self.sandbox.as_ref(),
            &materialized.workspace,
            &case.official_test,
        )
        .await
        .map_err(|_| BenchmarkError::Verification)?;
        let passed = output.exit_code == Some(0);
        Ok(VerifierOutcome {
            passed,
            score: if passed { 1.0 } else { 0.0 },
        })
    }
}

impl ManifestBenchmarkAdapter {
    pub fn new(
        cases: Vec<BenchmarkCaseV1>,
        source_checkouts: BTreeMap<String, PathBuf>,
        sandbox: Arc<dyn SandboxRunner>,
    ) -> Result<Self, BenchmarkError> {
        let mut indexed = BTreeMap::new();
        for case in cases {
            validate_case(&case)?;
            if indexed.insert(case.case_id.clone(), case).is_some() {
                return Err(BenchmarkError::InvalidCase);
            }
        }
        if indexed.is_empty() {
            return Err(BenchmarkError::InvalidCase);
        }
        Ok(Self {
            cases: indexed,
            source_checkouts,
            sandbox,
            frozen_protocol_digest: None,
        })
    }

    pub fn with_frozen_protocol_digest(mut self, digest: String) -> Result<Self, BenchmarkError> {
        if !is_canonical_digest(&digest) {
            return Err(BenchmarkError::InvalidCase);
        }
        self.frozen_protocol_digest = Some(digest);
        Ok(self)
    }

    pub fn case_for_role(
        &self,
        case_id: &str,
        role: EvaluationCaseRoleV1,
        frozen_protocol_digest: Option<&str>,
    ) -> Result<BenchmarkCaseV1, BenchmarkError> {
        let case = self.cases.get(case_id).ok_or(BenchmarkError::InvalidCase)?;
        if case.role != role {
            return Err(BenchmarkError::RoleDenied);
        }
        if role == EvaluationCaseRoleV1::SealedFinal
            && (self.frozen_protocol_digest.is_none()
                || frozen_protocol_digest != self.frozen_protocol_digest.as_deref())
        {
            return Err(BenchmarkError::RoleDenied);
        }
        Ok(case.clone())
    }

    pub fn case_ids(&self) -> Vec<&str> {
        self.cases.keys().map(String::as_str).collect()
    }

    pub async fn materialize(
        &self,
        case: &BenchmarkCaseV1,
        destination: &Path,
    ) -> Result<MaterializedCase, BenchmarkError> {
        if self.cases.get(&case.case_id) != Some(case) {
            return Err(BenchmarkError::RoleDenied);
        }
        let source_key = format!("{}/{}", case.source.organization, case.source.repository);
        let source = self
            .source_checkouts
            .get(&source_key)
            .ok_or(BenchmarkError::Materialization)?;
        if !is_empty_directory(destination) {
            return Err(BenchmarkError::Materialization);
        }
        let revision = self
            .sandbox
            .run(&sandbox_command(
                SandboxTool::Read,
                vec!["rev-parse".to_owned(), "HEAD".to_owned()],
                source,
            ))
            .await
            .map_err(|_| BenchmarkError::Materialization)?;
        if revision.exit_code != Some(0)
            || String::from_utf8_lossy(&revision.stdout).trim() != case.target_commit
        {
            return Err(BenchmarkError::InvalidCase);
        }
        let status = self
            .sandbox
            .run(&sandbox_command(
                SandboxTool::Read,
                vec![
                    "status".to_owned(),
                    "--porcelain=v1".to_owned(),
                    "--untracked-files=all".to_owned(),
                ],
                source,
            ))
            .await
            .map_err(|_| BenchmarkError::Materialization)?;
        if status.exit_code != Some(0) || !status.stdout.is_empty() {
            return Err(BenchmarkError::InvalidCase);
        }

        copy_tree(source, destination)?;
        apply_patch(
            self.sandbox.as_ref(),
            destination,
            ".aegisevo-test.patch",
            &case.test_patch,
            BenchmarkError::Materialization,
        )
        .await?;
        for action in &case.setup_actions {
            run_action(self.sandbox.as_ref(), destination, action)
                .await
                .map_err(|_| BenchmarkError::Materialization)?;
        }
        Ok(MaterializedCase {
            benchmark_id: case.benchmark_id.clone(),
            case_id: case.case_id.clone(),
            workspace: destination.to_path_buf(),
        })
    }

    pub async fn validate_gold(
        &self,
        case: &BenchmarkCaseV1,
        materialized: &MaterializedCase,
    ) -> Result<VerifierOutcome, BenchmarkError> {
        if self.cases.get(&case.case_id) != Some(case)
            || case.case_id != materialized.case_id
            || case.benchmark_id != materialized.benchmark_id
        {
            return Err(BenchmarkError::RoleDenied);
        }
        apply_patch(
            self.sandbox.as_ref(),
            &materialized.workspace,
            ".aegisevo-gold.patch",
            &case.gold_patch,
            BenchmarkError::InvalidGold,
        )
        .await?;
        let output = run_action(
            self.sandbox.as_ref(),
            &materialized.workspace,
            &case.official_test,
        )
        .await
        .map_err(|_| BenchmarkError::InvalidGold)?;
        if output.exit_code != Some(0) {
            return Err(BenchmarkError::InvalidGold);
        }
        Ok(VerifierOutcome {
            passed: true,
            score: 1.0,
        })
    }
}

fn is_canonical_digest(value: &str) -> bool {
    value.strip_prefix("sha256:").is_some_and(|digest| {
        digest.len() == 64
            && digest
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    })
}

fn validate_case(case: &BenchmarkCaseV1) -> Result<(), BenchmarkError> {
    let digest = |value: &str| format!("{:x}", Sha256::digest(value.as_bytes()));
    let is_hex_digest = |value: &str, lengths: &[usize]| {
        lengths.contains(&value.len())
            && value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    };
    let action_is_valid = |action: &BenchmarkActionV1| {
        !action.arguments.is_empty() && action.arguments.iter().all(|argument| !argument.is_empty())
    };
    let valid = case.schema_version == "benchmark-case/v1"
        && !case.benchmark_id.is_empty()
        && !case.case_id.is_empty()
        && !case.source.organization.is_empty()
        && !case.source.repository.is_empty()
        && case.source.pull_number > 0
        && case.source.language.eq_ignore_ascii_case("rust")
        && case.platform == "linux"
        && is_hex_digest(&case.target_commit, &[40, 64])
        && is_hex_digest(&case.content_digests.target_commit, &[64])
        && is_hex_digest(&case.content_digests.test_patch, &[64])
        && is_hex_digest(&case.content_digests.gold_patch, &[64])
        && !case.test_patch.is_empty()
        && !case.gold_patch.is_empty()
        && action_is_valid(&case.official_test)
        && case.setup_actions.iter().all(action_is_valid)
        && digest(&case.target_commit) == case.content_digests.target_commit
        && digest(&case.test_patch) == case.content_digests.test_patch
        && digest(&case.gold_patch) == case.content_digests.gold_patch;
    if valid {
        Ok(())
    } else {
        Err(BenchmarkError::InvalidCase)
    }
}

fn is_empty_directory(path: &Path) -> bool {
    path.is_dir()
        && fs::read_dir(path)
            .map(|mut entries| entries.next().is_none())
            .unwrap_or(false)
}

fn copy_tree(source: &Path, destination: &Path) -> Result<(), BenchmarkError> {
    let mut pending = vec![(source.to_path_buf(), destination.to_path_buf())];
    while let Some((from, to)) = pending.pop() {
        for entry in fs::read_dir(from).map_err(|_| BenchmarkError::Materialization)? {
            let entry = entry.map_err(|_| BenchmarkError::Materialization)?;
            let file_type = entry
                .file_type()
                .map_err(|_| BenchmarkError::Materialization)?;
            if file_type.is_symlink() {
                return Err(BenchmarkError::Materialization);
            }
            let target = to.join(entry.file_name());
            if file_type.is_dir() {
                fs::create_dir(&target).map_err(|_| BenchmarkError::Materialization)?;
                pending.push((entry.path(), target));
            } else if file_type.is_file() {
                fs::copy(entry.path(), target).map_err(|_| BenchmarkError::Materialization)?;
            } else {
                return Err(BenchmarkError::Materialization);
            }
        }
    }
    Ok(())
}

async fn apply_patch(
    sandbox: &dyn SandboxRunner,
    workspace: &Path,
    name: &str,
    patch: &str,
    error: BenchmarkError,
) -> Result<(), BenchmarkError> {
    let patch_path = workspace.join(name);
    fs::write(&patch_path, patch).map_err(|_| error)?;
    let output = sandbox
        .run(&sandbox_command(
            SandboxTool::Edit,
            vec!["apply".to_owned(), name.to_owned()],
            workspace,
        ))
        .await;
    let cleanup = fs::remove_file(patch_path);
    let output = output.map_err(|_| error)?;
    cleanup.map_err(|_| error)?;
    if output.exit_code == Some(0) {
        Ok(())
    } else {
        Err(error)
    }
}

async fn run_action(
    sandbox: &dyn SandboxRunner,
    workspace: &Path,
    action: &BenchmarkActionV1,
) -> Result<crate::SandboxOutput, crate::SandboxError> {
    sandbox
        .run(&sandbox_command(
            SandboxTool::Test,
            action.arguments.clone(),
            workspace,
        ))
        .await
}

fn sandbox_command(tool: SandboxTool, arguments: Vec<String>, cwd: &Path) -> SandboxCommand {
    SandboxCommand {
        tool,
        arguments,
        working_directory: cwd.to_path_buf(),
        environment: BTreeMap::new(),
        timeout_ms: COMMAND_TIMEOUT_MS,
        output_limit_bytes: OUTPUT_LIMIT_BYTES,
    }
}
