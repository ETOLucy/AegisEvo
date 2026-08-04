use aegisevo_domain::ExperimentStage;
use aegisevo_protocol::EvaluationCaseRoleV1;
use aegisevo_worker::validate_stage_role;

#[test]
fn stage_role_boundaries_fail_closed() {
    assert!(
        validate_stage_role(
            ExperimentStage::Development,
            EvaluationCaseRoleV1::Development,
            None
        )
        .is_ok()
    );
    assert!(
        validate_stage_role(
            ExperimentStage::Development,
            EvaluationCaseRoleV1::SealedFinal,
            None
        )
        .is_err()
    );
    assert!(
        validate_stage_role(
            ExperimentStage::FrozenFinal,
            EvaluationCaseRoleV1::SealedFinal,
            None
        )
        .is_err()
    );
    assert!(
        validate_stage_role(
            ExperimentStage::FrozenFinal,
            EvaluationCaseRoleV1::SealedFinal,
            Some(&"a".repeat(64)),
        )
        .is_ok()
    );
}
