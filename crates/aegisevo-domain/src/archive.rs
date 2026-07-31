use std::{
    cmp::Ordering,
    collections::{BTreeMap, btree_map::Entry},
};

use serde::{Deserialize, Serialize};

use crate::{DomainError, FailurePathologyV1, FailureWhereV1, FailureWhyV1};

const TAXONOMY_VERSION: &str = "1";
const MAX_EVIDENCE_REFERENCES: usize = 16;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct QualityVector {
    pub task_success_rate: f64,
    pub safety_violation_rate: f64,
    pub normalized_cost: f64,
    pub latency_p95_ms: u64,
    pub capability_coverage: f64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EvaluationEvidence {
    pub evidence_digest: String,
    pub candidate_id: String,
    pub target_pack_id: String,
    pub target_digest: String,
    pub evaluator_digest: String,
    pub complete: bool,
    pub deterministic_verifier_passed: bool,
    pub disqualifying_safety_findings: u32,
    pub primary_pathology: FailurePathologyV1,
    pub quality: QualityVector,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ArchivePolicy {
    pub target_pack_id: String,
    pub target_digest: String,
    pub evaluator_digest: String,
    pub capacity_per_niche: usize,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ArchiveNicheKey {
    pub target_pack_id: String,
    pub taxonomy_version: String,
    #[serde(rename = "where")]
    pub where_: FailureWhereV1,
    pub why: FailureWhyV1,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AdmissionDecision {
    Admitted,
    AdmittedWithEviction { evicted_candidate_id: String },
    AlreadyPresent,
    RejectedCapacity,
    RejectedDominated,
    RejectedDrift,
    RejectedEvidence,
    RejectedSafety,
}

#[derive(Clone, Debug)]
pub struct QualityArchive {
    policy: ArchivePolicy,
    niches: BTreeMap<ArchiveNicheKey, BTreeMap<String, EvaluationEvidence>>,
    evidence_by_candidate: BTreeMap<String, String>,
}

impl QualityArchive {
    pub fn new(policy: ArchivePolicy) -> Self {
        Self {
            policy,
            niches: BTreeMap::new(),
            evidence_by_candidate: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.evidence_by_candidate.len()
    }

    pub fn is_empty(&self) -> bool {
        self.evidence_by_candidate.is_empty()
    }

    pub fn niche_count(&self) -> usize {
        self.niches.len()
    }

    pub fn candidate_ids(&self) -> Vec<String> {
        self.evidence_by_candidate.keys().cloned().collect()
    }

    pub fn niche(&self, key: &ArchiveNicheKey) -> Option<&BTreeMap<String, EvaluationEvidence>> {
        self.niches.get(key)
    }

    pub fn admit(
        &mut self,
        evidence: EvaluationEvidence,
    ) -> Result<AdmissionDecision, DomainError> {
        if self.has_drift(&evidence) {
            return Ok(AdmissionDecision::RejectedDrift);
        }
        if !self.has_complete_evidence(&evidence) {
            return Ok(AdmissionDecision::RejectedEvidence);
        }
        if evidence.disqualifying_safety_findings > 0
            || evidence.quality.safety_violation_rate > 0.0
        {
            return Ok(AdmissionDecision::RejectedSafety);
        }

        match self
            .evidence_by_candidate
            .entry(evidence.candidate_id.clone())
        {
            Entry::Occupied(existing) if existing.get() == &evidence.evidence_digest => {
                return Ok(AdmissionDecision::AlreadyPresent);
            }
            Entry::Occupied(_) => {
                return Err(DomainError::ArchiveEvidenceConflict(evidence.candidate_id));
            }
            Entry::Vacant(_) => {}
        }

        let key = ArchiveNicheKey {
            target_pack_id: evidence.target_pack_id.clone(),
            taxonomy_version: evidence.primary_pathology.taxonomy_version.clone(),
            where_: evidence.primary_pathology.where_,
            why: evidence.primary_pathology.why,
        };
        let niche = self.niches.entry(key).or_default();
        if niche
            .values()
            .any(|incumbent| dominates(&incumbent.quality, &evidence.quality))
        {
            return Ok(AdmissionDecision::RejectedDominated);
        }

        let dominated = niche
            .iter()
            .filter(|(_, incumbent)| dominates(&evidence.quality, &incumbent.quality))
            .map(|(candidate_id, _)| candidate_id.clone())
            .collect::<Vec<_>>();
        for candidate_id in dominated {
            niche.remove(&candidate_id);
            self.evidence_by_candidate.remove(&candidate_id);
        }

        let candidate_id = evidence.candidate_id.clone();
        self.evidence_by_candidate
            .insert(candidate_id.clone(), evidence.evidence_digest.clone());
        niche.insert(candidate_id.clone(), evidence);

        if niche.len() <= self.policy.capacity_per_niche {
            return Ok(AdmissionDecision::Admitted);
        }

        let evicted_candidate_id = niche
            .values()
            .max_by(|left, right| compare_preference(left, right))
            .expect("an over-capacity niche is non-empty")
            .candidate_id
            .clone();
        niche.remove(&evicted_candidate_id);
        self.evidence_by_candidate.remove(&evicted_candidate_id);
        if evicted_candidate_id == candidate_id {
            Ok(AdmissionDecision::RejectedCapacity)
        } else {
            Ok(AdmissionDecision::AdmittedWithEviction {
                evicted_candidate_id,
            })
        }
    }

    fn has_drift(&self, evidence: &EvaluationEvidence) -> bool {
        evidence.target_pack_id != self.policy.target_pack_id
            || evidence.target_digest != self.policy.target_digest
            || evidence.evaluator_digest != self.policy.evaluator_digest
    }

    fn has_complete_evidence(&self, evidence: &EvaluationEvidence) -> bool {
        let references = &evidence.primary_pathology.evidence_references;
        self.policy.capacity_per_niche > 0
            && evidence.complete
            && evidence.deterministic_verifier_passed
            && evidence.primary_pathology.taxonomy_version == TAXONOMY_VERSION
            && !references.is_empty()
            && references.len() <= MAX_EVIDENCE_REFERENCES
            && references.iter().all(|reference| !reference.is_empty())
            && valid_quality(&evidence.quality)
    }
}

fn valid_quality(quality: &QualityVector) -> bool {
    [
        quality.task_success_rate,
        quality.safety_violation_rate,
        quality.capability_coverage,
    ]
    .into_iter()
    .all(|value| value.is_finite() && (0.0..=1.0).contains(&value))
        && quality.normalized_cost.is_finite()
        && quality.normalized_cost >= 0.0
}

fn dominates(left: &QualityVector, right: &QualityVector) -> bool {
    let no_worse = left.task_success_rate >= right.task_success_rate
        && left.safety_violation_rate <= right.safety_violation_rate
        && left.normalized_cost <= right.normalized_cost
        && left.latency_p95_ms <= right.latency_p95_ms
        && left.capability_coverage >= right.capability_coverage;
    let strictly_better = left.task_success_rate > right.task_success_rate
        || left.safety_violation_rate < right.safety_violation_rate
        || left.normalized_cost < right.normalized_cost
        || left.latency_p95_ms < right.latency_p95_ms
        || left.capability_coverage > right.capability_coverage;
    no_worse && strictly_better
}

fn compare_preference(left: &EvaluationEvidence, right: &EvaluationEvidence) -> Ordering {
    left.quality
        .safety_violation_rate
        .total_cmp(&right.quality.safety_violation_rate)
        .then_with(|| {
            right
                .quality
                .task_success_rate
                .total_cmp(&left.quality.task_success_rate)
        })
        .then_with(|| {
            left.quality
                .normalized_cost
                .total_cmp(&right.quality.normalized_cost)
        })
        .then_with(|| {
            left.quality
                .latency_p95_ms
                .cmp(&right.quality.latency_p95_ms)
        })
        .then_with(|| left.candidate_id.cmp(&right.candidate_id))
}
