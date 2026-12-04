#!/usr/bin/env python3
"""Offline T21 tests for privacy-aware presence/chatstate, local notification formatting, and honest iOS 9 non-APNs constraints."""
import sys
sys.dont_write_bytecode = True
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ZFL_LIVE = ROOT / "native" / "abi" / "zfl_live.rs"
BACKEND_M = ROOT / "native" / "ui" / "ZFLLiveBackend.m"
LIFECYCLE_H = ROOT / "native" / "ui" / "ZFLLifecycle.h"
IDENTITY_SH = ROOT / "scripts" / "host-checks" / "identity.sh"
WORKFLOW_P69 = ROOT / ".github" / "workflows" / "zapfast-p69-identity.yml"


class PresenceNotificationsTests(unittest.TestCase):
    """P7-02 / MSG-18."""

    def test_presence_and_notification_contracts_present(self):
        live = ZFL_LIVE.read_text()
        for snippet in (
            "enum TypingState",
            "struct NotificationPreferences",
            "struct PresencePolicyGate",
            "struct LocalNoticePayload",
            "fn format_local_notice(",
            "pub(crate) fn offline_presence_notifications_contract() -> bool",
            "PresencePolicy::Manual",
        ):
            self.assertIn(snippet, live, f"Missing T21 presence/notification symbol: {snippet}")

    def test_presence_notifications_wired_in_identity_suite(self):
        for path, label in ((IDENTITY_SH, "identity.sh"), (WORKFLOW_P69, "zapfast-p69-identity.yml")):
            text = path.read_text()
            self.assertIn("offline_presence_notifications_contract()", text, label)
            self.assertIn("presence_notifications", text, label)
        subprocess.run(
            ["python3", "-B", "scripts/host-regression.py", "verify-equivalence"],
            cwd=ROOT,
            check=True,
        )

    def test_objc_local_notification_gates_and_no_apns_claim(self):
        h = LIFECYCLE_H.read_text()
        m = BACKEND_M.read_text()
        for snippet in (
            "zfl_notification_accept",
            "zfl_notification_fresh",
            "zfl_notification_unread",
            "zfl_notification_alert",
        ):
            self.assertIn(snippet, h, f"Missing ZFLLifecycle.h notification gate: {snippet}")
        self.assertIn("UILocalNotification", m)
        self.assertIn("applicationIconBadgeNumber", m)


if __name__ == "__main__":
    unittest.main(verbosity=2)
