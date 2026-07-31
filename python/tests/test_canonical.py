import json
from pathlib import Path

from aegisevo_evaluator.canonical import candidate_id, canonical_json
from aegisevo_evaluator.contracts import CandidateGenomeV1

REPOSITORY_ROOT = Path(__file__).resolve().parents[2]
FIXTURES = REPOSITORY_ROOT / "contracts" / "v1" / "fixtures"


def test_python_candidate_digest_matches_rust_fixture() -> None:
    payload = json.loads((FIXTURES / "candidate-valid.json").read_text(encoding="utf-8"))
    candidate = CandidateGenomeV1.model_validate(payload)
    expected = (FIXTURES / "candidate-valid.digest").read_text(encoding="ascii").strip()

    assert candidate_id(candidate) == expected


def test_canonical_json_is_independent_of_mapping_insertion_order() -> None:
    left = {"outer": {"b": 2, "a": 1}, "name": "candidate"}
    right = {"name": "candidate", "outer": {"a": 1, "b": 2}}

    assert canonical_json(left) == canonical_json(right)
