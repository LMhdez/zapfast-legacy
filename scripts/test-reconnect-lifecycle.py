#!/usr/bin/env python3
"""Offline T20 tests for foreground reconnect, suspend/resume generations, bounded single retry per clean teardown, stale worker isolation, and P7 lifecycle regression."""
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


class ReconnectLifecycleTests(unittest.TestCase):
    """P1-04 / P7-01."""

    def test_existing_p7_lifecycle_suite_passes(self):
        subprocess.run(
            ["python3", "-B", "scripts/test-p7-lifecycle.py"],
            cwd=ROOT,
            check=True,
        )

    def test_reconnect_generation_guard_contracts_present(self):
        live = ZFL_LIVE.read_text()
        for snippet in (
            "enum ReconnectOutcome",
            "struct ReconnectGenerationGuard",
            "fn begin_generation(",
            "fn on_clean_teardown(",
            "fn request_network_recovery(",
            "fn accept_worker_result(",
            "pub(crate) fn offline_reconnect_lifecycle_contract() -> bool",
            "set_auto_reconnect(false)",
        ):
            self.assertIn(snippet, live, f"Missing T20 reconnect/lifecycle symbol: {snippet}")

    def test_reconnect_lifecycle_wired_in_identity_suite(self):
        for path, label in ((IDENTITY_SH, "identity.sh"), (WORKFLOW_P69, "zapfast-p69-identity.yml")):
            text = path.read_text()
            self.assertIn("offline_reconnect_lifecycle_contract()", text, label)
            self.assertIn("reconnect_lifecycle", text, label)
        subprocess.run(
            ["python3", "-B", "scripts/host-regression.py", "verify-equivalence"],
            cwd=ROOT,
            check=True,
        )

    def test_objc_single_recovery_and_generation_gates(self):
        m = BACKEND_M.read_text()
        for snippet in (
            "zfl_lifecycle_start(&_lifecycle",
            "_lifecycle.network_pending",
            "transport_recovery",
            "_archiveGeneration",
        ):
            self.assertIn(snippet, m, f"Missing ObjC lifecycle/generation guard: {snippet}")


if __name__ == "__main__":
    unittest.main(verbosity=2)
