import json
from pathlib import Path

import pytest
from pydantic import ValidationError

from aegisevo_evaluator.contracts import CandidateGenomeV1

REPOSITORY_ROOT = Path(__file__).resolve().parents[2]
FIXTURES = REPOSITORY_ROOT / "contracts" / "v1" / "fixtures"


def test_valid_candidate_fixture_is_strict_and_frozen() -> None:
    payload = json.loads((FIXTURES / "candidate-valid.json").read_text(encoding="utf-8"))

    candidate = CandidateGenomeV1.model_validate(payload)

    assert candidate.schema_version == "1"
    assert candidate.target_contract.target_pack_id == "repoaegis-v1"
    with pytest.raises(ValidationError):
        candidate.prompts = {}


def test_invalid_candidate_fixture_rejects_unknown_path_field() -> None:
    payload = json.loads((FIXTURES / "candidate-invalid-path.json").read_text(encoding="utf-8"))

    with pytest.raises(ValidationError):
        CandidateGenomeV1.model_validate(payload)
