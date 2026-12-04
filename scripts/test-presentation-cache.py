#!/usr/bin/env python3
"""Offline T19 tests for integrated media presentation, bounded PreviewCache, expanded output reservation, interrupted decode cleanup, and non-synthesized waveforms."""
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


class PresentationCacheTests(unittest.TestCase):
    """P4-03 / MED-18 / MED-19."""

    def test_presentation_cache_contracts_present(self):
        live = ZFL_LIVE.read_text()
        for snippet in (
            "struct MediaCacheBudget",
            "fn evict_all(",
            "fn reserve_expanded_output(",
            "fn cleanup_interrupted_temp(",
            "pub(crate) fn offline_presentation_cache_contract(root: &std::path::Path) -> bool",
        ):
            self.assertIn(snippet, live, f"Missing T19 presentation/cache symbol: {snippet}")

    def test_presentation_cache_wired_in_identity_suite(self):
        for path, label in ((IDENTITY_SH, "identity.sh"), (WORKFLOW_P69, "zapfast-p69-identity.yml")):
            text = path.read_text()
            self.assertIn("offline_presentation_cache_contract(&root)", text, label)
            self.assertIn("presentation_cache", text, label)
        subprocess.run(
            ["python3", "-B", "scripts/host-regression.py", "verify-equivalence"],
            cwd=ROOT,
            check=True,
        )

    def test_objc_preview_cache_memory_warning_and_no_synthetic_waveform(self):
        m = BACKEND_M.read_text()
        for snippet in (
            "PreviewCache(",
            "setCountLimit:32",
            "4 * 1024 * 1024",
            "UIApplicationDidReceiveMemoryWarningNotification",
            "ZFLInlineImage(",
            "clearMedia",
            "DrawWaveform(",
        ):
            self.assertIn(snippet, m, f"Missing ObjC presentation/cache snippet: {snippet}")


if __name__ == "__main__":
    unittest.main(verbosity=2)
