from typing import Any

from pydantic import BaseModel, ConfigDict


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
