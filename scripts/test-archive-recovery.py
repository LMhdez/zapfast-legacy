#!/usr/bin/env python3
"""Offline T04 archive durability, read-only uncertain-nonce restore and recovery checks."""
import sys
sys.dont_write_bytecode = True
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ARCHIVE_DB = ROOT / "native" / "archive" / "zfl_archive_db.rs"
ZFL_LIVE = ROOT / "native" / "abi" / "zfl_live.rs"
IDENTITY_SH = ROOT / "scripts" / "host-checks" / "identity.sh"
WORKFLOW_P69 = ROOT / ".github" / "workflows" / "zapfast-p69-identity.yml"


class ArchiveRecoveryTests(unittest.TestCase):
    """P5-02 / P5-03 / P1-02 / P1-05 / MSG-07: durability & read-only uncertain restore."""

    def test_readonly_personal_reopen_and_write_refusal(self):
        db_rs = ARCHIVE_DB.read_text()
        for snippet in (
            "pub fn reopen_personal_readonly(",
            "read_only: bool",
            "if self.read_only { return Err(()); }",
            "PRAGMA query_only=ON;",
            'archive.sqlite-journal',
        ):
            self.assertIn(snippet, db_rs, f"Missing read-only recovery guard: {snippet}")

    def test_c_abi_readonly_mode_and_contract_wired(self):
        live = ZFL_LIVE.read_text()
        for snippet in (
            "create>2",
            "pub(crate) fn offline_archive_recovery_contract(root: &Path) -> bool",
            "offline_archive_persistence_contract(",
            "offline_archive_writer_contract(",
            "offline_personal_history_contract(",
        ):
            self.assertIn(snippet, live, f"Missing T04 ABI/contract guard: {snippet}")
        for path, label in ((IDENTITY_SH, "identity.sh"), (WORKFLOW_P69, "zapfast-p69-identity.yml")):
            text = path.read_text()
            self.assertIn("offline_archive_recovery_contract(root)", text, label)
            self.assertIn("archive_recovery", text, label)
        objc = (ROOT / "native" / "ui" / "ZFLLiveBackend.m").read_text()
        for snippet in (
            "openPersonalArchiveReadOnly:",
            "archiveReadOnly",
            "ZFLPersonalOpenArchiveReadOnly",
            ",2,&archive)",
            "if(!_archiveAccepting||_archiveReadOnly||",
        ):
            self.assertIn(snippet, objc, f"Missing ObjC read-only interface guard: {snippet}")
        subprocess.run(
            ["python3", "scripts/host-regression.py", "verify-equivalence"],
            cwd=ROOT,
            check=True,
        )


if __name__ == "__main__":
    unittest.main(verbosity=2)
