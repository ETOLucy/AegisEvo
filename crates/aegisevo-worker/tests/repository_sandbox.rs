use std::{collections::BTreeMap, env, fs};

use aegisevo_worker::{RepositorySandbox, SandboxCommand, SandboxRunner, SandboxTool};
use sha2::{Digest, Sha256};

fn sandbox(root: &std::path::Path) -> RepositorySandbox {
    let executable = env::current_exe().unwrap();
    RepositorySandbox::new(root, &executable, &executable, &executable).unwrap()
}

fn command(root: &std::path::Path, tool: SandboxTool, arguments: Vec<String>) -> SandboxCommand {
    SandboxCommand {
        tool,
        arguments,
        working_directory: root.to_path_buf(),
        environment: BTreeMap::new(),
        timeout_ms: 2_000,
        output_limit_bytes: 1_024,
    }
}

#[tokio::test]
async fn reads_and_digest_fences_repository_edits_without_a_shell() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("file.txt"), "before").unwrap();
    let sandbox = sandbox(root.path());
    let read = sandbox
        .run(&command(
            root.path(),
            SandboxTool::Read,
            vec!["file.txt".to_owned()],
        ))
        .await
        .unwrap();
    assert_eq!(read.stdout, b"before");
    let digest = format!("{:x}", Sha256::digest(b"before"));
    let edit = command(
        root.path(),
        SandboxTool::Edit,
        vec!["file.txt".to_owned(), digest, "after".to_owned()],
    );
    assert_eq!(sandbox.run(&edit).await.unwrap().exit_code, Some(0));
    assert_eq!(
        fs::read_to_string(root.path().join("file.txt")).unwrap(),
        "after"
    );
    assert_eq!(sandbox.run(&edit).await.unwrap().exit_code, Some(1));
}

#[tokio::test]
async fn rejects_path_escape_and_unknown_test_suite_aliases() {
    let root = tempfile::tempdir().unwrap();
    let sandbox = sandbox(root.path());
    let escape = command(
        root.path(),
        SandboxTool::Read,
        vec!["../outside".to_owned()],
    );
    assert!(sandbox.run(&escape).await.is_err());
    let unknown = command(root.path(), SandboxTool::Test, vec!["arbitrary".to_owned()]);
    assert!(sandbox.run(&unknown).await.is_err());
}
