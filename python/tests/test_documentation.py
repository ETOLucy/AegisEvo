from __future__ import annotations

import json
import re
import subprocess
import sys
from pathlib import Path

import pytest
from scripts.check_docs import (
    check_demo_metrics,
    check_generated_contracts,
    check_phase_1b_ci_boundaries,
    check_phase_1b_evidence,
    check_relative_links,
)

REPOSITORY_ROOT = Path(__file__).resolve().parents[2]
README = REPOSITORY_ROOT / "README.md"
ARCHITECTURE = REPOSITORY_ROOT / "docs" / "architecture.md"
REAL_EVALUATION = REPOSITORY_ROOT / "docs" / "operations" / "real-evaluation.md"
EVIDENCE = REPOSITORY_ROOT / "docs" / "evidence" / "phase-1a-demo.json"
SWEBENCH_EVIDENCE = (
    REPOSITORY_ROOT / "docs" / "evidence" / "swebench" / "holdout-v2-summary.json"
)
SWEBENCH_PROTOCOL = REPOSITORY_ROOT / "evaluation" / "swebench" / "protocol.json"
THREAT_MODEL = REPOSITORY_ROOT / "docs" / "threat-model.md"
README_ZH = REPOSITORY_ROOT / "README.zh-CN.md"
CHECK_DOCS = REPOSITORY_ROOT / "scripts" / "check_docs.py"
CI_WORKFLOW = REPOSITORY_ROOT / ".github" / "workflows" / "ci.yml"
API_FLOW_TEST = REPOSITORY_ROOT / "crates" / "aegisevo-api" / "tests" / "api_flow.rs"

FULL_NAME = "AegisEvo"
DESCRIPTION = "Governed agent evolution and evaluation through sandboxed, benchmark-gated search."


def test_real_evaluation_guide_states_claim_boundaries_and_privacy() -> None:
    guide = REAL_EVALUATION.read_text(encoding="utf-8")
    for arm in ["baseline", "random search", "AegisEvo"]:
        assert arm in guide
    assert "Calibration is not a quality result" in guide
    assert "frozen protocol" in guide
    assert "100 or more" in guide
    assert "OPENAI_API_KEY" in guide
    assert "OPENAI_MODEL" in guide
    assert "OPENAI_MODEL_VERSION" in guide
    assert "evaluation prepare-freeze" in guide
    assert "evaluation search" in guide
    assert "search-pool/v1" in guide
    assert "random winner" in guide.lower()
    assert "evolution winner" in guide.lower()
    assert "same task-seed" in guide.lower()
    for option in ["--evaluator-digest", "--benchmark-digest", "--time-limit-ms"]:
        assert guide.count(option) >= 3
    for step in [
        "Prepare the freeze input",
        "Review the freeze input",
        "Seal the reviewed input",
        "Run the untouched final set",
        "Generate the comparison",
    ]:
        assert step in guide
    assert "new untouched final set" in guide
    assert re.search(r"https?://", guide) is None
    assert "OPENAI_BASE_URL=" not in guide
    assert "OPENAI_API_BASE=" not in guide


def test_api_database_flow_requires_postgres_integration_feature() -> None:
    source = API_FLOW_TEST.read_text(encoding="utf-8")
    assert source.startswith('#![cfg(feature = "postgres-integration")]\n')


def test_ci_boundary_checker_rejects_ungated_database_test() -> None:
    workflow = CI_WORKFLOW.read_text(encoding="utf-8")
    errors = check_phase_1b_ci_boundaries(workflow, "use sqlx::PgPool;\n")
    assert "API database integration test is not feature-gated" in errors


def test_ci_boundary_checker_rejects_missing_postgres_environment() -> None:
    workflow = CI_WORKFLOW.read_text(encoding="utf-8").replace(
        "      DATABASE_URL:", "      REMOVED_DB_URL:"
    )
    api_source = '#![cfg(feature = "postgres-integration")]\n'
    errors = check_phase_1b_ci_boundaries(workflow, api_source)
    assert "PostgreSQL CI job is missing DATABASE_URL" in errors


@pytest.mark.parametrize(
    ("old", "replacement", "expected"),
    [
        (
            "      DATABASE_URL:",
            "      REMOVED_DB_URL:\n# DATABASE_URL:",
            "PostgreSQL CI job is missing DATABASE_URL",
        ),
        (
            "        run: cargo test -p aegisevo-storage --features postgres-integration",
            "        run: cargo test -p aegisevo-storage\n"
            "# cargo test -p aegisevo-storage --features postgres-integration",
            "storage integration tests do not enable postgres-integration",
        ),
        (
            "        run: cargo test -p aegisevo-api --features postgres-integration",
            "        run: cargo test -p aegisevo-api\n"
            "# cargo test -p aegisevo-api --features postgres-integration",
            "API integration tests do not enable postgres-integration",
        ),
    ],
)
def test_ci_boundary_checker_scopes_postgres_markers_to_job(
    old: str, replacement: str, expected: str
) -> None:
    workflow = CI_WORKFLOW.read_text(encoding="utf-8").replace(old, replacement)
    api_source = '#![cfg(feature = "postgres-integration")]\n'

    errors = check_phase_1b_ci_boundaries(workflow, api_source)

    assert expected in errors


def test_ci_boundary_checker_rejects_all_features_in_portable_tests() -> None:
    workflow = CI_WORKFLOW.read_text(encoding="utf-8").replace(
        "run: cargo test --workspace", "run: cargo test --workspace --all-features"
    )
    api_source = '#![cfg(feature = "postgres-integration")]\n'

    errors = check_phase_1b_ci_boundaries(workflow, api_source)

    assert "portable Rust tests enable database integration features" in errors


def test_readme_identity_metrics_and_limitations_match_evidence() -> None:
    evidence = json.loads(EVIDENCE.read_text(encoding="utf-8"))
    readme = README.read_text(encoding="utf-8")

    assert '<h1 align="center">AegisEvo</h1>' in readme
    assert readme.strip().startswith("<p align=\"center\">")
    assert FULL_NAME in readme
    assert DESCRIPTION in readme
    assert f"{evidence['candidate_count']} candidates" in readme
    assert f"{evidence['case_count']} cases" in readme
    assert f"{evidence['niche_count']} pathology niches" in readme
    assert "live-model improvement" not in readme.lower()
    assert "does not measure model-quality improvement" in readme
    assert "The original fixture needs Rust 1.97.1 and Cargo" in readme
    assert "durable flow additionally needs PostgreSQL" in readme
    assert "does not measure model-quality improvement" in readme
    assert "does not" in readme and "claim production readiness" in readme


def test_swebench_summary_keeps_all_frozen_tasks_in_the_denominator() -> None:
    evidence = json.loads(SWEBENCH_EVIDENCE.read_text(encoding="utf-8"))
    generation = evidence["generation_outcomes"]
    harness = evidence["official_harness"]
    result = evidence["strict_result"]
    cases = evidence["cases"]

    assert evidence["now_consumed"] is True
    assert len(cases) == generation["frozen_tasks"] == result["total"] == 8
    assert len({case["instance_id"] for case in cases}) == 8
    assert generation["predictions_generated"] + generation["generation_failures"] == 8
    assert harness["submitted_predictions"] == generation["predictions_generated"] == 4
    assert result["resolved"] == harness["resolved_predictions"] == 3
    assert result["resolved_rate"] == result["resolved"] / result["total"]

    usage = evidence["usage"]
    assert usage["total_tokens"] == sum(
        usage[field]
        for field in (
            "cache_hit_input_tokens",
            "cache_miss_input_tokens",
            "output_tokens",
        )
    )
    assert not any("cny" in key.lower() for key in usage)


def test_public_swebench_protocol_redacts_monetary_values() -> None:
    protocol = json.loads(SWEBENCH_PROTOCOL.read_text(encoding="utf-8"))
    publication = protocol["publication_view"]

    assert publication["source_protocol_digest"] == protocol["protocol_digest"]
    assert publication["redacted_fields"]
    serialized = json.dumps(protocol, sort_keys=True)
    assert '"maximum_spend_cny"' not in serialized
    assert '"per_task_budget_cny"' not in serialized
    assert '"rates_cny_per_million"' not in serialized


def test_architecture_matches_implemented_workspace_and_ownership_boundary() -> None:
    architecture = ARCHITECTURE.read_text(encoding="utf-8")
    workspace_members = sorted(
        manifest.parent.name
        for manifest in (REPOSITORY_ROOT / "crates").glob("*/Cargo.toml")
    )

    for member in workspace_members:
        assert f"`{member}`" in architecture
    assert "`aegisevo-storage` owns migrations" in architecture
    assert "`aegisevo-api` adapts strict HTTP requests" in architecture
    assert "`aegisevo-worker` evaluates the" in architecture
    assert "explicitly assigned structured harness case" in architecture
    assert (
        "Rust owns archive admission, statistical gates, and promotion transitions." in architecture
    )
    assert "Python does not decide archive admission or promotion." in architecture
    assert "Phase 1B adds a durable" in architecture
    assert "PostgreSQL 17" in architecture


def test_relative_markdown_links_resolve() -> None:
    markdown_files = [README, README_ZH, ARCHITECTURE, REAL_EVALUATION, THREAT_MODEL]
    link_pattern = re.compile(r"\[[^\]]+\]\(([^)]+)\)")
    missing: list[str] = []

    for markdown_file in markdown_files:
        content = markdown_file.read_text(encoding="utf-8")
        for target in link_pattern.findall(content):
            if "://" in target or target.startswith("#"):
                continue
            resolved = (markdown_file.parent / target.split("#", maxsplit=1)[0]).resolve()
            if not resolved.exists():
                missing.append(f"{markdown_file.relative_to(REPOSITORY_ROOT)} -> {target}")

    assert missing == []


def test_documentation_checker_accepts_the_current_repository() -> None:
    result = subprocess.run(
        [sys.executable, str(CHECK_DOCS)],
        cwd=REPOSITORY_ROOT,
        check=False,
        capture_output=True,
        text=True,
    )

    assert result.returncode == 0, result.stdout + result.stderr


def test_ci_runs_portable_and_postgres_phase_1b_gates() -> None:
    workflow = CI_WORKFLOW.read_text(encoding="utf-8")

    for command in [
        "cargo fmt --all -- --check",
        "cargo clippy --workspace --all-targets --all-features -- -D warnings",
        "cargo test --workspace",
        "python -m ruff check python scripts",
        "python -m mypy python/aegisevo_evaluator scripts/check_docs.py",
        "python -m pytest python/tests -q",
        "python scripts/check_docs.py",
    ]:
        assert command in workflow
    assert "postgres:17-bookworm" in workflow
    assert "cargo test -p aegisevo-storage --features postgres-integration" in workflow
    assert "cargo test -p aegisevo-api --features postgres-integration" in workflow
    assert "cargo audit --ignore RUSTSEC-2023-0071" in workflow
    assert workflow.count("--ignore RUSTSEC-") == 1
    assert "cargo tree -i rsa -e normal" in workflow
    assert 'rsa_tree="$(cargo tree -i rsa -e normal 2>&1)" || {' in workflow
    assert 'echo "Unable to inspect RSA dependency path" >&2' in workflow
    assert "grep -q '^rsa ' <<< \"$rsa_tree\"" in workflow
    assert "if cargo tree -i rsa -e normal 2>&1 | grep" not in workflow
    assert "OPENAI_API_KEY" not in workflow
    assert "GITHUB_TOKEN" not in workflow


def test_checker_rejects_stale_demo_metrics() -> None:
    evidence: dict[str, object] = {
        "candidate_count": 12,
        "case_count": 8,
        "niche_count": 4,
    }

    assert check_demo_metrics("stale README", evidence) == [
        "README is missing generated candidate_count: 12 candidates",
        "README is missing generated case_count: 8 cases",
        "README is missing generated niche_count: 4 pathology niches",
    ]


def test_checker_rejects_unproven_phase_1b_evidence(tmp_path: Path) -> None:
    evidence = tmp_path / "phase-1b.json"
    evidence.write_text(
        json.dumps({"schema_version": "phase-1b/v1", "tenant_isolation": False}),
        encoding="utf-8",
    )

    errors = check_phase_1b_evidence(evidence)
    assert "Phase 1B evidence keys do not match the bounded contract" in errors
    assert "Phase 1B evidence did not prove tenant_isolation" in errors


def test_checker_rejects_a_broken_relative_link(tmp_path: Path) -> None:
    markdown = tmp_path / "README.md"
    markdown.write_text("[missing](docs/missing.md)\n", encoding="utf-8")

    assert check_relative_links([markdown], tmp_path) == [
        "README.md has missing link: docs/missing.md"
    ]


def test_checker_rejects_generated_contract_drift(tmp_path: Path) -> None:
    committed = tmp_path / "committed"
    generated = tmp_path / "generated"
    committed.mkdir()
    generated.mkdir()
    (committed / "benchmark-case.schema.json").write_text("{}\n", encoding="utf-8")
    (generated / "benchmark-case.schema.json").write_text("{}\n", encoding="utf-8")
    (committed / "candidate-genome.schema.json").write_text("{}\n", encoding="utf-8")
    (generated / "candidate-genome.schema.json").write_text(
        '{"changed":true}\n', encoding="utf-8"
    )
    (committed / "evaluation-observation.schema.json").write_text("{}\n", encoding="utf-8")
    (generated / "evaluation-observation.schema.json").write_text("{}\n", encoding="utf-8")
    (committed / "problem.schema.json").write_text("{}\n", encoding="utf-8")
    (generated / "problem.schema.json").write_text("{}\n", encoding="utf-8")

    assert check_generated_contracts(committed, generated) == [
        "generated contract differs: candidate-genome.schema.json"
    ]
