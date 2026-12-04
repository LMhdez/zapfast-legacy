#!/usr/bin/env python3
"""Offline T09 tests for reply context, mentions, forward CDN/context safety, edit/revoke/delete, reactions, disappearing timers, and view-once guards."""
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


class ContextOperationsTests(unittest.TestCase):
    """MSG-08 / MSG-09 / MSG-10 / MSG-11 / MSG-12 / MSG-13 / MSG-14."""

    def test_context_and_message_operation_contracts_present(self):
        live = ZFL_LIVE.read_text()
        for snippet in (
            "struct MessageContextSpec",
            "validate_mentions",
            "prepare_forward_message",
            "enum MessageMutation",
            "enum EphemeralPolicy",
            "view_once_placeholder",
            "zfl_live_message_action",
            "zfl_live_send_with_context",
            "pub(crate) fn offline_context_operations_contract() -> bool",
            "offline_timer_contract()",
        ):
            self.assertIn(snippet, live, f"Missing T09 context/operation symbol: {snippet}")

    def test_context_operations_wired_in_identity_suite(self):
        for path, label in ((IDENTITY_SH, "identity.sh"), (WORKFLOW_P69, "zapfast-p69-identity.yml")):
            text = path.read_text()
            self.assertIn("offline_context_operations_contract()", text, label)
            self.assertIn("context_operations", text, label)
        subprocess.run(
            ["python3", "scripts/host-regression.py", "verify-equivalence"],
            cwd=ROOT,
            check=True,
        )

    def test_objc_protected_history_and_send_refusal_preserved(self):
        m = BACKEND_M.read_text()
        for snippet in ('@"send_refused"', "offlineRoutingStoreContract"):
            self.assertIn(snippet, m, f"Missing Objective-C safety guard: {snippet}")


if __name__ == "__main__":
    unittest.main(verbosity=2)
