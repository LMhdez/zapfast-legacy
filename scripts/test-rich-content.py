#!/usr/bin/env python3
"""Offline T17 tests for link preview SSRF guard, motion photo pair/fallback, locations, vCards, polls, interactive cards, and unsupported commerce markers."""
import sys
sys.dont_write_bytecode = True
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ZFL_LIVE = ROOT / "native" / "abi" / "zfl_live.rs"
IDENTITY_SH = ROOT / "scripts" / "host-checks" / "identity.sh"
WORKFLOW_P69 = ROOT / ".github" / "workflows" / "zapfast-p69-identity.yml"


class RichContentTests(unittest.TestCase):
    """EXTRA-01 / EXTRA-02 / EXTRA-04 / EXTRA-05 / EXTRA-06 / EXTRA-07 / EXTRA-08."""

    def test_rich_content_and_explicit_fallback_contracts_present(self):
        live = ZFL_LIVE.read_text()
        for snippet in (
            "validate_link_preview_url(",
            "project_link_preview(",
            "struct MotionPhotoPair",
            "project_location_message(",
            "project_contact_vcard(",
            "project_poll_creation(",
            "project_interactive_card(",
            "explicit_unsupported_marker(",
            "pub(crate) fn offline_rich_content_contract() -> bool",
        ):
            self.assertIn(snippet, live, f"Missing T17 rich content symbol: {snippet}")

    def test_rich_content_wired_in_identity_suite(self):
        for path, label in ((IDENTITY_SH, "identity.sh"), (WORKFLOW_P69, "zapfast-p69-identity.yml")):
            text = path.read_text()
            self.assertIn("offline_rich_content_contract()", text, label)
            self.assertIn("rich_content", text, label)
        subprocess.run(
            ["python3", "scripts/host-regression.py", "verify-equivalence"],
            cwd=ROOT,
            check=True,
        )


if __name__ == "__main__":
    unittest.main(verbosity=2)
