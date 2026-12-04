#!/usr/bin/env python3
"""Offline T06 history sync, archive-backed dialogs, and EXTRA-09 message classification tests."""
import sys
sys.dont_write_bytecode = True
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ZFL_LIVE = ROOT / "native" / "abi" / "zfl_live.rs"
BACKEND_M = ROOT / "native" / "ui" / "ZFLLiveBackend.m"
IDENTITY_SH = ROOT / "scripts" / "host-checks" / "identity.sh"
WORKFLOW_P69 = ROOT / ".github" / "workflows" / "zapfast-p69-identity.yml"


class HistoryAndClassificationTests(unittest.TestCase):
    """P5-01 / P5-04 / MSG-06 / EXTRA-09: bounded history & message classification."""

    def test_extra09_classification_helper_and_markers(self):
        live = ZFL_LIVE.read_text()
        for snippet in (
            "enum MessageClassification",
            "associated_child_message.is_set()",
            "album_message.is_set()",
            "group_status_mention_message.is_set()",
            "message_association.is_set()",
            "secret_encrypted_message.is_set()",
            "[Unsupported message]",
            "pub(crate) fn offline_classification_contract() -> bool",
        ):
            self.assertIn(snippet, live, f"Missing EXTRA-09 classification logic: {snippet}")

    def test_classification_contract_wired_in_identity_suite(self):
        for path, label in ((IDENTITY_SH, "identity.sh"), (WORKFLOW_P69, "zapfast-p69-identity.yml")):
            text = path.read_text()
            self.assertIn("offline_classification_contract()", text, label)
            self.assertIn("classification", text, label)
        subprocess.run(
            ["python3", "scripts/host-regression.py", "verify-equivalence"],
            cwd=ROOT,
            check=True,
        )

    def test_backend_history_paging_and_dialog_summaries_preserved(self):
        m = BACKEND_M.read_text()
        for snippet in (
            "loadSavedDialogPage:",
            "mergeDialogSummary:",
            "zfl_personal_archive_dialogs(",
            "zfl_live_poll_history(",
            "zfl_live_request_older(",
        ):
            self.assertIn(snippet, m, f"Missing history/dialog UI integration: {snippet}")


if __name__ == "__main__":
    unittest.main(verbosity=2)
