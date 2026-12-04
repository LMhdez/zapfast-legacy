#!/usr/bin/env python3
"""Offline T07 messaging, verified contacts directory, receipts and unread state tests."""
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


class MessagingContactsTests(unittest.TestCase):
    """P1-03 / P4-02 / P4-04 / MSG-01 / MSG-02 / MSG-04 / MSG-05."""

    def test_contacts_and_unread_state_contracts_present(self):
        live = ZFL_LIVE.read_text()
        for snippet in (
            "struct ContactDirectory",
            "enum UnreadState",
            "Unknown",
            "enum ReadReceiptPolicy",
            "zfl_live_mark_read",
            "zfl_live_save_contact",
            "pub(crate) fn offline_contacts_unread_contract() -> bool",
            "offline_routing_contract()",
            "offline_receipt_contract()",
            "offline_outbound_contract()",
            "offline_direct_send_contract()",
        ):
            self.assertIn(snippet, live, f"Missing T07 messaging/contact/unread symbol: {snippet}")

    def test_contacts_unread_contract_wired_in_identity_suite(self):
        for path, label in ((IDENTITY_SH, "identity.sh"), (WORKFLOW_P69, "zapfast-p69-identity.yml")):
            text = path.read_text()
            self.assertIn("offline_contacts_unread_contract()", text, label)
            self.assertIn("contacts_unread", text, label)
        subprocess.run(
            ["python3", "scripts/host-regression.py", "verify-equivalence"],
            cwd=ROOT,
            check=True,
        )

    def test_objc_routing_and_receipt_guards_preserved(self):
        m = BACKEND_M.read_text()
        for snippet in (
            "offlineRoutingStoreContract",
            '@"send_uncertain"',
            '@"Send outcome uncertain',
            "ZFLValidSenderName",
            "notificationVisible:",
        ):
            self.assertIn(snippet, m, f"Missing Objective-C messaging/receipt guard: {snippet}")


if __name__ == "__main__":
    unittest.main(verbosity=2)
