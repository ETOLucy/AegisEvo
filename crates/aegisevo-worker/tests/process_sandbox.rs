use std::{collections::BTreeMap, env, path::PathBuf, time::Duration};

use aegisevo_worker::{ProcessSandbox, SandboxCommand, SandboxError, SandboxRunner, SandboxTool};

fn fixture_command(root: PathBuf, mode: &str) -> SandboxCommand {
    SandboxCommand {
        tool: SandboxTool::Test,
        arguments: vec![
            "--exact".to_owned(),
            "child_process_fixture".to_owned(),
            "--nocapture".to_owned(),
        ],
        working_directory: root,
        environment: BTreeMap::from([("AEGISEVO_CHILD_MODE".to_owned(), mode.to_owned())]),
        timeout_ms: 2_000,
        output_limit_bytes: 1_024,
    }
}

fn sandbox(root: &std::path::Path) -> ProcessSandbox {
    ProcessSandbox::new(
        root,
        BTreeMap::from([(SandboxTool::Test, env::current_exe().unwrap())]),
    )
    .expect("sandbox config")
}

#[tokio::test]
async fn executes_allowlisted_process_inside_workspace() {
    let root = tempfile::tempdir().unwrap();
    let output = sandbox(root.path())
        .run(&fixture_command(root.path().to_path_buf(), "success"))
        .await
        .unwrap();

    assert_eq!(output.exit_code, Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).contains("sandbox-ok"));
}

#[tokio::test]
async fn rejects_escape_paths_and_unlisted_tools() {
    let root = tempfile::tempdir().unwrap();
    let runner = sandbox(root.path());
    let mut escape = fixture_command(root.path().join(".."), "success");
    assert_eq!(
        runner.run(&escape).await.unwrap_err(),
        SandboxError::InvalidWorkingDirectory
    );

    escape.working_directory = root.path().to_path_buf();
    escape.tool = SandboxTool::Search;
    assert_eq!(
        runner.run(&escape).await.unwrap_err(),
        SandboxError::PolicyDenied
    );
}

#[tokio::test]
async fn strips_sensitive_environment_variables() {
    let root = tempfile::tempdir().unwrap();
    let mut command = fixture_command(root.path().to_path_buf(), "environment");
    command
        .environment
        .insert("OPENAI_API_KEY".to_owned(), "synthetic-secret".to_owned());
    command.environment.insert(
        "HTTPS_PROXY".to_owned(),
        "http".to_owned() + "://" + "proxy.invalid",
    );

    let output = sandbox(root.path()).run(&command).await.unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("sensitive-env-missing"));
    assert!(!stdout.contains("synthetic-secret"));
    assert!(!stdout.contains("proxy.invalid"));
}

#[tokio::test]
async fn terminates_timeout_and_truncates_output() {
    let root = tempfile::tempdir().unwrap();
    let runner = sandbox(root.path());
    let mut timeout = fixture_command(root.path().to_path_buf(), "sleep");
    timeout.timeout_ms = 50;
    assert_eq!(
        runner.run(&timeout).await.unwrap_err(),
        SandboxError::Timeout
    );

    let mut verbose = fixture_command(root.path().to_path_buf(), "verbose");
    verbose.output_limit_bytes = 128;
    let output = runner.run(&verbose).await.unwrap();
    assert!(output.truncated);
    assert!(output.stdout.len() <= 128);
    assert!(output.stderr.len() <= 128);
}

#[test]
fn child_process_fixture() {
    match env::var("AEGISEVO_CHILD_MODE").as_deref() {
        Ok("success") => println!("sandbox-ok"),
        Ok("environment") => {
            let missing =
                env::var_os("OPENAI_API_KEY").is_none() && env::var_os("HTTPS_PROXY").is_none();
            println!(
                "sensitive-env-{}",
                if missing { "missing" } else { "present" }
            );
        }
        Ok("sleep") => std::thread::sleep(Duration::from_secs(2)),
        Ok("verbose") => {
            println!("{}", "x".repeat(4_096));
            eprintln!("{}", "y".repeat(4_096));
        }
        _ => {}
    }
}
