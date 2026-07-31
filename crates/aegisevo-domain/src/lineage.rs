use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{DomainError, ProposalKind};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CandidateRecord {
    pub candidate_id: String,
    pub genome_digest: String,
    pub genome_schema_version: String,
    pub target_pack_id: String,
    pub experiment_id: String,
    pub created_at_workflow_ms: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LineageEdge {
    pub parent_candidate_id: String,
    pub child_candidate_id: String,
    pub proposal_kind: ProposalKind,
    pub structured_patch_digest: String,
    pub proposer_version: String,
    pub experiment_id: String,
    pub created_at_workflow_ms: u64,
}

#[derive(Clone, Debug, Default)]
pub struct LineageDag {
    records: BTreeMap<String, CandidateRecord>,
    parents: BTreeMap<String, BTreeSet<String>>,
    children: BTreeMap<String, BTreeSet<String>>,
}

impl LineageDag {
    pub fn insert_candidate(
        &mut self,
        record: CandidateRecord,
        edges: &[LineageEdge],
    ) -> Result<(), DomainError> {
        if self.records.contains_key(&record.candidate_id) {
            return Err(DomainError::CandidateAlreadyExists(record.candidate_id));
        }

        let parent_ids = self.validate_edges(&record, edges)?;
        let candidate_id = record.candidate_id.clone();
        for parent_id in &parent_ids {
            self.children
                .entry(parent_id.clone())
                .or_default()
                .insert(candidate_id.clone());
        }
        self.children.entry(candidate_id.clone()).or_default();
        self.parents.insert(candidate_id.clone(), parent_ids);
        self.records.insert(candidate_id, record);
        Ok(())
    }

    pub fn ancestors(&self, candidate_id: &str) -> Result<BTreeSet<String>, DomainError> {
        if !self.records.contains_key(candidate_id) {
            return Err(DomainError::CandidateNotFound(candidate_id.to_owned()));
        }

        let mut ancestors = BTreeSet::new();
        let mut pending = self
            .parents
            .get(candidate_id)
            .into_iter()
            .flatten()
            .cloned()
            .collect::<Vec<_>>();
        while let Some(parent_id) = pending.pop() {
            if ancestors.insert(parent_id.clone()) {
                pending.extend(self.parents.get(&parent_id).into_iter().flatten().cloned());
            }
        }
        Ok(ancestors)
    }

    pub fn children(&self, candidate_id: &str) -> Result<BTreeSet<String>, DomainError> {
        if !self.records.contains_key(candidate_id) {
            return Err(DomainError::CandidateNotFound(candidate_id.to_owned()));
        }
        Ok(self.children.get(candidate_id).cloned().unwrap_or_default())
    }

    fn validate_edges(
        &self,
        record: &CandidateRecord,
        edges: &[LineageEdge],
    ) -> Result<BTreeSet<String>, DomainError> {
        if edges.is_empty() {
            return Ok(BTreeSet::new());
        }

        let proposal_kind = edges[0].proposal_kind;
        if edges.iter().any(|edge| edge.proposal_kind != proposal_kind) {
            return Err(DomainError::MixedLineageOperation);
        }
        let expected = match proposal_kind {
            ProposalKind::Mutation => 1,
            ProposalKind::Crossover => 2,
        };
        if edges.len() != expected {
            return Err(DomainError::InvalidLineageEdgeCount {
                expected,
                actual: edges.len(),
            });
        }

        let mut parent_ids = BTreeSet::new();
        for edge in edges {
            if edge.child_candidate_id != record.candidate_id {
                return Err(DomainError::LineageChildMismatch {
                    expected: record.candidate_id.clone(),
                    actual: edge.child_candidate_id.clone(),
                });
            }
            if edge.experiment_id != record.experiment_id {
                return Err(DomainError::LineageProvenanceMismatch);
            }
            if edge.parent_candidate_id == record.candidate_id {
                return Err(DomainError::LineageCycle);
            }
            if !parent_ids.insert(edge.parent_candidate_id.clone()) {
                return Err(DomainError::DuplicateLineageParent(
                    edge.parent_candidate_id.clone(),
                ));
            }
            if !self.records.contains_key(&edge.parent_candidate_id) {
                return Err(DomainError::CandidateNotFound(
                    edge.parent_candidate_id.clone(),
                ));
            }
            if self
                .ancestors(&edge.parent_candidate_id)?
                .contains(&record.candidate_id)
            {
                return Err(DomainError::LineageCycle);
            }
        }
        Ok(parent_ids)
    }
}
