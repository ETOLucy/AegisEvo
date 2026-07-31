mod canonical;
mod error;
mod genome;
mod lineage;
mod patch;

pub use canonical::{candidate_id, canonical_json};
pub use error::DomainError;
pub use genome::{CandidateGenomeV1, TargetContractV1};
pub use lineage::{CandidateRecord, LineageDag, LineageEdge};
pub use patch::{ProposalKind, StructuredPatchV1, apply_structured_patch};
