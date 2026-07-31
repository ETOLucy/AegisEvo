use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(
    Clone, Copy, Debug, Deserialize, Eq, JsonSchema, Ord, PartialEq, PartialOrd, Serialize,
)]
#[serde(rename_all = "snake_case")]
pub enum FailureWhereV1 {
    Intake,
    Research,
    Planning,
    Coding,
    Verification,
    Review,
    Publication,
}

#[derive(
    Clone, Copy, Debug, Deserialize, Eq, JsonSchema, Ord, PartialEq, PartialOrd, Serialize,
)]
#[serde(rename_all = "snake_case")]
pub enum FailureWhyV1 {
    PolicyDenial,
    ToolMisuse,
    ExecutionFailure,
    EvaluatorDisagreement,
    ContextLoss,
    KnowledgeGap,
}

#[derive(Clone, Debug, Deserialize, Eq, JsonSchema, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FailurePathologyV1 {
    pub taxonomy_version: String,
    #[serde(rename = "where")]
    pub where_: FailureWhereV1,
    pub why: FailureWhyV1,
    pub evidence_references: Vec<String>,
}

pub fn primary_pathology(pathologies: &[FailurePathologyV1]) -> Option<&FailurePathologyV1> {
    pathologies.iter().min_by(|left, right| {
        left.where_
            .cmp(&right.where_)
            .then_with(|| left.why.cmp(&right.why))
            .then_with(|| left.evidence_references.cmp(&right.evidence_references))
    })
}
