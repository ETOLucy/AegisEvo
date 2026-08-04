from __future__ import annotations

from pathlib import Path

import pytest
from scripts.check_docs import scan_paths, scan_publication_tree

REPOSITORY_ROOT = Path(__file__).resolve().parents[2]
THREAT_MODEL = REPOSITORY_ROOT / "docs" / "threat-model.md"
RELEASE_REPORT = REPOSITORY_ROOT / "docs" / "phase-1a-release-report.md"


def test_publication_tree_has_no_private_material() -> None:
    assert scan_publication_tree(REPOSITORY_ROOT) == []


@pytest.mark.parametrize(
    ("name", "value"),
    [
        ("openai.txt", "sk-" + "a" * 32),
        ("github.txt", "github_pat_" + "a" * 24),
        ("proxy.txt", "http://" + "127.0.0.1:" + "7897"),
        ("path.txt", "C:" + "\\Users\\" + "private-user\\project"),
    ],
)
def test_scanner_detects_forbidden_shapes(tmp_path: Path, name: str, value: str) -> None:
    candidate = tmp_path / name
    candidate.write_text(value, encoding="utf-8")

    findings = scan_paths([candidate])

    assert len(findings) == 1
    assert findings[0].path == candidate


@pytest.mark.parametrize(
    ("content", "kind"),
    [
        (
            "OPENAI_" + "BASE_URL=" + "https://" + "private.example/v1",
            "private model endpoint",
        ),
        (
            "OPENAI_" + "API_BASE=" + "https://" + "private.example",
            "private model endpoint",
        ),
        (
            "HTTPS_" + "PROXY=" + "http://" + "proxy.internal:8080",
            "private proxy configuration",
        ),
        (
            '\"base_' + 'url\": \"' + "https://" + 'private.example/v1\"',
            "private model endpoint",
        ),
        (
            "base_" + "url = \"" + "https://" + 'private.example/v1\"',
            "private model endpoint",
        ),
        (
            "base_" + "url: " + "https://" + "private.example/v1",
            "private model endpoint",
        ),
        (
            '\"HTTPS_' + 'PROXY\": \"' + "http://" + 'proxy.invalid\"',
            "private proxy configuration",
        ),
        (
            "HTTPS_" + "PROXY: " + "http://" + "proxy.invalid",
            "private proxy configuration",
        ),
    ],
)
def test_publication_scanner_rejects_private_connection_metadata(
    tmp_path: Path, content: str, kind: str
) -> None:
    path = tmp_path / "candidate.txt"
    path.write_text(content, encoding="utf-8")

    findings = scan_paths([path])

    assert [finding.kind for finding in findings] == [kind]
    formatted = f"{findings[0].path.name} contains {findings[0].kind}"
    assert "private.example" not in formatted
    assert "proxy.invalid" not in formatted


@pytest.mark.parametrize(
    "relative_path",
    [
        ".env",
        "sealed/final-cases.json",
        "hidden/validation-cases.json",
        "trajectories/raw-model-output.jsonl",
        "model_outputs/generation.json",
    ],
)
def test_scanner_rejects_publication_only_paths(
    tmp_path: Path, relative_path: str
) -> None:
    candidate = tmp_path / relative_path
    candidate.parent.mkdir(parents=True, exist_ok=True)
    candidate.write_text("{}\n", encoding="utf-8")

    findings = scan_paths([candidate], root=tmp_path)

    assert len(findings) == 1
    assert findings[0].path == candidate


def test_ci_and_gitignore_gate_dependency_and_dump_risks() -> None:
    workflow = (REPOSITORY_ROOT / ".github" / "workflows" / "ci.yml").read_text(
        encoding="utf-8"
    )
    gitignore = (REPOSITORY_ROOT / ".gitignore").read_text(encoding="utf-8")

    assert "cargo audit" in workflow
    assert "python -m pip_audit python --strict" in workflow
    for ignored in [
        ".generated-contracts/",
        "trajectories/",
        "model_outputs/",
        "*.jsonl",
    ]:
        assert ignored in gitignore


def test_security_documents_are_evidence_backed() -> None:
    threat_model = THREAT_MODEL.read_text(encoding="utf-8")
    release_report = RELEASE_REPORT.read_text(encoding="utf-8")

    for heading in [
        "## Executive summary",
        "## Scope and assumptions",
        "## System model",
        "## Assets and security objectives",
        "## Attacker model",
        "## Entry points and attack surfaces",
        "## Top abuse paths",
        "## Threat model table",
        "## Criticality calibration",
        "## Focus paths for security review",
    ]:
        assert heading in threat_model
    for threat_id in ["TM-001", "TM-002", "TM-003", "TM-004", "TM-005"]:
        assert threat_id in threat_model
    assert "61 Rust tests" in release_report
    assert "24 Python tests" in release_report
    assert "cargo-audit 0.22.2" in release_report
    assert "pip-audit 2.10.1" in release_report
    assert "not executed" in release_report
