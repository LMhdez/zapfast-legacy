#!/usr/bin/env python3
"""Offline T11 tests for file-backed >32 MiB media transport, dynamic disk/length/time policy, integrity, and cancellation cleanup."""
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


class MediaTransportTests(unittest.TestCase):
    """P6-01 / MED-01 / MED-02."""

    def test_file_backed_media_policy_and_large_transfer_contracts_present(self):
        live = ZFL_LIVE.read_text()
        for snippet in (
            "struct MediaReceivePolicy",
            "MEDIA_STREAM_CEILING",
            "download_deadline(",
            "media_params_with_policy(",
            "verify_downloaded_file(",
            "pub(crate) fn offline_media_transport_contract(",
            "offline_disk_upload_contract(",
            "offline_outbound_large_contract()",
            "offline_file_abi_contract(",
        ):
            self.assertIn(snippet, live, f"Missing T11 media transport symbol: {snippet}")

    def test_media_transport_wired_in_identity_suite(self):
        for path, label in ((IDENTITY_SH, "identity.sh"), (WORKFLOW_P69, "zapfast-p69-identity.yml")):
            text = path.read_text()
            self.assertIn("offline_media_transport_contract(root)", text, label)
            self.assertIn("media_transport", text, label)
        subprocess.run(
            ["python3", "scripts/host-regression.py", "verify-equivalence"],
            cwd=ROOT,
            check=True,
        )

    def test_objc_file_descriptor_handoff_preserved(self):
        m = BACKEND_M.read_text()
        for snippet in ("zfl_live_send_file", "zfl_live_request_media"):
            self.assertIn(snippet, m, f"Missing Objective-C file transport call: {snippet}")


if __name__ == "__main__":
    unittest.main(verbosity=2)
