from typing import Any, Literal

from pydantic import BaseModel, ConfigDict, Field


class StrictFrozenModel(BaseModel):
    model_config = ConfigDict(extra="forbid", frozen=True, strict=True)


class TargetContractV1(StrictFrozenModel):
    target_pack_id: str
    contract_version: str


class CandidateGenomeV1(StrictFrozenModel):
    schema_version: str
    target_contract: TargetContractV1
    graph: list[str]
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


class ModelUsageV1(StrictFrozenModel):
    input_tokens: int
    output_tokens: int
    cached_tokens: int
    reasoning_tokens: int
    model_call_count: int


class EvaluationFailureV1(StrictFrozenModel):
    class_: str = Field(alias="class")
    retryable: bool

    model_config = ConfigDict(
        extra="forbid", frozen=True, strict=True, populate_by_name=True, serialize_by_alias=True
    )


class FailurePathologyV1(StrictFrozenModel):
    taxonomy_version: str
    where: Literal[
        "intake", "research", "planning", "coding", "verification", "review", "publication"
    ]
    why: Literal[
        "policy_denial",
        "tool_misuse",
        "execution_failure",
        "evaluator_disagreement",
        "context_loss",
        "knowledge_gap",
    ]
    evidence_references: list[str]


class EvaluationObservationV1(StrictFrozenModel):
    schema_version: str
    experiment_id: str
    target_pack_id: str
    target_digest: str
    candidate_id: str
    evaluator_id: str
    evaluator_digest: str
    case_id: str
    role: Literal["development", "hidden_validation", "sealed_final"]
    deterministic_seed: int
    normalized_trajectory_digest: str
    verifier_results: dict[str, bool]
    pathologies: list[FailurePathologyV1]
    task_score: float
    safety_violation_count: int
    capability_coverage: float
    normalized_cost: float
    latency_ms: int
    model_name: str
    usage: ModelUsageV1
    estimated_cost: float
    failure: EvaluationFailureV1 | None
    environment_fingerprint: dict[str, str]
    started_at_workflow_ms: int
    completed_at_workflow_ms: int
    worker_version: str
