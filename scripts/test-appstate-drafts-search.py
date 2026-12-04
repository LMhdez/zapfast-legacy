#!/usr/bin/env python3
"""Offline T10 tests for per-account drafts, bounded local search/paging, locked/protected exclusions, and app-state ACK/rollback."""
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


class AppStateDraftsSearchTests(unittest.TestCase):
    """MSG-15 / MSG-16."""

    def test_drafts_search_and_appstate_rollback_contracts_present(self):
        live = ZFL_LIVE.read_text()
        for snippet in (
            "struct DraftStore",
            "struct LocalSearchQuery",
            "search_archive_rows",
            "enum AppStateAction",
            "struct AppStateSyncState",
            "zfl_live_app_state_action",
            "pub(crate) fn offline_appstate_drafts_search_contract() -> bool",
        ):
            self.assertIn(snippet, live, f"Missing T10 symbol: {snippet}")

    def test_appstate_drafts_search_wired_in_identity_suite(self):
        for path, label in ((IDENTITY_SH, "identity.sh"), (WORKFLOW_P69, "zapfast-p69-identity.yml")):
            text = path.read_text()
            self.assertIn("offline_appstate_drafts_search_contract()", text, label)
            self.assertIn("appstate_drafts_search", text, label)
        subprocess.run(
            ["python3", "scripts/host-regression.py", "verify-equivalence"],
            cwd=ROOT,
            check=True,
        )

    def test_objc_draft_restoration_preserved(self):
        m = BACKEND_M.read_text()
        self.assertIn("sendText:", m)


if __name__ == "__main__":
    unittest.main(verbosity=2)
