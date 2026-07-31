mod canonical;
mod error;
mod genome;

pub use canonical::{candidate_id, canonical_json};
pub use error::DomainError;
pub use genome::{CandidateGenomeV1, TargetContractV1};
