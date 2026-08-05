use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum DomainError {
    #[error("failed to serialize canonical JSON: {0}")]
    Serialization(String),
    #[error("invalid target pack: {0}")]
    InvalidTargetPack(String),
    #[error("invalid structured patch: {0}")]
    InvalidPatch(String),
    #[error("patch path is outside the allowed roots: {path}")]
    PatchDenied { path: String },
    #[error("expected {expected} parent candidates, received {actual}")]
    InvalidParentCount { expected: usize, actual: usize },
    #[error("crossover requires two distinct parent candidates")]
    DistinctParentsRequired,
    #[error("parent candidate ID at index {index} does not match its genome")]
    ParentIdMismatch { index: usize },
    #[error("invalid canonical candidate ID: {0}")]
    InvalidCandidateId(String),
    #[error("patch operation is not enabled in Phase 1A: {operation}")]
    UnsupportedPatchOperation { operation: String },
    #[error("failed to apply structured patch: {0}")]
    PatchApplication(String),
    #[error("candidate already exists: {0}")]
    CandidateAlreadyExists(String),
    #[error("candidate not found: {0}")]
    CandidateNotFound(String),
    #[error("lineage would contain a cycle")]
    LineageCycle,
    #[error("duplicate lineage parent: {0}")]
    DuplicateLineageParent(String),
    #[error("expected {expected} lineage edges, received {actual}")]
    InvalidLineageEdgeCount { expected: usize, actual: usize },
    #[error("lineage edges must use one proposal kind")]
    MixedLineageOperation,
    #[error("lineage edge child {actual} does not match candidate {expected}")]
    LineageChildMismatch { expected: String, actual: String },
    #[error("lineage edge provenance does not match the candidate record")]
    LineageProvenanceMismatch,
    #[error("candidate has conflicting immutable archive evidence: {0}")]
    ArchiveEvidenceConflict(String),
    #[error("invalid statistical input: {0}")]
    StatisticalInput(String),
    #[error("invalid baseline qualification: {0}")]
    InvalidBaselineQualification(String),
    #[error("invalid evidence chain: {0}")]
    InvalidEvidenceChain(String),
    #[error("illegal promotion transition from {from} to {to}")]
    IllegalPromotionTransition { from: String, to: String },
    #[error("optimistic version conflict: expected {expected}, actual {actual}")]
    VersionConflict { expected: u64, actual: u64 },
    #[error("promotion evidence does not match target or evaluator")]
    PromotionEvidenceMismatch,
    #[error("promotion transition evidence is incomplete: {0}")]
    IncompletePromotionEvidence(String),
    #[error("promotion to canary requires an approval reference")]
    PromotionApprovalRequired,
}
