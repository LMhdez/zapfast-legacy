#!/usr/bin/env python3
"""Offline T15 tests for static/animated WebP stickers, maker/pack/favorites/recent collection, and honest Lottie separation."""
import sys
sys.dont_write_bytecode = True
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ZFL_LIVE = ROOT / "native" / "abi" / "zfl_live.rs"
BACKEND_M = ROOT / "native" / "ui" / "ZFLLiveBackend.m"
CODECS_C = ROOT / "native" / "media" / "zfl_codecs.c"
IDENTITY_SH = ROOT / "scripts" / "host-checks" / "identity.sh"
WORKFLOW_P69 = ROOT / ".github" / "workflows" / "zapfast-p69-identity.yml"


class StickersTests(unittest.TestCase):
    """P6-04 / MED-12 / MED-13 / MED-14."""

    def test_sticker_pack_maker_collection_and_lottie_contracts_present(self):
        live = ZFL_LIVE.read_text()
        for snippet in (
            "struct StickerPackManifest",
            "struct StickerCollectionState",
            "prepare_maker_sticker(",
            "sticker_render_route(",
            "unsupported_lottie_placeholder",
            "pub(crate) fn offline_stickers_contract() -> bool",
        ):
            self.assertIn(snippet, live, f"Missing T15 sticker symbol: {snippet}")

    def test_stickers_contract_wired_in_identity_suite(self):
        for path, label in ((IDENTITY_SH, "identity.sh"), (WORKFLOW_P69, "zapfast-p69-identity.yml")):
            text = path.read_text()
            self.assertIn("offline_stickers_contract()", text, label)
            self.assertIn("stickers", text, label)
        subprocess.run(
            ["python3", "scripts/host-regression.py", "verify-equivalence"],
            cwd=ROOT,
            check=True,
        )

    def test_webp_codec_and_objc_animated_player_preserved(self):
        c = CODECS_C.read_text()
        m = BACKEND_M.read_text()
        self.assertIn("zfl_webp_first_rgba", c)
        self.assertIn("zfl_webp_animation_open", c)
        self.assertIn("ZFLWebPToPNG", m)


if __name__ == "__main__":
    unittest.main(verbosity=2)
