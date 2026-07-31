use aegisevo_domain::{DomainError, PromotionRecord, PromotionStatus, PromotionTransitionEvidence};

fn fixture_transition_evidence() -> PromotionTransitionEvidence {
    PromotionTransitionEvidence {
        target_pack_id: "repoaegis-v1".to_owned(),
        target_digest: "target-digest-v1".to_owned(),
        evaluator_digest: "fixture-v1".to_owned(),
        gate_decision_id: "gate-pass-17".to_owned(),
        approval_id: Some("approval-operator-17".to_owned()),
        actor_id: "operator-test".to_owned(),
        reason: "hidden validation and safety gates passed".to_owned(),
        workflow_timestamp_ms: 17,
    }
}

fn evaluated() -> PromotionRecord {
    PromotionRecord::new_evaluated(
        "promotion-1",
        "cand_challenger",
        "repoaegis-v1",
        "target-digest-v1",
        "fixture-v1",
        "production",
    )
}

fn transition(record: PromotionRecord, next: PromotionStatus) -> PromotionRecord {
    let version = record.version();
    record
        .transition(version, next, fixture_transition_evidence())
        .expect("fixture transition should be legal")
}

fn fixture_promotion(status: PromotionStatus) -> PromotionRecord {
    match status {
        PromotionStatus::Evaluated => evaluated(),
        PromotionStatus::Challenger => transition(evaluated(), PromotionStatus::Challenger),
        PromotionStatus::Rejected => transition(
            fixture_promotion(PromotionStatus::Challenger),
            PromotionStatus::Rejected,
        ),
        PromotionStatus::Canary => transition(
            fixture_promotion(PromotionStatus::Challenger),
            PromotionStatus::Canary,
        ),
        PromotionStatus::Active => transition(
            fixture_promotion(PromotionStatus::Canary),
            PromotionStatus::Active,
        ),
        PromotionStatus::RolledBack => transition(
            fixture_promotion(PromotionStatus::Active),
            PromotionStatus::RolledBack,
        ),
    }
}

#[test]
fn every_specified_transition_is_legal() {
    let legal = [
        (PromotionStatus::Evaluated, PromotionStatus::Challenger),
        (PromotionStatus::Challenger, PromotionStatus::Rejected),
        (PromotionStatus::Challenger, PromotionStatus::Canary),
        (PromotionStatus::Canary, PromotionStatus::Active),
        (PromotionStatus::Canary, PromotionStatus::RolledBack),
        (PromotionStatus::Active, PromotionStatus::RolledBack),
        (PromotionStatus::RolledBack, PromotionStatus::Challenger),
    ];

    for (from, next) in legal {
        let record = fixture_promotion(from);
        let version = record.version();
        let transitioned = record
            .transition(version, next, fixture_transition_evidence())
            .expect("specified transition should be legal");
        assert_eq!(transitioned.status(), next);
        assert_eq!(transitioned.version(), version + 1);
    }
}

#[test]
fn active_candidate_cannot_return_directly_to_canary() {
    let active = fixture_promotion(PromotionStatus::Active);
    let version = active.version();

    let error = active
        .transition(
            version,
            PromotionStatus::Canary,
            fixture_transition_evidence(),
        )
        .expect_err("active to canary is not a legal transition");

    assert!(matches!(
        error,
        DomainError::IllegalPromotionTransition { .. }
    ));
}

#[test]
fn transition_rejects_stale_optimistic_version() {
    let challenger = fixture_promotion(PromotionStatus::Challenger);
    let actual = challenger.version();

    let error = challenger
        .transition(
            actual - 1,
            PromotionStatus::Canary,
            fixture_transition_evidence(),
        )
        .expect_err("stale version should be rejected");

    assert_eq!(
        error,
        DomainError::VersionConflict {
            expected: actual - 1,
            actual
        }
    );
}

#[test]
fn promotion_rejects_mismatched_target_evidence() {
    let evaluated = fixture_promotion(PromotionStatus::Evaluated);
    let mut evidence = fixture_transition_evidence();
    evidence.target_pack_id = "repoaegis-v2".to_owned();

    let error = evaluated
        .transition(0, PromotionStatus::Challenger, evidence)
        .expect_err("evidence must bind to the promotion target");

    assert_eq!(error, DomainError::PromotionEvidenceMismatch);
}

#[test]
fn canary_transition_requires_an_approval_reference() {
    let challenger = fixture_promotion(PromotionStatus::Challenger);
    let version = challenger.version();
    let mut evidence = fixture_transition_evidence();
    evidence.approval_id = None;

    let error = challenger
        .transition(version, PromotionStatus::Canary, evidence)
        .expect_err("canary requires human approval evidence");

    assert_eq!(error, DomainError::PromotionApprovalRequired);
}

#[test]
fn transition_appends_complete_immutable_history() {
    let evaluated = evaluated();

    let challenger = evaluated
        .transition(
            0,
            PromotionStatus::Challenger,
            fixture_transition_evidence(),
        )
        .expect("valid transition should append history");

    assert_eq!(challenger.history().len(), 1);
    let event = &challenger.history()[0];
    assert_eq!(event.previous_status, PromotionStatus::Evaluated);
    assert_eq!(event.next_status, PromotionStatus::Challenger);
    assert_eq!(event.version, 1);
    assert_eq!(event.actor_id, "operator-test");
    assert_eq!(event.gate_decision_id, "gate-pass-17");
    assert_eq!(event.workflow_timestamp_ms, 17);
    assert!(!event.reason.is_empty());
}
