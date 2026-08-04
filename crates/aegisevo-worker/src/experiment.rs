use aegisevo_domain::ExperimentStage;
use aegisevo_protocol::EvaluationCaseRoleV1;

use crate::BenchmarkError;

pub fn validate_stage_role(
    stage: ExperimentStage,
    role: EvaluationCaseRoleV1,
    frozen_protocol_digest: Option<&str>,
) -> Result<(), BenchmarkError> {
    let digest_is_valid = frozen_protocol_digest.is_some_and(|value| {
        value.len() == 64
            && value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    });
    match (stage, role) {
        (
            ExperimentStage::Calibration | ExperimentStage::Development,
            EvaluationCaseRoleV1::Development,
        ) => Ok(()),
        (ExperimentStage::FrozenFinal, EvaluationCaseRoleV1::SealedFinal) if digest_is_valid => {
            Ok(())
        }
        _ => Err(BenchmarkError::RoleDenied),
    }
}
