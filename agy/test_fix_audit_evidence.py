"""Reconcile the corrective manifest with the normative Issue #5 inventory."""
from copy import deepcopy
import hashlib
import json
from pathlib import Path
import unittest

from validate_readiness import load

ROOT = Path(__file__).resolve().parents[1]
BASELINE = "4c12ee84583f15aaec8ccb8250683f70a8a7c6cf"
HISTORICAL = "e5c280fdabad4f0d1143bf96d7f4dcaa61f44dd1"
ISSUE = "https://github.com/LMhdez/zapfast-legacy/issues/5#issuecomment-"
INVENTORY_SHA256 = "378bd354c53d26df28c37049145b066dbf062d9fe67b7adb2bb15fe0737494a4"
RESIDUALS = {"ZFL-A01-003", "ZFL-A07-004", *(f"ZFL-A10-00{n}" for n in (1, 3, 4, 5, 6))}
TRACES = {
    "ZFL-A00-001": ("duplicate-evidence-revision", "Duplicated evidence_revision", "T26/P8-02",
                    "test_repo_offline_engineering_evidence_has_no_duplicate_keys"),
    "ZFL-A00-002": ("invalid-package-verifier-cli", "eight-argument package verifier", "T26/P8-02",
                    "test_ssh_runbook_uses_8_args_and_strict_ssh_checks"),
    "ZFL-A00-003": ("wrong-preview-quiescence-process", "instead of ZapFastPreview", "T26/P8-02/H03",
                    "test_phase6_a09_runbook_fixes_present"),
    "ZFL-A10-001": ("static-ffi-wiring-false-positive", "Textual symbol or selector counts", "P4-01/D14",
                    "scripts/test-ui-residual-contracts.py"),
}


def validate_manifest(raw):
    evidence = load(raw)
    findings = evidence["findings"]
    inventory = [(id, row["source"], row["severity"]) for id, row in sorted(findings.items())]
    digest = hashlib.sha256(json.dumps(inventory, ensure_ascii=False, separators=(",", ":")).encode())
    if evidence["schema"] != 2 or len(findings) != 80 or digest.hexdigest() != INVENTORY_SHA256:
        raise ValueError("the 80 ID/source/severity mappings must match A11/CP01")
    if set(evidence["residual_ids"]) != RESIDUALS or len(evidence["residual_ids"]) != len(RESIDUALS):
        raise ValueError("invalid residual inventory")
    if (evidence["residual_baseline_commit"] != BASELINE or evidence["historical_audit_commit"] != HISTORICAL
            or evidence["normative_backlog_checkpoint"] != ISSUE + "7443575150"
            or evidence["residual_checkpoint"] != ISSUE + "7443675734"
            or evidence["physical_acceptance"] != "PENDING_PHYSICAL"
            or evidence["h04_owner_decision"] != "approved_option_a"):
        raise ValueError("invalid audit provenance or acceptance disposition")
    for id in RESIDUALS | TRACES.keys():
        row = findings[id]
        expected_sha = BASELINE if id in RESIDUALS else HISTORICAL
        if row["source_revision"] != expected_sha or not all(row[key] for key in ("criterion", "root_cause", "verification")):
            raise ValueError(f"{id}: incomplete provenance")
        if id in RESIDUALS and row["residual_checkpoint"] != ISSUE + (
            "7443675734" if id in {"ZFL-A01-003", "ZFL-A10-003"} else "7443575150"
        ):
            raise ValueError(f"{id}: incorrect residual checkpoint")
    for id, (defect, cause, criterion, test) in TRACES.items():
        row = findings[id]
        if (row["defect"] != defect or cause not in row["root_cause"] or row["criterion"] != criterion
                or not any(ref.endswith(test) for ref in row["verification"])):
            raise ValueError(f"{id}: incorrect defect mapping")


class AuditEvidence(unittest.TestCase):
    def setUp(self):
        self.raw = (ROOT / "agy/fix-audit-01-evidence.json").read_text()

    def test_exact_backlog_and_trace(self):
        validate_manifest(self.raw)
        previous = json.loads(self.raw)["findings"]
        for n in range(1, 6):
            self.assertEqual(previous[f"SMOKE-{n:02}"]["status"], "FIXED_OFFLINE_CI_PENDING_PHYSICAL")

    def test_duplicate_and_misassigned_ids_fail(self):
        with self.assertRaisesRegex(ValueError, "duplicate"):
            validate_manifest(self.raw.replace('"SMOKE-01":', '"SMOKE-01": {}, "SMOKE-01":', 1))
        for field in ("root_cause", "verification", "criterion", "defect", "source_revision"):
            with self.subTest(field=field):
                evidence = deepcopy(json.loads(self.raw))
                rows = evidence["findings"]
                rows["ZFL-A00-002"][field] = "incorrect source" if field == "source_revision" else rows["ZFL-A00-003"][field]
                with self.assertRaisesRegex(ValueError, "ZFL-A00-002"):
                    validate_manifest(json.dumps(evidence))
