from __future__ import annotations

import hashlib
import json
import subprocess
import sys
from pathlib import Path

import pytest
from scripts.finalize_swebench_candidate import finalize_candidate
from scripts.prepare_swebench_protocol import prepare_protocol


def _instances() -> list[dict[str, object]]:
    records: list[dict[str, object]] = []
    for index in range(12):
        records.append(
            {
                "instance_id": f"repo{index % 3}__project-{index}",
                "repo": f"owner/repo{index % 3}",
                "base_commit": hashlib.sha1(str(index).encode()).hexdigest(),
                "problem_statement": f"Fix public issue {index}",
                "patch": f"gold patch {index}",
                "test_patch": f"hidden tests {index}",
                "FAIL_TO_PASS": [f"test_regression_{index}"],
                "PASS_TO_PASS": ["test_existing"],
                "version": "1.0",
            }
        )
    return records


def test_protocol_is_deterministic_disjoint_and_agent_safe(tmp_path: Path) -> None:
    first = tmp_path / "first"
    second = tmp_path / "second"

    first_protocol = prepare_protocol(
        _instances(),
        output_directory=first,
        seed=17,
        calibration_count=2,
        development_count=4,
        frozen_count=6,
        repoaegis_commit="a" * 40,
        target_pack_digest="sha256:" + "b" * 64,
        model_revision="deepseek-chat@2026-08-06",
        maximum_spend_cny="50",
        generation_seed=23,
        per_task_budget_cny="1",
        maximum_call_cost_cny="0.25",
        cache_hit_input_cny_per_million="0.028",
        cache_miss_input_cny_per_million="0.14",
        output_cny_per_million="0.28",
    )
    second_protocol = prepare_protocol(
        list(reversed(_instances())),
        output_directory=second,
        seed=17,
        calibration_count=2,
        development_count=4,
        frozen_count=6,
        repoaegis_commit="a" * 40,
        target_pack_digest="sha256:" + "b" * 64,
        model_revision="deepseek-chat@2026-08-06",
        maximum_spend_cny="50",
        generation_seed=23,
        per_task_budget_cny="1",
        maximum_call_cost_cny="0.25",
        cache_hit_input_cny_per_million="0.028",
        cache_miss_input_cny_per_million="0.14",
        output_cny_per_million="0.28",
    )

    assert first_protocol == second_protocol
    assert (first / "protocol.json").read_bytes() == (second / "protocol.json").read_bytes()
    roles = first_protocol["task_roles"]
    all_ids = roles["calibration"] + roles["development"] + roles["frozen"]
    assert len(all_ids) == len(set(all_ids)) == 12
    baseline = first_protocol["arms"]["baseline"]
    candidate = first_protocol["arms"]["candidate"]
    assert baseline["status"] == "ready"
    assert baseline["generation_config"] == {
        "max_context_rounds": 1,
        "max_context_tool_calls": 8,
        "max_iterations": 3,
        "max_patch_attempts": 3,
    }
    assert baseline["generation_config_digest"] == (
        "sha256:30428a964e153e425a62852d1134a4386dece315a2afbfc02a612b2004cd50ff"
    )
    assert candidate["status"] == "pending_development_analysis"
    assert candidate["mode"] == "repoaegis"
    assert candidate["task_ids"] == roles["frozen"]
    assert candidate["generation_seed"] == 23
    assert candidate["per_task_budget_cny"] == "1"
    assert candidate["allowed_change_count"] == 1
    assert candidate["allowed_generation_config_fields"] == [
        "max_context_rounds",
        "max_context_tool_calls",
        "max_iterations",
        "max_patch_attempts",
    ]
    assert first_protocol["maximum_call_cost_cny"] == "0.25"
    assert first_protocol["model_api_style"] == "chat-json"
    assert first_protocol["provider_sampling"] == {
        "temperature": 0,
        "provider_seed_supported": False,
        "generation_seed_scope": "orchestration_only",
    }
    assert first_protocol["cost_rates_cny_per_million"] == {
        "cache_hit_input": "0.028",
        "cache_miss_input": "0.14",
        "output": "0.28",
    }

    task_text = (first / "agent-tasks.jsonl").read_text(encoding="utf-8")
    assert "gold patch" not in task_text
    assert "hidden tests" not in task_text
    assert "FAIL_TO_PASS" not in task_text
    assert "PASS_TO_PASS" not in task_text
    assert set(json.loads(task_text.splitlines()[0])) == {
        "instance_id",
        "repo",
        "base_commit",
        "problem_statement",
    }


def test_protocol_allows_no_development_tasks_and_freezes_four_task_baseline(
    tmp_path: Path,
) -> None:
    protocol = prepare_protocol(
        _instances()[:10],
        output_directory=tmp_path,
        seed=17,
        calibration_count=2,
        development_count=0,
        frozen_count=8,
        repoaegis_commit="a" * 40,
        target_pack_digest="sha256:" + "b" * 64,
        model_revision="deepseek-v4-flash@2026-08-06",
        maximum_spend_cny="20",
        generation_seed=23,
        per_task_budget_cny="1",
        maximum_call_cost_cny="0.5",
        cache_hit_input_cny_per_million="0.02",
        cache_miss_input_cny_per_million="1",
        output_cny_per_million="2",
        baseline_count=4,
        pricing_observed_at="2026-08-06",
        pricing_timezone="Asia/Shanghai",
    )

    roles = protocol["task_roles"]
    assert roles["development"] == []
    assert len(roles["calibration"]) == 2
    assert len(roles["frozen"]) == 8
    assert protocol["arms"]["baseline"]["mode"] == "direct_generation"
    assert protocol["arms"]["baseline"]["task_ids"] == roles["frozen"][:4]
    assert protocol["arms"]["candidate"]["task_ids"] == roles["frozen"]
    assert protocol["arms"]["baseline"]["generation_config"] == {
        "max_context_rounds": 1,
        "max_context_tool_calls": 8,
        "max_iterations": 3,
        "max_patch_attempts": 3,
    }
    assert protocol["arms"]["candidate"]["generation_config"] == {
        "max_context_rounds": 1,
        "max_context_tool_calls": 8,
        "max_iterations": 3,
        "max_patch_attempts": 3,
    }
    assert protocol["arms"]["baseline"]["generation_config_digest"] == (
        "sha256:30428a964e153e425a62852d1134a4386dece315a2afbfc02a612b2004cd50ff"
    )
    assert protocol["arms"]["candidate"]["generation_config_digest"] == (
        "sha256:30428a964e153e425a62852d1134a4386dece315a2afbfc02a612b2004cd50ff"
    )
    assert protocol["statistical_significance"]["enabled"] is False
    assert protocol["automatic_promotion"]["enabled"] is False
    assert protocol["pricing_evidence"] == {
        "model_revision": "deepseek-v4-flash@2026-08-06",
        "observed_at": "2026-08-06",
        "timezone": "Asia/Shanghai",
        "rates_cny_per_million": {
            "cache_hit_input": "0.02",
            "cache_miss_input": "1",
            "output": "2",
        },
    }
    assert protocol["usage_evidence_fields"] == [
        "recorded_at",
        "timezone",
        "model_revision",
        "cache_hit_input_tokens",
        "cache_miss_input_tokens",
        "output_tokens",
        "rates_cny_per_million",
        "computed_cost_cny",
        "evidence_precision",
    ]


def test_protocol_rejects_duplicate_or_insufficient_instances(tmp_path: Path) -> None:
    duplicated = _instances()
    duplicated[-1] = duplicated[0]

    with pytest.raises(ValueError, match="unique"):
        prepare_protocol(
            duplicated,
            output_directory=tmp_path,
            seed=17,
            calibration_count=2,
            development_count=4,
            frozen_count=6,
            repoaegis_commit="a" * 40,
            target_pack_digest="sha256:" + "b" * 64,
            model_revision="deepseek-chat@2026-08-06",
            maximum_spend_cny="50",
            generation_seed=23,
            per_task_budget_cny="1",
            maximum_call_cost_cny="0.25",
            cache_hit_input_cny_per_million="0.028",
            cache_miss_input_cny_per_million="0.14",
            output_cny_per_million="0.28",
        )


def test_protocol_stratifies_selection_across_repositories(tmp_path: Path) -> None:
    instances = [
        {
            "instance_id": f"major-{index}",
            "repo": "owner/major",
            "base_commit": hashlib.sha1(f"major-{index}".encode()).hexdigest(),
            "problem_statement": f"Fix major issue {index}",
        }
        for index in range(20)
    ]
    instances.extend(
        [
            {
                "instance_id": "minor-a",
                "repo": "owner/minor-a",
                "base_commit": hashlib.sha1(b"minor-a").hexdigest(),
                "problem_statement": "Fix minor issue A",
            },
            {
                "instance_id": "minor-b",
                "repo": "owner/minor-b",
                "base_commit": hashlib.sha1(b"minor-b").hexdigest(),
                "problem_statement": "Fix minor issue B",
            },
        ]
    )

    protocol = prepare_protocol(
        instances,
        output_directory=tmp_path,
        seed=17,
        calibration_count=1,
        development_count=1,
        frozen_count=1,
        repoaegis_commit="a" * 40,
        target_pack_digest="sha256:" + "b" * 64,
        model_revision="deepseek-chat@2026-08-06",
        maximum_spend_cny="50",
        generation_seed=23,
        per_task_budget_cny="1",
        maximum_call_cost_cny="0.25",
        cache_hit_input_cny_per_million="0.028",
        cache_miss_input_cny_per_million="0.14",
        output_cny_per_million="0.28",
    )

    selected_ids = {
        instance_id
        for role_ids in protocol["task_roles"].values()
        for instance_id in role_ids
    }
    selected_repositories = {
        instance["repo"] for instance in instances if instance["instance_id"] in selected_ids
    }
    assert selected_repositories == {"owner/major", "owner/minor-a", "owner/minor-b"}


def test_cli_rejects_dataset_payload_from_standard_output(tmp_path: Path) -> None:
    dataset = tmp_path / "dataset.jsonl"
    dataset.write_text(
        "".join(json.dumps(item) + "\n" for item in _instances()), encoding="utf-8"
    )
    result = subprocess.run(
        [
            sys.executable,
            "scripts/prepare_swebench_protocol.py",
            "--input",
            str(dataset),
            "--output-directory",
            str(tmp_path / "out"),
            "--calibration-count",
            "2",
            "--development-count",
            "4",
            "--frozen-count",
            "6",
            "--repoaegis-commit",
            "a" * 40,
            "--target-pack-digest",
            "sha256:" + "b" * 64,
            "--model-revision",
            "deepseek-chat@2026-08-06",
            "--maximum-spend-cny",
            "50",
            "--generation-seed",
            "23",
            "--per-task-budget-cny",
            "1",
            "--maximum-call-cost-cny",
            "0.25",
            "--cache-hit-input-cny-per-million",
            "0.028",
            "--cache-miss-input-cny-per-million",
            "0.14",
            "--output-cny-per-million",
            "0.28",
            "--pricing-observed-at",
            "2026-08-06",
            "--pricing-timezone",
            "Asia/Shanghai",
        ],
        cwd=Path(__file__).parents[2],
        capture_output=True,
        text=True,
        check=False,
    )

    assert result.returncode == 0
    assert "Fix public issue" not in result.stdout
    assert "protocol_digest=sha256:" in result.stdout


def test_candidate_finalization_changes_exactly_one_predeclared_field(tmp_path: Path) -> None:
    protocol = prepare_protocol(
        _instances(),
        output_directory=tmp_path,
        seed=17,
        calibration_count=2,
        development_count=4,
        frozen_count=6,
        repoaegis_commit="a" * 40,
        target_pack_digest="sha256:" + "b" * 64,
        model_revision="deepseek-chat@2026-08-06",
        maximum_spend_cny="50",
        generation_seed=23,
        per_task_budget_cny="1",
        maximum_call_cost_cny="0.25",
        cache_hit_input_cny_per_million="0.028",
        cache_miss_input_cny_per_million="0.14",
        output_cny_per_million="0.28",
    )

    finalized = finalize_candidate(
        protocol,
        candidate_config={
            "max_context_rounds": 2,
            "max_context_tool_calls": 8,
            "max_iterations": 3,
            "max_patch_attempts": 3,
        },
        development_evidence_digest="sha256:" + "c" * 64,
        change_rationale="Development failures were dominated by missing repository context.",
    )

    assert finalized["task_roles"] == protocol["task_roles"]
    assert finalized["arms"]["candidate"]["status"] == "ready"
    assert finalized["arms"]["candidate"]["generation_config"]["max_context_rounds"] == 2
    assert finalized["arms"]["candidate"]["changed_fields"] == ["max_context_rounds"]
    assert finalized["protocol_digest"] != protocol["protocol_digest"]


def test_candidate_finalization_rejects_multiple_changes(tmp_path: Path) -> None:
    protocol = prepare_protocol(
        _instances(),
        output_directory=tmp_path,
        seed=17,
        calibration_count=2,
        development_count=4,
        frozen_count=6,
        repoaegis_commit="a" * 40,
        target_pack_digest="sha256:" + "b" * 64,
        model_revision="deepseek-chat@2026-08-06",
        maximum_spend_cny="50",
        generation_seed=23,
        per_task_budget_cny="1",
        maximum_call_cost_cny="0.25",
        cache_hit_input_cny_per_million="0.028",
        cache_miss_input_cny_per_million="0.14",
        output_cny_per_million="0.28",
    )

    with pytest.raises(ValueError, match="exactly one"):
        finalize_candidate(
            protocol,
            candidate_config={
                "max_context_rounds": 2,
                "max_context_tool_calls": 10,
                "max_iterations": 3,
                "max_patch_attempts": 3,
            },
            development_evidence_digest="sha256:" + "c" * 64,
            change_rationale="Two changes are not a bounded candidate.",
        )
