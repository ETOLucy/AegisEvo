use std::{fs, path::Path};

use assert_cmd::Command;
use serde_json::Value;

fn command() -> Command {
    Command::cargo_bin("aegisevo").expect("aegisevo binary should build")
}

fn assert_json_report(path: &Path) -> Value {
    let bytes = fs::read(path).expect("demo report should exist");
    assert!(bytes.ends_with(b"\n"));
    serde_json::from_slice(&bytes).expect("demo report should contain valid JSON")
}

#[test]
fn demo_writes_a_deterministic_credential_free_report() {
    let first_dir = tempfile::tempdir().expect("first temporary directory should be available");
    let second_dir = tempfile::tempdir().expect("second temporary directory should be available");
    let first_path = first_dir.path().join("demo.json");
    let second_path = second_dir.path().join("demo.json");

    command()
        .env_clear()
        .args(["demo", "--seed", "17", "--output"])
        .arg(&first_path)
        .assert()
        .success();
    command()
        .env_clear()
        .args(["demo", "--seed", "17", "--output"])
        .arg(&second_path)
        .assert()
        .success();

    let report = assert_json_report(&first_path);
    assert_eq!(report["candidate_count"], 12);
    assert_eq!(report["case_count"], 8);
    assert_eq!(
        fs::read(first_path).unwrap(),
        fs::read(&second_path).unwrap()
    );
    assert_eq!(
        fs::read(second_path).expect("second report should remain readable"),
        fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/evidence/phase-1a-demo.json")
        )
        .expect("committed evidence should be readable")
    );
}

#[test]
fn demo_refuses_to_overwrite_without_force() {
    let output = tempfile::tempdir().expect("temporary directory should be available");
    let report_path = output.path().join("demo.json");
    fs::write(&report_path, b"existing\n").expect("sentinel report should be writable");

    command()
        .args(["demo", "--seed", "17", "--output"])
        .arg(&report_path)
        .assert()
        .failure();
    assert_eq!(
        fs::read(&report_path).expect("sentinel should remain readable"),
        b"existing\n"
    );

    command()
        .args(["demo", "--seed", "17", "--output"])
        .arg(&report_path)
        .arg("--force")
        .assert()
        .success();
    assert_eq!(assert_json_report(&report_path)["seed"], 17);
}

#[test]
fn contracts_export_writes_only_the_versioned_schemas() {
    let output = tempfile::tempdir().expect("temporary directory should be available");

    command()
        .args(["contracts", "export", "--output"])
        .arg(output.path())
        .assert()
        .success();

    let mut names = fs::read_dir(output.path())
        .expect("contract directory should be readable")
        .map(|entry| {
            entry
                .expect("contract entry should be readable")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect::<Vec<_>>();
    names.sort();
    assert_eq!(
        names,
        [
            "benchmark-case.schema.json",
            "candidate-genome.schema.json",
            "evaluation-observation.schema.json",
            "problem.schema.json"
        ]
    );

    let repository_contracts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts/v1");
    for name in names {
        assert_eq!(
            fs::read(output.path().join(&name)).expect("exported schema should be readable"),
            fs::read(repository_contracts.join(&name))
                .expect("committed schema should be readable")
        );
    }
}
