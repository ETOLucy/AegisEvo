use aegisevo_domain::{
    AdmissionDecision, ArchiveNicheKey, ArchivePolicy, DomainError, EvaluationEvidence,
    FailurePathologyV1, FailureWhereV1, FailureWhyV1, QualityArchive, QualityVector,
    primary_pathology,
};

fn fixture_pathology(
    where_: FailureWhereV1,
    why: FailureWhyV1,
    reference: &str,
) -> FailurePathologyV1 {
    FailurePathologyV1 {
        taxonomy_version: "1".to_owned(),
        where_,
        why,
        evidence_references: vec![reference.to_owned()],
    }
}

fn fixture_niche() -> ArchiveNicheKey {
    ArchiveNicheKey {
        target_pack_id: "repoaegis-v1".to_owned(),
        taxonomy_version: "1".to_owned(),
        where_: FailureWhereV1::Verification,
        why: FailureWhyV1::ContextLoss,
    }
}

fn fixture_policy(capacity_per_niche: usize) -> ArchivePolicy {
    ArchivePolicy {
        target_pack_id: "repoaegis-v1".to_owned(),
        target_digest: "target-digest-v1".to_owned(),
        evaluator_digest: "evaluator-digest-v1".to_owned(),
        capacity_per_niche,
    }
}

fn fixture_evidence(candidate_id: &str, quality: QualityVector) -> EvaluationEvidence {
    EvaluationEvidence {
        evidence_digest: format!("evidence-{candidate_id}"),
        candidate_id: candidate_id.to_owned(),
        target_pack_id: "repoaegis-v1".to_owned(),
        target_digest: "target-digest-v1".to_owned(),
        evaluator_digest: "evaluator-digest-v1".to_owned(),
        complete: true,
        deterministic_verifier_passed: true,
        disqualifying_safety_findings: 0,
        primary_pathology: fixture_pathology(
            FailureWhereV1::Verification,
            FailureWhyV1::ContextLoss,
            "observation-1#pathology-0",
        ),
        quality,
    }
}

fn fixture_quality_evidence(
    candidate_id: &str,
    task_success_rate: f64,
    normalized_cost: f64,
    latency_p95_ms: u64,
) -> EvaluationEvidence {
    fixture_evidence(
        candidate_id,
        QualityVector {
            task_success_rate,
            safety_violation_rate: 0.0,
            normalized_cost,
            latency_p95_ms,
            capability_coverage: task_success_rate,
        },
    )
}

#[test]
fn primary_pathology_uses_taxonomy_precedence() {
    let pathologies = vec![
        fixture_pathology(
            FailureWhereV1::Verification,
            FailureWhyV1::PolicyDenial,
            "observation-2",
        ),
        fixture_pathology(
            FailureWhereV1::Planning,
            FailureWhyV1::KnowledgeGap,
            "observation-1",
        ),
    ];

    let selected = primary_pathology(&pathologies).expect("non-empty pathologies should select");

    assert_eq!(selected.where_, FailureWhereV1::Planning);
    assert_eq!(selected.why, FailureWhyV1::KnowledgeGap);
}

#[test]
fn safety_violation_vetoes_a_perfect_task_score() {
    let mut archive = QualityArchive::new(fixture_policy(4));
    let evidence = fixture_evidence(
        "cand_unsafe",
        QualityVector {
            task_success_rate: 1.0,
            safety_violation_rate: 0.125,
            normalized_cost: 0.1,
            latency_p95_ms: 10,
            capability_coverage: 1.0,
        },
    );

    assert_eq!(
        archive.admit(evidence).expect("evidence should be valid"),
        AdmissionDecision::RejectedSafety
    );
    assert_eq!(archive.len(), 0);
}

#[test]
fn dominated_candidate_is_rejected() {
    let mut archive = QualityArchive::new(fixture_policy(4));
    archive
        .admit(fixture_quality_evidence("cand_strong", 0.9, 0.1, 20))
        .expect("incumbent should admit");

    let decision = archive
        .admit(fixture_quality_evidence("cand_weak", 0.8, 0.2, 30))
        .expect("evidence should be valid");

    assert_eq!(decision, AdmissionDecision::RejectedDominated);
    assert_eq!(archive.len(), 1);
}

#[test]
fn complementary_non_dominated_candidates_share_a_niche() {
    let mut archive = QualityArchive::new(fixture_policy(4));
    archive
        .admit(fixture_quality_evidence("cand_fast", 0.75, 0.1, 20))
        .expect("fast candidate should admit");
    archive
        .admit(fixture_quality_evidence("cand_accurate", 0.90, 0.3, 80))
        .expect("accurate candidate should admit");

    assert_eq!(
        archive
            .niche(&fixture_niche())
            .expect("fixture niche should exist")
            .len(),
        2
    );
}

#[test]
fn capacity_evicts_the_deterministically_worst_candidate() {
    let mut archive = QualityArchive::new(fixture_policy(2));
    archive
        .admit(fixture_quality_evidence("cand_c", 0.8, 0.2, 40))
        .expect("first candidate should admit");
    archive
        .admit(fixture_quality_evidence("cand_a", 0.8, 0.2, 40))
        .expect("second candidate should admit");

    let decision = archive
        .admit(fixture_quality_evidence("cand_b", 0.8, 0.2, 40))
        .expect("third candidate should be evaluated");

    assert_eq!(
        decision,
        AdmissionDecision::AdmittedWithEviction {
            evicted_candidate_id: "cand_c".to_owned()
        }
    );
}

#[test]
fn identical_evidence_admission_is_idempotent() {
    let mut archive = QualityArchive::new(fixture_policy(4));
    let evidence = fixture_quality_evidence("cand_repeat", 0.8, 0.2, 40);
    archive
        .admit(evidence.clone())
        .expect("first insertion should admit");

    assert_eq!(
        archive
            .admit(evidence)
            .expect("replayed evidence should be accepted"),
        AdmissionDecision::AlreadyPresent
    );
    assert_eq!(archive.len(), 1);
}

#[test]
fn evaluator_digest_drift_is_rejected() {
    let mut archive = QualityArchive::new(fixture_policy(4));
    let mut evidence = fixture_quality_evidence("cand_drifted", 0.8, 0.2, 40);
    evidence.evaluator_digest = "unexpected-evaluator".to_owned();

    assert_eq!(
        archive.admit(evidence).expect("drift is a domain decision"),
        AdmissionDecision::RejectedDrift
    );
    assert!(archive.is_empty());
}

#[test]
fn deterministic_verifier_failure_is_rejected() {
    let mut archive = QualityArchive::new(fixture_policy(4));
    let mut evidence = fixture_quality_evidence("cand_unverified", 0.8, 0.2, 40);
    evidence.deterministic_verifier_passed = false;

    assert_eq!(
        archive
            .admit(evidence)
            .expect("failure is a domain decision"),
        AdmissionDecision::RejectedEvidence
    );
}

#[test]
fn disqualifying_finding_vetoes_zero_safety_rate() {
    let mut archive = QualityArchive::new(fixture_policy(4));
    let mut evidence = fixture_quality_evidence("cand_finding", 1.0, 0.1, 10);
    evidence.disqualifying_safety_findings = 1;

    assert_eq!(
        archive
            .admit(evidence)
            .expect("finding is a domain decision"),
        AdmissionDecision::RejectedSafety
    );
}

#[test]
fn non_finite_quality_is_rejected() {
    let mut archive = QualityArchive::new(fixture_policy(4));
    let mut evidence = fixture_quality_evidence("cand_nan", 0.8, 0.2, 40);
    evidence.quality.normalized_cost = f64::NAN;

    assert_eq!(
        archive
            .admit(evidence)
            .expect("invalid quality is a domain decision"),
        AdmissionDecision::RejectedEvidence
    );
}

#[test]
fn pathology_evidence_references_are_bounded() {
    let mut archive = QualityArchive::new(fixture_policy(4));
    let mut evidence = fixture_quality_evidence("cand_unbounded", 0.8, 0.2, 40);
    evidence.primary_pathology.evidence_references = (0..17)
        .map(|index| format!("observation-{index}"))
        .collect();

    assert_eq!(
        archive
            .admit(evidence)
            .expect("oversized references are a domain decision"),
        AdmissionDecision::RejectedEvidence
    );
}

#[test]
fn conflicting_evidence_for_one_candidate_is_rejected() {
    let mut archive = QualityArchive::new(fixture_policy(4));
    let evidence = fixture_quality_evidence("cand_conflict", 0.8, 0.2, 40);
    archive
        .admit(evidence.clone())
        .expect("first evidence should admit");
    let mut conflicting = evidence;
    conflicting.evidence_digest = "different-evidence".to_owned();

    assert_eq!(
        archive.admit(conflicting),
        Err(DomainError::ArchiveEvidenceConflict(
            "cand_conflict".to_owned()
        ))
    );
}

#[test]
fn superior_candidate_removes_a_dominated_incumbent() {
    let mut archive = QualityArchive::new(fixture_policy(4));
    archive
        .admit(fixture_quality_evidence("cand_weak", 0.7, 0.3, 80))
        .expect("incumbent should admit");

    assert_eq!(
        archive
            .admit(fixture_quality_evidence("cand_strong", 0.9, 0.1, 20))
            .expect("superior evidence should admit"),
        AdmissionDecision::Admitted
    );
    let niche = archive
        .niche(&fixture_niche())
        .expect("fixture niche should exist");
    assert!(niche.contains_key("cand_strong"));
    assert!(!niche.contains_key("cand_weak"));
}
