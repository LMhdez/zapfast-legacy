#!/usr/bin/env python3
"""Offline T22 tests for user-selected safe chat export, protected-content exclusion, export rollback, and explicitly confirmed account/profile controls."""
import sys
sys.dont_write_bytecode = True
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ZFL_LIVE = ROOT / "native" / "abi" / "zfl_live.rs"
IDENTITY_SH = ROOT / "scripts" / "host-checks" / "identity.sh"
WORKFLOW_P69 = ROOT / ".github" / "workflows" / "zapfast-p69-identity.yml"


class ExportAccountControlsTests(unittest.TestCase):
    """EXTRA-12."""

    def test_export_and_account_control_contracts_present(self):
        live = ZFL_LIVE.read_text()
        for snippet in (
            "struct SafeExportItem",
            "struct ChatExportJob",
            "enum AccountControlAction",
            "struct AccountControlPlan",
            "fn export_chat_bundle(",
            "fn rollback_failed_export(",
            "pub(crate) fn offline_export_account_controls_contract(root: &std::path::Path) -> bool",
        ):
            self.assertIn(snippet, live, f"Missing T22 export/account symbol: {snippet}")

    def test_export_account_controls_wired_in_identity_suite(self):
        for path, label in ((IDENTITY_SH, "identity.sh"), (WORKFLOW_P69, "zapfast-p69-identity.yml")):
            text = path.read_text()
            self.assertIn("offline_export_account_controls_contract(root)", text, label)
            self.assertIn("export_account_controls", text, label)
        subprocess.run(
            ["python3", "-B", "scripts/host-regression.py", "verify-equivalence"],
            cwd=ROOT,
            check=True,
        )


if __name__ == "__main__":
    unittest.main(verbosity=2)
