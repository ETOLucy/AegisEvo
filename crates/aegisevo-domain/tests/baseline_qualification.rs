use aegisevo_domain::{BaselineQualificationV1, ExperimentStage};

fn digest(byte: u8) -> String {
    format!("sha256:{}", format!("{byte:02x}").repeat(32))
}

fn qualify(
    gold_failures: Vec<String>,
    genome_qualified: bool,
    budget_qualified: bool,
) -> BaselineQualificationV1 {
    let case_count = 3;
    let gold_validated = case_count - gold_failures.len() as u64;
    BaselineQualificationV1::new(
        "development-001",
        ExperimentStage::Development,
        &digest(0xaa),
        &digest(0xbb),
        "baseline-candidate-1",
        case_count,
        gold_validated,
        gold_failures,
        genome_qualified,
        budget_qualified,
    )
    .unwrap()
}

#[test]
fn qualifies_when_gold_genome_and_budget_all_pass() {
    let result = qualify(Vec::new(), true, true);
    assert!(result.qualified);
    assert_eq!(result.schema_version, "baseline-qualification/v1");
    assert_eq!(result.gold_validated, 3);
    assert_eq!(result.case_count, 3);
    assert!(result.gold_failures.is_empty());
}

#[test]
fn any_gold_failure_disqualifies() {
    let result = qualify(vec!["org/repo#1".to_owned()], true, true);
    assert!(!result.qualified);
    assert_eq!(result.gold_validated, 2);
    assert_eq!(result.gold_failures, vec!["org/repo#1".to_owned()]);
}

#[test]
fn genome_or_budget_failure_disqualifies() {
    assert!(!qualify(Vec::new(), false, true).qualified);
    assert!(!qualify(Vec::new(), true, false).qualified);
    assert!(!qualify(Vec::new(), false, false).qualified);
}

#[test]
fn rejects_inconsistent_gold_counts() {
    let error = BaselineQualificationV1::new(
        "development-001",
        ExperimentStage::Development,
        &digest(0xaa),
        &digest(0xbb),
        "baseline-candidate-1",
        3,
        3,
        vec!["org/repo#1".to_owned()],
        true,
        true,
    )
    .unwrap_err();
    assert!(error.to_string().contains("baseline qualification"));
}

#[test]
fn rejects_duplicate_gold_failures() {
    let error = BaselineQualificationV1::new(
        "development-001",
        ExperimentStage::Development,
        &digest(0xaa),
        &digest(0xbb),
        "baseline-candidate-1",
        3,
        1,
        vec!["org/repo#1".to_owned(), "org/repo#1".to_owned()],
        true,
        true,
    )
    .unwrap_err();
    assert!(error.to_string().contains("baseline qualification"));
}

#[test]
fn rejects_invalid_digests_empty_ids_and_non_development_stage() {
    let valid_failures = Vec::new();
    let cases = [
        BaselineQualificationV1::new(
            "development-001",
            ExperimentStage::Development,
            "not-a-digest",
            &digest(0xbb),
            "baseline-candidate-1",
            3,
            3,
            valid_failures.clone(),
            true,
            true,
        ),
        BaselineQualificationV1::new(
            "https://private.invalid",
            ExperimentStage::Development,
            &digest(0xaa),
            &digest(0xbb),
            "baseline-candidate-1",
            3,
            3,
            valid_failures.clone(),
            true,
            true,
        ),
        BaselineQualificationV1::new(
            "development-001",
            ExperimentStage::FrozenFinal,
            &digest(0xaa),
            &digest(0xbb),
            "baseline-candidate-1",
            3,
            3,
            valid_failures.clone(),
            true,
            true,
        ),
        BaselineQualificationV1::new(
            "development-001",
            ExperimentStage::Development,
            &digest(0xaa),
            &digest(0xbb),
            "baseline-candidate-1",
            0,
            0,
            valid_failures,
            true,
            true,
        ),
    ];
    for result in cases {
        assert!(result.is_err());
    }
}
