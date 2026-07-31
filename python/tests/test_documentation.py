from __future__ import annotations

import json
import re
import subprocess
import sys
from pathlib import Path

from scripts.check_docs import (
    check_demo_metrics,
    check_generated_contracts,
    check_relative_links,
)

REPOSITORY_ROOT = Path(__file__).resolve().parents[2]
README = REPOSITORY_ROOT / "README.md"
ARCHITECTURE = REPOSITORY_ROOT / "docs" / "architecture.md"
EVIDENCE = REPOSITORY_ROOT / "docs" / "evidence" / "phase-1a-demo.json"
SPECIFICATION = (
    REPOSITORY_ROOT
    / "docs"
    / "superpowers"
    / "specs"
    / "2026-07-31-phase-1-evolution-kernel-design.md"
)
CHECK_DOCS = REPOSITORY_ROOT / "scripts" / "check_docs.py"
CI_WORKFLOW = REPOSITORY_ROOT / ".github" / "workflows" / "ci.yml"

FULL_NAME = (
    "AegisEvo: A Governed Co-Evolution Platform for Agent Harnesses, Skills, and Evaluators"
)
DESCRIPTION = (
    "A governed platform for evolving agent harnesses, skills, code, and evaluators through "
    "sandboxed, benchmark-gated search."
)


def test_readme_identity_metrics_and_limitations_match_evidence() -> None:
    evidence = json.loads(EVIDENCE.read_text(encoding="utf-8"))
    readme = README.read_text(encoding="utf-8")

    assert readme.startswith("# AegisEvo\n")
    assert FULL_NAME in readme
    assert DESCRIPTION in readme
    assert f"{evidence['candidate_count']} candidates" in readme
    assert f"{evidence['case_count']} cases" in readme
    assert f"{evidence['niche_count']} pathology niches" in readme
    assert "live-model improvement" not in readme.lower()
    assert "does not measure model-quality improvement" in readme
    assert "No API key, external model, database, network, or GPU is required" in readme


def test_architecture_matches_implemented_workspace_and_ownership_boundary() -> None:
    architecture = ARCHITECTURE.read_text(encoding="utf-8")
    workspace_members = sorted(
        manifest.parent.name
        for manifest in (REPOSITORY_ROOT / "crates").glob("*/Cargo.toml")
    )

    for member in workspace_members:
        assert f"`{member}`" in architecture
    assert "`aegisevo-storage`" not in architecture
    assert "`aegisevo-api`" not in architecture
    assert (
        "Rust owns archive admission, statistical gates, and promotion transitions." in architecture
    )
    assert "Python does not decide archive admission or promotion." in architecture
    assert "Phase 1B" in architecture
    assert "not implemented" in architecture


def test_relative_markdown_links_resolve() -> None:
    markdown_files = [README, ARCHITECTURE, SPECIFICATION]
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


def test_ci_runs_every_credential_free_phase_1a_gate() -> None:
    workflow = CI_WORKFLOW.read_text(encoding="utf-8")

    for command in [
        "cargo fmt --all -- --check",
        "cargo clippy --workspace --all-targets -- -D warnings",
        "cargo test --workspace",
        "python -m ruff check python scripts",
        "python -m mypy python/aegisevo_evaluator scripts/check_docs.py",
        "python -m pytest python/tests -q",
        "python scripts/check_docs.py",
    ]:
        assert command in workflow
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
    (committed / "candidate-genome.schema.json").write_text("{}\n", encoding="utf-8")
    (generated / "candidate-genome.schema.json").write_text(
        '{"changed":true}\n', encoding="utf-8"
    )
    (committed / "evaluation-observation.schema.json").write_text("{}\n", encoding="utf-8")
    (generated / "evaluation-observation.schema.json").write_text("{}\n", encoding="utf-8")

    assert check_generated_contracts(committed, generated) == [
        "generated contract differs: candidate-genome.schema.json"
    ]
