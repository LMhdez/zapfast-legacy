#!/usr/bin/env python3
"""Offline T08 group messaging, verified membership, participant isolation, and admin authority tests."""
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


class GroupsAdminTests(unittest.TestCase):
    """P1-07 / MSG-03 / MSG-17."""

    def test_group_membership_authority_and_receipt_isolation(self):
        live = ZFL_LIVE.read_text()
        for snippet in (
            "enum GroupAdminAction",
            "struct GroupMembershipPolicy",
            "zfl_live_group_action",
            "zfl_live_create_group",
            "pub(crate) fn offline_groups_admin_contract() -> bool",
            "offline_group_receive_contract()",
            "group_send_policy(",
            "group_send_participant(",
        ):
            self.assertIn(snippet, live, f"Missing T08 group messaging/admin symbol: {snippet}")

    def test_groups_admin_contract_wired_in_identity_suite(self):
        for path, label in ((IDENTITY_SH, "identity.sh"), (WORKFLOW_P69, "zapfast-p69-identity.yml")):
            text = path.read_text()
            self.assertIn("offline_groups_admin_contract()", text, label)
            self.assertIn("groups_admin", text, label)
        subprocess.run(
            ["python3", "scripts/host-regression.py", "verify-equivalence"],
            cwd=ROOT,
            check=True,
        )

    def test_objc_group_name_projection_preserved(self):
        m = BACKEND_M.read_text()
        for snippet in ('@"group_names"', "_historyNames", "_senderNames"):
            self.assertIn(snippet, m, f"Missing Objective-C group guard: {snippet}")


if __name__ == "__main__":
    unittest.main(verbosity=2)
