use std::{fs, path::Path};

use assert_cmd::Command;
use serde_json::Value;

use aegisevo_domain::{
    ExperimentArm, ExperimentStage, ReportInputV1, ReportObservationV1, ReportUsageV1,
};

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

fn report_input() -> ReportInputV1 {
    let observation = |arm, task_score| ReportObservationV1 {
        arm,
        case_id: "case-1".to_owned(),
        seed: 7,
        stage: ExperimentStage::FrozenFinal,
        task_score,
        safety_violation_count: 0,
        normalized_cost: 0.1,
        latency_ms: 10,
        estimated_cost: 0.01,
        failure_class: None,
        model_name: "gpt-5.5".to_owned(),
        usage: ReportUsageV1 {
            input_tokens: 10,
            output_tokens: 2,
            cached_tokens: 0,
            reasoning_tokens: 1,
            model_call_count: 1,
        },
    };
    ReportInputV1 {
        schema_version: "comparative-report-input/v1".to_owned(),
        report_stage: ExperimentStage::FrozenFinal,
        frozen_protocol_digest: format!("sha256:{}", "a".repeat(64)),
        bootstrap_seed: 17,
        observations: vec![
            observation(ExperimentArm::Baseline, 0.0),
            observation(ExperimentArm::RandomSearch, 0.5),
            observation(ExperimentArm::Evolution, 1.0),
        ],
    }
}

#[test]
fn report_writes_deterministic_json_and_refuses_overwrite_without_force() {
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("observations.json");
    let first = directory.path().join("first.json");
    let second = directory.path().join("second.json");
    fs::write(&input, serde_json::to_vec(&report_input()).unwrap()).unwrap();
    command()
        .args(["report", "--input"])
        .arg(&input)
        .arg("--output")
        .arg(&first)
        .assert()
        .success();
    command()
        .args(["report", "--input"])
        .arg(&input)
        .arg("--output")
        .arg(&second)
        .assert()
        .success();
    assert_eq!(fs::read(&first).unwrap(), fs::read(&second).unwrap());
    assert!(fs::read(&first).unwrap().ends_with(b"\n"));
    command()
        .args(["report", "--input"])
        .arg(&input)
        .arg("--output")
        .arg(&first)
        .assert()
        .failure();
    command()
        .args(["report", "--input"])
        .arg(&input)
        .arg("--output")
        .arg(&first)
        .arg("--force")
        .assert()
        .success();
}

#[test]
fn evaluation_run_exposes_strict_stages_and_equal_budget_inputs() {
    command()
        .args(["evaluation", "run", "--help"])
        .assert()
        .success()
        .stdout(predicates::str::contains("--baseline-genome"))
        .stdout(predicates::str::contains("--random-genome"))
        .stdout(predicates::str::contains("--evolution-genome"))
        .stdout(predicates::str::contains("--max-total-tokens"));
}

#[test]
fn evaluation_freeze_exposes_local_no_overwrite_export() {
    command()
        .args(["evaluation", "freeze", "--help"])
        .assert()
        .success()
        .stdout(predicates::str::contains("--input"))
        .stdout(predicates::str::contains("--output"))
        .stdout(predicates::str::contains("--force"));
}

#[test]
fn evaluation_run_rejects_a_development_manifest_below_the_claim_floor() {
    let root = tempfile::tempdir().unwrap();
    let manifest =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/evaluation/benchmark-case.json");
    let executable = std::env::current_exe().unwrap();
    command()
        .env_clear()
        .args(["evaluation", "run", "--stage", "development", "--manifest"])
        .arg(manifest)
        .args([
            "--baseline-genome",
            "missing.json",
            "--random-genome",
            "missing.json",
            "--evolution-genome",
            "missing.json",
        ])
        .arg("--sandbox-root")
        .arg(root.path())
        .arg("--source-cache")
        .arg(root.path())
        .arg("--task-root")
        .arg(root.path())
        .arg("--git")
        .arg(&executable)
        .arg("--cargo")
        .arg(&executable)
        .arg("--rg")
        .arg(&executable)
        .args([
            "--seeds",
            "7",
            "--bootstrap-seed",
            "17",
            "--protocol-digest",
        ])
        .arg(format!("sha256:{}", "a".repeat(64)))
        .args([
            "--max-model-calls",
            "1",
            "--max-total-tokens",
            "10",
            "--max-output-tokens",
            "5",
            "--output",
            "unused.json",
        ])
        .assert()
        .failure()
        .stderr(predicates::str::contains("manifest case count is invalid"));
}
