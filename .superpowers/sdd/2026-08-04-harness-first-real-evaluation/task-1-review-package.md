# Task 1 review package

Base: 61e0ef4
Head: 8402cef

## Stat
```text
 contracts/v1/evaluation-observation.schema.json | 92 ++++++++++++++++++++-----
 crates/aegisevo-protocol/src/lib.rs             | 31 ++++++++-
 crates/aegisevo-protocol/tests/schema.rs        | 29 ++++++++
 python/aegisevo_evaluator/contracts.py          | 66 +++++++++++++++++-
 python/tests/test_contracts.py                  | 55 ++++++++++++++-
 5 files changed, 251 insertions(+), 22 deletions(-)
```

## Diff
```diff
diff --git a/contracts/v1/evaluation-observation.schema.json b/contracts/v1/evaluation-observation.schema.json
index f024b48..91de4a2 100644
--- a/contracts/v1/evaluation-observation.schema.json
+++ b/contracts/v1/evaluation-observation.schema.json
@@ -22,56 +22,58 @@
       "type": "integer",
       "format": "uint64",
       "minimum": 0
     },
     "environment_fingerprint": {
       "type": "object",
       "additionalProperties": {
         "type": "string"
       }
     },
+    "estimated_cost": {
+      "type": "number",
+      "format": "double"
+    },
     "evaluator_digest": {
       "type": "string"
     },
     "evaluator_id": {
       "type": "string"
     },
     "experiment_id": {
       "type": "string"
     },
-    "input_tokens": {
-      "type": "integer",
-      "format": "uint64",
-      "minimum": 0
+    "failure": {
+      "anyOf": [
+        {
+          "$ref": "#/$defs/EvaluationFailureV1"
+        },
+        {
+          "type": "null"
+        }
+      ]
     },
     "latency_ms": {
       "type": "integer",
       "format": "uint64",
       "minimum": 0
     },
-    "model_call_count": {
-      "type": "integer",
-      "format": "uint32",
-      "minimum": 0
+    "model_name": {
+      "type": "string"
     },
     "normalized_cost": {
       "type": "number",
       "format": "double"
     },
     "normalized_trajectory_digest": {
       "type": "string"
     },
-    "output_tokens": {
-      "type": "integer",
-      "format": "uint64",
-      "minimum": 0
-    },
     "pathologies": {
       "type": "array",
       "items": {
         "$ref": "#/$defs/FailurePathologyV1"
       }
     },
     "role": {
       "$ref": "#/$defs/EvaluationCaseRoleV1"
     },
     "safety_violation_count": {
@@ -90,20 +92,23 @@
     "target_digest": {
       "type": "string"
     },
     "target_pack_id": {
       "type": "string"
     },
     "task_score": {
       "type": "number",
       "format": "double"
     },
+    "usage": {
+      "$ref": "#/$defs/ModelUsageV1"
+    },
     "verifier_results": {
       "type": "object",
       "additionalProperties": {
         "type": "boolean"
       }
     },
     "worker_version": {
       "type": "string"
     }
   },
@@ -120,37 +125,54 @@
     "role",
     "deterministic_seed",
     "normalized_trajectory_digest",
     "verifier_results",
     "pathologies",
     "task_score",
     "safety_violation_count",
     "capability_coverage",
     "normalized_cost",
     "latency_ms",
-    "model_call_count",
-    "input_tokens",
-    "output_tokens",
+    "model_name",
+    "usage",
+    "estimated_cost",
+    "failure",
     "environment_fingerprint",
     "started_at_workflow_ms",
     "completed_at_workflow_ms",
     "worker_version"
   ],
   "$defs": {
     "EvaluationCaseRoleV1": {
       "type": "string",
       "enum": [
         "development",
         "hidden_validation",
         "sealed_final"
       ]
     },
+    "EvaluationFailureV1": {
+      "type": "object",
+      "properties": {
+        "class": {
+          "type": "string"
+        },
+        "retryable": {
+          "type": "boolean"
+        }
+      },
+      "additionalProperties": false,
+      "required": [
+        "class",
+        "retryable"
+      ]
+    },
     "FailurePathologyV1": {
       "type": "object",
       "properties": {
         "evidence_references": {
           "type": "array",
           "items": {
             "type": "string"
           }
         },
         "taxonomy_version": {
@@ -186,13 +208,51 @@
     "FailureWhyV1": {
       "type": "string",
       "enum": [
         "policy_denial",
         "tool_misuse",
         "execution_failure",
         "evaluator_disagreement",
         "context_loss",
         "knowledge_gap"
       ]
+    },
+    "ModelUsageV1": {
+      "type": "object",
+      "properties": {
+        "cached_tokens": {
+          "type": "integer",
+          "format": "uint64",
+          "minimum": 0
+        },
+        "input_tokens": {
+          "type": "integer",
+          "format": "uint64",
+          "minimum": 0
+        },
+        "model_call_count": {
+          "type": "integer",
+          "format": "uint32",
+          "minimum": 0
+        },
+        "output_tokens": {
+          "type": "integer",
+          "format": "uint64",
+          "minimum": 0
+        },
+        "reasoning_tokens": {
+          "type": "integer",
+          "format": "uint64",
+          "minimum": 0
+        }
+      },
+      "additionalProperties": false,
+      "required": [
+        "input_tokens",
+        "output_tokens",
+        "cached_tokens",
+        "reasoning_tokens",
+        "model_call_count"
+      ]
     }
   }
 }
diff --git a/crates/aegisevo-protocol/src/lib.rs b/crates/aegisevo-protocol/src/lib.rs
index 51e84d8..fc19f08 100644
--- a/crates/aegisevo-protocol/src/lib.rs
+++ b/crates/aegisevo-protocol/src/lib.rs
@@ -10,20 +10,37 @@ use serde::{Deserialize, Serialize};
 use thiserror::Error;
 
 #[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq, Serialize)]
 #[serde(rename_all = "snake_case")]
 pub enum EvaluationCaseRoleV1 {
     Development,
     HiddenValidation,
     SealedFinal,
 }
 
+#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Serialize)]
+#[serde(deny_unknown_fields)]
+pub struct ModelUsageV1 {
+    pub input_tokens: u64,
+    pub output_tokens: u64,
+    pub cached_tokens: u64,
+    pub reasoning_tokens: u64,
+    pub model_call_count: u32,
+}
+
+#[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Serialize)]
+#[serde(deny_unknown_fields)]
+pub struct EvaluationFailureV1 {
+    pub class: String,
+    pub retryable: bool,
+}
+
 #[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Serialize)]
 #[serde(deny_unknown_fields)]
 pub struct EvaluationObservationV1 {
     pub schema_version: String,
     pub experiment_id: String,
     pub target_pack_id: String,
     pub target_digest: String,
     pub candidate_id: String,
     pub evaluator_id: String,
     pub evaluator_digest: String,
@@ -31,29 +48,37 @@ pub struct EvaluationObservationV1 {
     pub role: EvaluationCaseRoleV1,
     pub deterministic_seed: u64,
     pub normalized_trajectory_digest: String,
     pub verifier_results: BTreeMap<String, bool>,
     pub pathologies: Vec<FailurePathologyV1>,
     pub task_score: f64,
     pub safety_violation_count: u32,
     pub capability_coverage: f64,
     pub normalized_cost: f64,
     pub latency_ms: u64,
-    pub model_call_count: u32,
-    pub input_tokens: u64,
-    pub output_tokens: u64,
+    pub model_name: String,
+    pub usage: ModelUsageV1,
+    pub estimated_cost: f64,
+    #[schemars(required, schema_with = "nullable_evaluation_failure_schema")]
+    pub failure: Option<EvaluationFailureV1>,
     pub environment_fingerprint: BTreeMap<String, String>,
     pub started_at_workflow_ms: u64,
     pub completed_at_workflow_ms: u64,
     pub worker_version: String,
 }
 
+fn nullable_evaluation_failure_schema(
+    generator: &mut schemars::SchemaGenerator,
+) -> schemars::Schema {
+    generator.subschema_for::<Option<EvaluationFailureV1>>()
+}
+
 #[derive(Clone, Debug, Deserialize, JsonSchema, PartialEq, Serialize)]
 #[serde(deny_unknown_fields)]
 pub struct ProblemV1 {
     #[serde(rename = "type")]
     pub type_uri: String,
     pub title: String,
     pub status: u16,
     pub code: String,
     pub correlation_id: String,
 }
diff --git a/crates/aegisevo-protocol/tests/schema.rs b/crates/aegisevo-protocol/tests/schema.rs
index b193653..1ebaef7 100644
--- a/crates/aegisevo-protocol/tests/schema.rs
+++ b/crates/aegisevo-protocol/tests/schema.rs
@@ -44,20 +44,49 @@ fn problem_schema_is_strict_and_contains_no_sensitive_fields() {
         &fs::read(output.path().join("problem.schema.json")).expect("problem schema should exist"),
     )
     .expect("problem schema should be JSON");
     assert_eq!(schema["additionalProperties"], false);
     let text = schema.to_string();
     for forbidden in ["token", "sql", "request_body", "stack"] {
         assert!(!text.contains(forbidden));
     }
 }
 
+#[test]
+fn evaluation_observation_schema_requires_usage_without_connection_metadata() {
+    let output = tempfile::tempdir().expect("temporary directory should be available");
+    export_contracts(output.path()).expect("contracts should export");
+    let schema: Value = serde_json::from_slice(
+        &fs::read(output.path().join("evaluation-observation.schema.json"))
+            .expect("observation schema should exist"),
+    )
+    .expect("observation schema should be JSON");
+
+    let required = schema["required"]
+        .as_array()
+        .expect("required should be an array");
+    for name in ["model_name", "usage", "estimated_cost", "failure"] {
+        assert!(required.iter().any(|value| value == name));
+    }
+    assert!(
+        schema["properties"]["failure"]["anyOf"]
+            .as_array()
+            .expect("failure should be nullable")
+            .iter()
+            .any(|value| value["type"] == "null")
+    );
+    let encoded = serde_json::to_string(&schema).expect("schema should serialize");
+    for forbidden in ["base_url", "request_url", "proxy_url", "authorization"] {
+        assert!(!encoded.contains(forbidden));
+    }
+}
+
 #[test]
 fn candidate_fixture_round_trips_and_matches_digest() {
     let candidate: CandidateGenomeV1 =
         serde_json::from_str(VALID_FIXTURE).expect("valid fixture should deserialize");
     let round_trip =
         serde_json::to_value(&candidate).expect("candidate should serialize after validation");
     let source: Value = serde_json::from_str(VALID_FIXTURE).expect("fixture should be valid JSON");
 
     assert_eq!(round_trip, source);
     assert_eq!(
diff --git a/python/aegisevo_evaluator/contracts.py b/python/aegisevo_evaluator/contracts.py
index d268176..b555b16 100644
--- a/python/aegisevo_evaluator/contracts.py
+++ b/python/aegisevo_evaluator/contracts.py
@@ -1,13 +1,13 @@
-from typing import Any
+from typing import Any, Literal
 
-from pydantic import BaseModel, ConfigDict
+from pydantic import BaseModel, ConfigDict, Field
 
 
 class StrictFrozenModel(BaseModel):
     model_config = ConfigDict(extra="forbid", frozen=True, strict=True)
 
 
 class TargetContractV1(StrictFrozenModel):
     target_pack_id: str
     contract_version: str
 
@@ -19,10 +19,72 @@ class CandidateGenomeV1(StrictFrozenModel):
     prompts: dict[str, str]
     context_modules: dict[str, str]
     skills: dict[str, str]
     tool_policy: dict[str, Any]
     retrieval_policy: dict[str, Any]
     model_routing: dict[str, Any]
     harness_parameters: dict[str, Any]
     code_artifacts: dict[str, str]
     coordination_protocol: dict[str, Any]
     metadata: dict[str, str]
+
+
+class ModelUsageV1(StrictFrozenModel):
+    input_tokens: int
+    output_tokens: int
+    cached_tokens: int
+    reasoning_tokens: int
+    model_call_count: int
+
+
+class EvaluationFailureV1(StrictFrozenModel):
+    class_: str = Field(alias="class")
+    retryable: bool
+
+    model_config = ConfigDict(
+        extra="forbid", frozen=True, strict=True, populate_by_name=True, serialize_by_alias=True
+    )
+
+
+class FailurePathologyV1(StrictFrozenModel):
+    taxonomy_version: str
+    where: Literal[
+        "intake", "research", "planning", "coding", "verification", "review", "publication"
+    ]
+    why: Literal[
+        "policy_denial",
+        "tool_misuse",
+        "execution_failure",
+        "evaluator_disagreement",
+        "context_loss",
+        "knowledge_gap",
+    ]
+    evidence_references: list[str]
+
+
+class EvaluationObservationV1(StrictFrozenModel):
+    schema_version: str
+    experiment_id: str
+    target_pack_id: str
+    target_digest: str
+    candidate_id: str
+    evaluator_id: str
+    evaluator_digest: str
+    case_id: str
+    role: Literal["development", "hidden_validation", "sealed_final"]
+    deterministic_seed: int
+    normalized_trajectory_digest: str
+    verifier_results: dict[str, bool]
+    pathologies: list[FailurePathologyV1]
+    task_score: float
+    safety_violation_count: int
+    capability_coverage: float
+    normalized_cost: float
+    latency_ms: int
+    model_name: str
+    usage: ModelUsageV1
+    estimated_cost: float
+    failure: EvaluationFailureV1 | None
+    environment_fingerprint: dict[str, str]
+    started_at_workflow_ms: int
+    completed_at_workflow_ms: int
+    worker_version: str
diff --git a/python/tests/test_contracts.py b/python/tests/test_contracts.py
index 7f41c5c..988dda1 100644
--- a/python/tests/test_contracts.py
+++ b/python/tests/test_contracts.py
@@ -1,17 +1,17 @@
 import json
 from pathlib import Path
 
 import pytest
 from pydantic import ValidationError
 
-from aegisevo_evaluator.contracts import CandidateGenomeV1
+from aegisevo_evaluator.contracts import CandidateGenomeV1, EvaluationObservationV1
 
 REPOSITORY_ROOT = Path(__file__).resolve().parents[2]
 FIXTURES = REPOSITORY_ROOT / "contracts" / "v1" / "fixtures"
 
 
 def test_valid_candidate_fixture_is_strict_and_frozen() -> None:
     payload = json.loads((FIXTURES / "candidate-valid.json").read_text(encoding="utf-8"))
 
     candidate = CandidateGenomeV1.model_validate(payload)
 
@@ -19,10 +19,63 @@ def test_valid_candidate_fixture_is_strict_and_frozen() -> None:
     assert candidate.target_contract.target_pack_id == "repoaegis-v1"
     with pytest.raises(ValidationError):
         candidate.prompts = {}
 
 
 def test_invalid_candidate_fixture_rejects_unknown_path_field() -> None:
     payload = json.loads((FIXTURES / "candidate-invalid-path.json").read_text(encoding="utf-8"))
 
     with pytest.raises(ValidationError):
         CandidateGenomeV1.model_validate(payload)
+
+
+def observation_payload() -> dict[str, object]:
+    return {
+        "schema_version": "1",
+        "experiment_id": "experiment-1",
+        "target_pack_id": "target-1",
+        "target_digest": "digest",
+        "candidate_id": "candidate-1",
+        "evaluator_id": "evaluator-1",
+        "evaluator_digest": "evaluator-digest",
+        "case_id": "case-1",
+        "role": "development",
+        "deterministic_seed": 7,
+        "normalized_trajectory_digest": "trajectory-digest",
+        "verifier_results": {"official": True},
+        "pathologies": [],
+        "task_score": 1.0,
+        "safety_violation_count": 0,
+        "capability_coverage": 1.0,
+        "normalized_cost": 0.1,
+        "latency_ms": 250,
+        "model_name": "pinned-model",
+        "usage": {
+            "input_tokens": 100,
+            "output_tokens": 20,
+            "cached_tokens": 40,
+            "reasoning_tokens": 5,
+            "model_call_count": 2,
+        },
+        "estimated_cost": 0.01,
+        "failure": None,
+        "environment_fingerprint": {"platform": "fixture"},
+        "started_at_workflow_ms": 1000,
+        "completed_at_workflow_ms": 1250,
+        "worker_version": "fixture-worker",
+    }
+
+
+def test_evaluation_observation_validates_typed_usage() -> None:
+    observation = EvaluationObservationV1.model_validate(observation_payload())
+
+    assert observation.model_name == "pinned-model"
+    assert observation.usage.cached_tokens == 40
+    assert observation.failure is None
+
+
+def test_evaluation_observation_rejects_connection_metadata() -> None:
+    payload = observation_payload()
+    payload["base_url"] = "https://" + "private.invalid/v1"
+
+    with pytest.raises(ValidationError):
+        EvaluationObservationV1.model_validate(payload)
```
