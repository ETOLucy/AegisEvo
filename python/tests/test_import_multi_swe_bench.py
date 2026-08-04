from __future__ import annotations

import pytest
from scripts.import_multi_swe_bench import convert_instance


def fixture(language: str = "rust") -> dict[str, object]:
    return {
        "org": "fixture-org",
        "repo": "fixture-repo",
        "pull_number": 17,
        "base_commit": "a" * 40,
        "test_patch": "diff --git a/test b/test\n",
        "patch": "diff --git a/src b/src\n",
        "language": language,
        "test_command": ["cargo", "test", "--workspace"],
        "setup_commands": [["cargo", "fetch", "--locked"]],
    }


def test_convert_instance_emits_strict_local_manifest() -> None:
    converted = convert_instance(fixture(), "hidden_validation")

    assert converted["schema_version"] == "benchmark-case/v1"
    assert converted["benchmark_id"] == "multi-swe-bench"
    assert converted["case_id"] == "fixture-org/fixture-repo#17"
    assert converted["role"] == "hidden_validation"
    assert converted["target_commit"] == "a" * 40
    assert converted["gold_patch"] == "diff --git a/src b/src\n"
    assert converted["test_patch"] == "diff --git a/test b/test\n"
    assert converted["official_test"] == {
        "tool": "cargo",
        "arguments": ["test", "--workspace"],
    }
    assert converted["setup_actions"] == [
        {"tool": "cargo", "arguments": ["fetch", "--locked"]}
    ]
    encoded_keys = str(sorted(converted)).lower()
    for forbidden in ["url", "endpoint", "proxy", "credential", "authorization"]:
        assert forbidden not in encoded_keys


def test_convert_instance_rejects_non_rust_and_missing_fields() -> None:
    with pytest.raises(ValueError, match="Rust"):
        convert_instance(fixture("python"), "development")

    incomplete = fixture()
    incomplete.pop("base_commit")
    with pytest.raises(ValueError, match="base_commit"):
        convert_instance(incomplete, "development")

    invalid_setup = fixture()
    invalid_setup["setup_commands"] = [["python", "setup.py"]]
    with pytest.raises(ValueError, match="cargo"):
        convert_instance(invalid_setup, "development")
