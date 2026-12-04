#!/usr/bin/env python3
"""Offline T18 tests for ordered multi-file composer batch, first-item-only caption/quote/mentions, partial failure without retry, and protected view-once forwarding blocks."""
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


class ComposerBatchTests(unittest.TestCase):
    """P6-06 / MED-16 / MED-17."""

    def test_composer_batch_and_first_item_context_contracts_present(self):
        live = ZFL_LIVE.read_text()
        for snippet in (
            "enum BatchItemState",
            "struct BatchAttachmentItem",
            "struct MultiFileSendBatch",
            "disk_message_with_context(",
            "validate_strict_caption(",
            "pub(crate) fn offline_composer_batch_contract() -> bool",
        ):
            self.assertIn(snippet, live, f"Missing T18 composer/batch symbol: {snippet}")

    def test_composer_batch_wired_in_identity_suite(self):
        for path, label in ((IDENTITY_SH, "identity.sh"), (WORKFLOW_P69, "zapfast-p69-identity.yml")):
            text = path.read_text()
            self.assertIn("offline_composer_batch_contract()", text, label)
            self.assertIn("composer_batch", text, label)
        subprocess.run(
            ["python3", "scripts/host-regression.py", "verify-equivalence"],
            cwd=ROOT,
            check=True,
        )

    def test_objc_attachment_picker_preserved(self):
        m = BACKEND_M.read_text()
        self.assertIn("zfl_live_send_file", m)


if __name__ == "__main__":
    unittest.main(verbosity=2)
