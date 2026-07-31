use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TargetContractV1 {
    pub target_pack_id: String,
    pub contract_version: String,
}

#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CandidateGenomeV1 {
    pub schema_version: String,
    pub target_contract: TargetContractV1,
    pub graph: Vec<String>,
    pub prompts: BTreeMap<String, String>,
    pub context_modules: BTreeMap<String, String>,
    pub skills: BTreeMap<String, String>,
    pub tool_policy: BTreeMap<String, Value>,
    pub retrieval_policy: BTreeMap<String, Value>,
    pub model_routing: BTreeMap<String, Value>,
    pub harness_parameters: BTreeMap<String, Value>,
    pub code_artifacts: BTreeMap<String, String>,
    pub coordination_protocol: BTreeMap<String, Value>,
    pub metadata: BTreeMap<String, String>,
}
