#!/usr/bin/env python3
"""Offline T13 tests for MP4/GIF/PTV projections, video/audio document fallbacks, and ordinary AAC/AMR/MP4 audio metadata."""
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


class VideoGifAudioTests(unittest.TestCase):
    """P6-03 / MED-06 / MED-07 / MED-08 / MED-09 / MED-11 / EXTRA-03."""

    def test_video_gif_ptv_and_audio_contracts_present(self):
        live = ZFL_LIVE.read_text()
        for snippet in (
            "msg.ptv_message.as_option()",
            '"gif_playback"',
            '"ptv"',
            "pub(crate) fn offline_video_gif_audio_contract() -> bool",
            "zfl_opus_to_wav",
        ):
            if snippet == "zfl_opus_to_wav":
                self.assertIn(snippet, BACKEND_M.read_text(), "Missing ObjC Opus->WAV path")
            else:
                self.assertIn(snippet, live, f"Missing T13 video/gif/ptv/audio symbol: {snippet}")

    def test_video_gif_audio_wired_in_identity_suite(self):
        for path, label in ((IDENTITY_SH, "identity.sh"), (WORKFLOW_P69, "zapfast-p69-identity.yml")):
            text = path.read_text()
            self.assertIn("offline_video_gif_audio_contract()", text, label)
            self.assertIn("video_gif_audio", text, label)
        subprocess.run(
            ["python3", "scripts/host-regression.py", "verify-equivalence"],
            cwd=ROOT,
            check=True,
        )

    def test_objc_audio_aac_amr_and_fallback_viewer_mapping(self):
        m = BACKEND_M.read_text()
        for snippet in ('@"audio/aac":@"aac"', '@"audio/amr":@"amr"', '@"audio/wav":@"wav"'):
            self.assertIn(snippet, m, f"Missing Objective-C audio extension mapping: {snippet}")


if __name__ == "__main__":
    unittest.main(verbosity=2)
