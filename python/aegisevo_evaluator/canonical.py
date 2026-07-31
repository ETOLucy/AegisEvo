import hashlib
import json
from collections.abc import Mapping

from pydantic import BaseModel

from aegisevo_evaluator.contracts import CandidateGenomeV1


def canonical_json(value: BaseModel | Mapping[str, object]) -> bytes:
    payload = (
        value.model_dump(mode="json", by_alias=True)
        if isinstance(value, BaseModel)
        else dict(value)
    )
    return json.dumps(
        payload,
        sort_keys=True,
        separators=(",", ":"),
        ensure_ascii=False,
        allow_nan=False,
    ).encode("utf-8")


def candidate_id(candidate: CandidateGenomeV1) -> str:
    return f"cand_{hashlib.sha256(canonical_json(candidate)).hexdigest()}"
