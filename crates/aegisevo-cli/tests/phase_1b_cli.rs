use assert_cmd::Command;

fn command() -> Command {
    Command::cargo_bin("aegisevo").unwrap()
}

#[test]
fn help_lists_every_phase_1b_operator_command() {
    let output = command().arg("--help").output().unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    for name in ["database", "api", "worker", "outbox", "durable-demo"] {
        assert!(text.contains(name), "missing {name}")
    }
}

#[test]
fn database_commands_fail_closed_without_configuration() {
    command()
        .env_remove("AEGISEVO_DATABASE_URL")
        .args(["database", "migrate"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("AEGISEVO_DATABASE_URL"));
}
