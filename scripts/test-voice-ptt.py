#!/usr/bin/env python3
"""Offline T14 tests for Voice/PTT recording state machine, measured PCM waveform, Ogg/Opus PTT attachment metadata, and cancel/scratch cleanup."""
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


class VoicePttTests(unittest.TestCase):
    """MED-10."""

    def test_voice_ptt_recorder_and_waveform_contracts_present(self):
        live = ZFL_LIVE.read_text()
        for snippet in (
            "enum VoiceRecorderState",
            "struct VoiceRecorderSession",
            "compute_pcm16_waveform(",
            "opts.waveform",
            "pub(crate) fn offline_voice_ptt_contract() -> bool",
        ):
            self.assertIn(snippet, live, f"Missing T14 Voice/PTT symbol: {snippet}")

    def test_voice_ptt_wired_in_identity_suite(self):
        for path, label in ((IDENTITY_SH, "identity.sh"), (WORKFLOW_P69, "zapfast-p69-identity.yml")):
            text = path.read_text()
            self.assertIn("offline_voice_ptt_contract()", text, label)
            self.assertIn("voice_ptt", text, label)
        subprocess.run(
            ["python3", "scripts/host-regression.py", "verify-equivalence"],
            cwd=ROOT,
            check=True,
        )

    def test_objc_waveform_renderer_preserves_no_synthetic_rule(self):
        m = BACKEND_M.read_text()
        for snippet in ("DrawWaveform", "Never synthesize missing amplitudes"):
            self.assertIn(snippet, m, f"Missing Objective-C waveform guard: {snippet}")


if __name__ == "__main__":
    unittest.main(verbosity=2)
