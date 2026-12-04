#!/usr/bin/env python3
"""Offline T16 tests for document metadata (bytes/name/MIME/page_count), safe export filename mapping, and non-destructive unsupported viewer fallback."""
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


class DocumentsExportTests(unittest.TestCase):
    """P6-05 / MED-15."""

    def test_document_pages_export_filename_and_metadata_contracts_present(self):
        live = ZFL_LIVE.read_text()
        for snippet in (
            "sanitize_export_filename(",
            "struct DocumentExportPlan",
            "opts.page_count",
            '"page_count"',
            "pub(crate) fn offline_documents_export_contract() -> bool",
        ):
            self.assertIn(snippet, live, f"Missing T16 document/export symbol: {snippet}")

    def test_documents_export_wired_in_identity_suite(self):
        for path, label in ((IDENTITY_SH, "identity.sh"), (WORKFLOW_P69, "zapfast-p69-identity.yml")):
            text = path.read_text()
            self.assertIn("offline_documents_export_contract()", text, label)
            self.assertIn("documents_export", text, label)
        subprocess.run(
            ["python3", "scripts/host-regression.py", "verify-equivalence"],
            cwd=ROOT,
            check=True,
        )

    def test_objc_document_extensions_and_open_in_fallback_present(self):
        m = BACKEND_M.read_text()
        for snippet in (
            '@"application/zip":@"zip"',
            '@"text/csv":@"csv"',
            "presentOpenInMenuFromRect:",
        ):
            self.assertIn(snippet, m, f"Missing Objective-C document/export support: {snippet}")


if __name__ == "__main__":
    unittest.main(verbosity=2)
