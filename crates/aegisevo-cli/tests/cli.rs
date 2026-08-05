use std::{collections::BTreeMap, fs, path::Path};

use assert_cmd::Command;
use serde_json::Value;

use aegisevo_domain::{
    CandidateGenomeV1, ExperimentArm, ExperimentStage, FrozenProtocolInputV1, FrozenProtocolV1,
    ReportInputV1, ReportObservationV1, ReportUsageV1, TargetContractV1,
};
use aegisevo_protocol::{BenchmarkCaseV1, EvaluationCaseRoleV1};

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
    let observation = |arm, task_score, official_verifier_passed| ReportObservationV1 {
        arm,
        case_id: "case-1".to_owned(),
        seed: 7,
        stage: ExperimentStage::FrozenFinal,
        task_score,
        official_verifier_passed,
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
            observation(ExperimentArm::Baseline, 0.0, false),
            observation(ExperimentArm::RandomSearch, 0.5, false),
            observation(ExperimentArm::Evolution, 1.0, true),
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
        .stdout(predicates::str::contains("--max-total-tokens"))
        .stdout(predicates::str::contains("--time-limit-ms"))
        .stdout(predicates::str::contains("hidden-validation"));
}

#[test]
fn evaluation_search_exposes_equal_pool_budget_and_winner_outputs() {
    command()
        .args(["evaluation", "search", "--help"])
        .assert()
        .success()
        .stdout(predicates::str::contains("--candidate-pool"))
        .stdout(predicates::str::contains("--manifest"))
        .stdout(predicates::str::contains("--candidate-count"))
        .stdout(predicates::str::contains("--mutable-genome-fields"))
        .stdout(predicates::str::contains("--rounds"))
        .stdout(predicates::str::contains("--max-total-tokens"))
        .stdout(predicates::str::contains("--time-limit-ms"))
        .stdout(predicates::str::contains("--evidence-output"))
        .stdout(predicates::str::contains("--random-winner-output"))
        .stdout(predicates::str::contains("--evolution-winner-output"));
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

fn freeze_genome(label: &str) -> CandidateGenomeV1 {
    CandidateGenomeV1 {
        schema_version: "candidate-genome/v1".to_owned(),
        target_contract: TargetContractV1 {
            target_pack_id: "real-evaluation".to_owned(),
            contract_version: "v1".to_owned(),
        },
        graph: vec!["single-agent".to_owned()],
        prompts: BTreeMap::from([("system".to_owned(), label.to_owned())]),
        context_modules: BTreeMap::new(),
        skills: BTreeMap::new(),
        tool_policy: BTreeMap::from([
            (
                "allowed_tools".to_owned(),
                serde_json::json!(["search", "read", "edit", "test"]),
            ),
            ("approval_required".to_owned(), serde_json::json!(true)),
        ]),
        retrieval_policy: BTreeMap::new(),
        model_routing: BTreeMap::new(),
        harness_parameters: BTreeMap::new(),
        code_artifacts: BTreeMap::new(),
        coordination_protocol: BTreeMap::new(),
        metadata: BTreeMap::new(),
    }
}

#[test]
fn evaluation_prepare_freeze_builds_a_sealable_final_protocol_input() {
    let directory = tempfile::tempdir().unwrap();
    let fixture_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/evaluation/benchmark-case.json");
    let mut fixture: BenchmarkCaseV1 =
        serde_json::from_slice(&fs::read(fixture_path).unwrap()).unwrap();
    fixture.role = EvaluationCaseRoleV1::SealedFinal;
    fixture.platform = std::env::consts::OS.to_owned();
    let cases = (0..100)
        .map(|index| {
            let mut case = fixture.clone();
            case.case_id = format!("fixture-org/fixture-repo#{index}");
            case
        })
        .collect::<Vec<_>>();
    let manifest = directory.path().join("final-manifest.json");
    fs::write(&manifest, serde_json::to_vec(&cases).unwrap()).unwrap();

    let baseline = directory.path().join("baseline.json");
    let random = directory.path().join("random.json");
    let evolution = directory.path().join("evolution.json");
    fs::write(
        &baseline,
        serde_json::to_vec(&freeze_genome("baseline")).unwrap(),
    )
    .unwrap();
    fs::write(
        &random,
        serde_json::to_vec(&freeze_genome("random")).unwrap(),
    )
    .unwrap();
    fs::write(
        &evolution,
        serde_json::to_vec(&freeze_genome("evolution")).unwrap(),
    )
    .unwrap();
    let prepared = directory.path().join("freeze-input.json");
    let frozen = directory.path().join("frozen.json");

    command()
        .env_clear()
        .env("OPENAI_MODEL", "fixture-model")
        .env("OPENAI_MODEL_VERSION", "fixture-version")
        .args(["evaluation", "prepare-freeze", "--experiment-id", "final-1"])
        .arg("--manifest")
        .arg(&manifest)
        .arg("--baseline-genome")
        .arg(&baseline)
        .arg("--random-genome")
        .arg(&random)
        .arg("--evolution-genome")
        .arg(&evolution)
        .args(["--evaluator-digest"])
        .arg(format!("sha256:{}", "a".repeat(64)))
        .args(["--benchmark-digest"])
        .arg(format!("sha256:{}", "b".repeat(64)))
        .args([
            "--max-model-calls",
            "8",
            "--max-total-tokens",
            "20000",
            "--max-output-tokens",
            "2000",
            "--time-limit-ms",
            "120000",
            "--mutable-genome-fields",
            "prompts,context_modules",
            "--candidate-count",
            "4",
            "--seeds",
            "7,11",
        ])
        .arg("--output")
        .arg(&prepared)
        .assert()
        .success();

    let input: FrozenProtocolInputV1 =
        serde_json::from_slice(&fs::read(&prepared).unwrap()).unwrap();
    assert_eq!(input.model_name, "fixture-model");
    assert_eq!(input.model_version, "fixture-version");
    assert_eq!(input.arm_candidate_ids.len(), 3);
    assert_eq!(
        input.arm_candidate_ids[&ExperimentArm::Evolution],
        input.candidate_id
    );
    assert_eq!(input.budget.candidate_count, 4);
    assert_eq!(input.seeds, [7, 11]);
    assert!(fs::read(&prepared).unwrap().ends_with(b"\n"));

    command()
        .args(["evaluation", "freeze", "--input"])
        .arg(&prepared)
        .arg("--output")
        .arg(&frozen)
        .assert()
        .success();
    let protocol: FrozenProtocolV1 = serde_json::from_slice(&fs::read(&frozen).unwrap()).unwrap();
    assert!(protocol.verify_digest().is_ok());
}

#[test]
fn final_authorization_precedes_sealed_task_materialization() {
    let directory = tempfile::tempdir().unwrap();
    let fixture_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/evaluation/benchmark-case.json");
    let mut fixture: BenchmarkCaseV1 =
        serde_json::from_slice(&fs::read(fixture_path).unwrap()).unwrap();
    fixture.role = EvaluationCaseRoleV1::SealedFinal;
    fixture.platform = std::env::consts::OS.to_owned();
    let cases = (0..100)
        .map(|index| {
            let mut case = fixture.clone();
            case.case_id = format!("fixture-org/fixture-repo#{index}");
            case
        })
        .collect::<Vec<_>>();
    let manifest = directory.path().join("final-manifest.json");
    fs::write(&manifest, serde_json::to_vec(&cases).unwrap()).unwrap();
    let baseline = directory.path().join("baseline.json");
    let random = directory.path().join("random.json");
    let evolution = directory.path().join("evolution.json");
    for (path, label) in [
        (&baseline, "baseline"),
        (&random, "random"),
        (&evolution, "evolution"),
    ] {
        fs::write(path, serde_json::to_vec(&freeze_genome(label)).unwrap()).unwrap();
    }
    let prepared = directory.path().join("freeze-input.json");
    let frozen = directory.path().join("frozen.json");
    let evaluator_digest = format!("sha256:{}", "a".repeat(64));
    let benchmark_digest = format!("sha256:{}", "b".repeat(64));
    command()
        .env_clear()
        .env("OPENAI_MODEL", "fixture-model")
        .env("OPENAI_MODEL_VERSION", "fixture-version")
        .args(["evaluation", "prepare-freeze", "--experiment-id", "final-1"])
        .arg("--manifest")
        .arg(&manifest)
        .arg("--baseline-genome")
        .arg(&baseline)
        .arg("--random-genome")
        .arg(&random)
        .arg("--evolution-genome")
        .arg(&evolution)
        .arg("--evaluator-digest")
        .arg(&evaluator_digest)
        .arg("--benchmark-digest")
        .arg(&benchmark_digest)
        .args([
            "--max-model-calls",
            "8",
            "--max-total-tokens",
            "20000",
            "--max-output-tokens",
            "2000",
            "--time-limit-ms",
            "120000",
            "--mutable-genome-fields",
            "prompts",
            "--candidate-count",
            "4",
            "--seeds",
            "7,11",
        ])
        .arg("--output")
        .arg(&prepared)
        .assert()
        .success();
    command()
        .args(["evaluation", "freeze", "--input"])
        .arg(&prepared)
        .arg("--output")
        .arg(&frozen)
        .assert()
        .success();

    fs::write(
        &evolution,
        serde_json::to_vec(&freeze_genome("changed-after-freeze")).unwrap(),
    )
    .unwrap();
    let executable = std::env::current_exe().unwrap();
    command()
        .env_clear()
        .env("OPENAI_API_KEY", "synthetic-test-credential")
        .env("OPENAI_MODEL", "fixture-model")
        .env("OPENAI_MODEL_VERSION", "fixture-version")
        .args(["evaluation", "run", "--stage", "final", "--manifest"])
        .arg(&manifest)
        .arg("--baseline-genome")
        .arg(&baseline)
        .arg("--random-genome")
        .arg(&random)
        .arg("--evolution-genome")
        .arg(&evolution)
        .arg("--sandbox-root")
        .arg(directory.path())
        .arg("--source-cache")
        .arg(directory.path().join("missing-sources"))
        .arg("--task-root")
        .arg(directory.path().join("tasks"))
        .arg("--git")
        .arg(&executable)
        .arg("--cargo")
        .arg(&executable)
        .arg("--rg")
        .arg(&executable)
        .args(["--seeds", "7,11", "--bootstrap-seed", "17"])
        .arg("--frozen-protocol")
        .arg(&frozen)
        .arg("--evaluator-digest")
        .arg(&evaluator_digest)
        .arg("--benchmark-digest")
        .arg(&benchmark_digest)
        .args([
            "--max-model-calls",
            "8",
            "--max-total-tokens",
            "20000",
            "--max-output-tokens",
            "2000",
            "--time-limit-ms",
            "120000",
            "--output",
            "unused.json",
        ])
        .assert()
        .failure()
        .stderr(predicates::str::contains("invalid frozen protocol"));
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
        .args(["--evaluator-digest"])
        .arg(format!("sha256:{}", "b".repeat(64)))
        .args(["--benchmark-digest"])
        .arg(format!("sha256:{}", "c".repeat(64)))
        .args([
            "--max-model-calls",
            "1",
            "--max-total-tokens",
            "10",
            "--max-output-tokens",
            "5",
            "--time-limit-ms",
            "120000",
            "--output",
            "unused.json",
        ])
        .assert()
        .failure()
        .stderr(predicates::str::contains("manifest case count is invalid"));
}

#[test]
fn evaluation_help_lists_baseline_qualify() {
    command()
        .args(["evaluation", "--help"])
        .assert()
        .success()
        .stdout(predicates::str::contains("baseline-qualify"));
}

#[test]
fn evaluation_baseline_qualify_rejects_manifest_below_claim_floor() {
    let directory = tempfile::tempdir().unwrap();
    let fixture_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/evaluation/benchmark-case.json");
    let mut fixture: BenchmarkCaseV1 =
        serde_json::from_slice(&fs::read(fixture_path).unwrap()).unwrap();
    fixture.role = EvaluationCaseRoleV1::Development;
    fixture.platform = std::env::consts::OS.to_owned();
    let cases = (0..3)
        .map(|index| {
            let mut case = fixture.clone();
            case.case_id = format!("fixture-org/fixture-repo#{index}");
            case
        })
        .collect::<Vec<_>>();
    let manifest = directory.path().join("dev-manifest.json");
    fs::write(&manifest, serde_json::to_vec(&cases).unwrap()).unwrap();
    let baseline = directory.path().join("baseline.json");
    fs::write(
        &baseline,
        serde_json::to_vec(&freeze_genome("baseline")).unwrap(),
    )
    .unwrap();

    command()
        .env_clear()
        .env("OPENAI_MODEL", "fixture-model")
        .env("OPENAI_MODEL_VERSION", "fixture-version")
        .args([
            "evaluation",
            "baseline-qualify",
            "--experiment-id",
            "qualify-1",
        ])
        .arg("--manifest")
        .arg(&manifest)
        .arg("--baseline-genome")
        .arg(&baseline)
        .args(["--evaluator-digest"])
        .arg(format!("sha256:{}", "a".repeat(64)))
        .args(["--benchmark-digest"])
        .arg(format!("sha256:{}", "b".repeat(64)))
        .args([
            "--seeds",
            "7",
            "--max-model-calls",
            "8",
            "--max-total-tokens",
            "20000",
            "--max-output-tokens",
            "2000",
            "--time-limit-ms",
            "120000",
        ])
        .arg("--sandbox-root")
        .arg(directory.path())
        .arg("--source-cache")
        .arg(directory.path())
        .arg("--task-root")
        .arg(directory.path().join("tasks"))
        .args(["--git", "git", "--cargo", "cargo", "--rg", "rg"])
        .arg("--output")
        .arg(directory.path().join("qualification.json"))
        .assert()
        .failure()
        .stderr(predicates::str::contains("manifest case count is invalid"));
}

#[test]
fn evaluation_help_lists_evidence_chain() {
    command()
        .args(["evaluation", "--help"])
        .assert()
        .success()
        .stdout(predicates::str::contains("evidence-chain"));
}

#[test]
fn evidence_chain_writes_a_deterministic_content_addressed_record() {
    let directory = tempfile::tempdir().unwrap();
    let write = |name: &str, value: serde_json::Value| {
        let path = directory.path().join(name);
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        path
    };
    let search = write("search.json", serde_json::json!({"evaluations": [1, 2]}));
    let report = write("report.json", serde_json::json!({"resolved_rate": 0.5}));
    let gate = write("gate.json", serde_json::json!({"decision": "promote"}));
    let promotion = write("promotion.json", serde_json::json!({"status": "canary"}));
    let output = directory.path().join("chain.json");

    command()
        .env_clear()
        .env("OPENAI_MODEL", "fixture-model")
        .env("OPENAI_MODEL_VERSION", "fixture-version")
        .args([
            "evaluation",
            "evidence-chain",
            "--experiment-id",
            "development-001",
        ])
        .arg("--search-evidence")
        .arg(&search)
        .arg("--report")
        .arg(&report)
        .arg("--gate-decision")
        .arg(&gate)
        .arg("--promotion-record")
        .arg(&promotion)
        .arg("--output")
        .arg(&output)
        .assert()
        .success();

    let parsed = assert_json_report(&output);
    assert_eq!(parsed["schema_version"], "evidence-chain/v1");
    assert_eq!(parsed["experiment_id"], "development-001");
    let chain_digest = parsed["chain_digest"].as_str().unwrap();
    assert!(chain_digest.starts_with("sha256:"));
    assert_eq!(chain_digest.len(), "sha256:".len() + 64);

    let second_output = directory.path().join("chain-2.json");
    command()
        .env_clear()
        .env("OPENAI_MODEL", "fixture-model")
        .env("OPENAI_MODEL_VERSION", "fixture-version")
        .args([
            "evaluation",
            "evidence-chain",
            "--experiment-id",
            "development-001",
        ])
        .arg("--search-evidence")
        .arg(&search)
        .arg("--report")
        .arg(&report)
        .arg("--gate-decision")
        .arg(&gate)
        .arg("--promotion-record")
        .arg(&promotion)
        .arg("--output")
        .arg(&second_output)
        .assert()
        .success();
    assert_eq!(
        fs::read(&output).unwrap(),
        fs::read(&second_output).unwrap()
    );
}
