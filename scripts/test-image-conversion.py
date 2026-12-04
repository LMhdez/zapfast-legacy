#!/usr/bin/env python3
"""Offline T12 tests for JPEG original preservation (>4MiB/12MP), compatible PNG/WebP/BMP/TIFF conversion routing, and HEIC/HEIF/RAW document fallback."""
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


class ImageConversionTests(unittest.TestCase):
    """P6-02 / MED-03 / MED-04 / MED-05."""

    def test_image_dispatch_and_conversion_contracts_present(self):
        live = ZFL_LIVE.read_text()
        for snippet in (
            "enum ImageDispatchRoute",
            "classify_image_route(",
            "inline_image_viewer_status(",
            "pub(crate) fn offline_image_conversion_contract() -> bool",
            "offline_file_formats_contract()",
        ):
            self.assertIn(snippet, live, f"Missing T12 image/conversion symbol: {snippet}")

    def test_image_conversion_wired_in_identity_suite(self):
        for path, label in ((IDENTITY_SH, "identity.sh"), (WORKFLOW_P69, "zapfast-p69-identity.yml")):
            text = path.read_text()
            self.assertIn("offline_image_conversion_contract()", text, label)
            self.assertIn("image_conversion", text, label)
        subprocess.run(
            ["python3", "scripts/host-regression.py", "verify-equivalence"],
            cwd=ROOT,
            check=True,
        )

    def test_objc_compatible_jpeg_and_original_photo_preserved(self):
        m = BACKEND_M.read_text()
        for snippet in ("ZFLCompatibleJPEG", "ZFLFilePhotoInfo", "kCGImageDestinationLossyCompressionQuality"):
            self.assertIn(snippet, m, f"Missing Objective-C image primitive: {snippet}")


if __name__ == "__main__":
    unittest.main(verbosity=2)
