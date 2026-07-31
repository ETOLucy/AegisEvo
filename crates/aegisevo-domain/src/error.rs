use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum DomainError {
    #[error("failed to serialize canonical JSON: {0}")]
    Serialization(String),
}
