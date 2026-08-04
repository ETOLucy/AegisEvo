use aegisevo_control::{ControlError, CreateExperiment};

#[test]
fn experiments_require_a_name_and_immutable_target_commit() {
    let valid = CreateExperiment {
        name: "phase-1b".into(),
        target_id: "repoaegis-v1".into(),
        target_commit: "10ffe7fe640e798a34b4d94f71063b1ca748f2e7".into(),
    };
    assert_eq!(valid.validate(), Ok(()));
    assert_eq!(
        CreateExperiment {
            target_commit: "main".into(),
            ..valid
        }
        .validate(),
        Err(ControlError::InvalidArgument(
            "target_commit must be a full lowercase SHA-1"
        ))
    );
}
