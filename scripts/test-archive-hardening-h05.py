#!/usr/bin/env python3
"""Executable H01-H05 hardening qualification, SQL trigger/ledger fault tests, H04 ADR alignment, and C99 probe."""
import fcntl
import json
import os
import re
import sqlite3
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

C_PROBE = r'''
#include "ZFLLifecycle.h"
#include <assert.h>

int main(void) {
#if ZFL_ENABLE_SYNTHETIC_BG_TEST
    assert(!zfl_synthetic_bg_alert_eligible(false, false, true));
    assert(!zfl_synthetic_bg_alert_eligible(true, true, true));
    assert(zfl_synthetic_bg_alert_eligible(true, false, true));
#else
    assert(ZFL_ENABLE_SYNTHETIC_BG_TEST == 0);
    assert(!zfl_synthetic_bg_alert_eligible(true, false, true));
#endif
    return 0;
}
'''


class HardeningH05ExecutableTests(unittest.TestCase):
    def test_sqlite_schema_and_immutability_faults_executable(self):
        schema_sql = (ROOT / "native/archive/schema-v1.sql").read_text()
        nonce_sql = (ROOT / "native/archive/nonce-ledger-v1.sql").read_text()
        id_sql = (ROOT / "native/archive/identity-v2.sql").read_text()

        with tempfile.TemporaryDirectory(prefix="zfl-h05-sql-") as td:
            db_path = Path(td) / "archive.sqlite"
            con = sqlite3.connect(str(db_path))
            con.executescript(schema_sql)
            con.executescript(nonce_sql)
            con.executescript(id_sql)

            ident = os.urandom(32)
            tag = os.urandom(32)
            con.execute(
                "INSERT INTO zfl_identity_v1(slot, format, archive_id, tag) VALUES(1, 2, ?, ?)",
                (ident, tag),
            )
            con.commit()

            # Trigger must block identity replacement/update/deletion.
            for bad_sql in (
                "INSERT INTO zfl_identity_v1(slot, format, archive_id, tag) VALUES(1, 2, zeroblob(32), zeroblob(32))",
                "UPDATE zfl_identity_v1 SET format = 2",
                "DELETE FROM zfl_identity_v1",
            ):
                with self.assertRaises(sqlite3.IntegrityError):
                    con.execute(bad_sql)

            # Nonce ledger immutability & reservation enforcement.
            nonce = os.urandom(12)
            con.execute("INSERT INTO zfl_nonce_v1(nonce) VALUES(?)", (nonce,))
            con.commit()
            with self.assertRaises(sqlite3.IntegrityError):
                con.execute("INSERT INTO zfl_nonce_v1(nonce) VALUES(?)", (nonce,))
            with self.assertRaises(sqlite3.IntegrityError):
                con.execute("DELETE FROM zfl_nonce_v1")
            with self.assertRaises(sqlite3.IntegrityError):
                con.execute("UPDATE zfl_nonce_v1 SET nonce = zeroblob(12)")
            con.close()

    def test_kernel_flock_auto_release_on_child_sigkill(self):
        with tempfile.TemporaryDirectory(prefix="zfl-h05-flock-") as td:
            lock_path = Path(td) / "archive.v3.lock"
            child_code = (
                "import fcntl, os, time; "
                f"f = open({str(lock_path)!r}, 'a+'); "
                "fcntl.flock(f.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB); "
                "print('LOCKED', flush=True); "
                "time.sleep(30)"
            )
            proc = subprocess.Popen(
                ["python3", "-c", child_code],
                stdout=subprocess.PIPE,
                text=True,
            )
            try:
                line = proc.stdout.readline().strip()
                self.assertEqual(line, "LOCKED")
                fd = os.open(lock_path, os.O_RDWR)
                try:
                    with self.assertRaises(BlockingIOError):
                        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
                finally:
                    os.close(fd)
            finally:
                proc.kill()
                proc.wait(timeout=5)

            # Lock file remains on disk, yet kernel released flock immediately upon SIGKILL.
            self.assertTrue(lock_path.exists())
            fd2 = os.open(lock_path, os.O_RDWR)
            try:
                fcntl.flock(fd2, fcntl.LOCK_EX | fcntl.LOCK_NB)
            finally:
                os.close(fd2)

    def test_h01_to_h03_wired_in_identity_and_p69_workflows(self):
        # Verify production archive adapter tests and identity suite run executable Rust gates in CI.
        subprocess.run(["python3", "-B", str(ROOT / "scripts/test-archive-recovery.py")], cwd=ROOT, check=True)
        subprocess.run(["python3", "-B", str(ROOT / "scripts/test-archive-sql.py")], cwd=ROOT, check=True)
        p69 = (ROOT / ".github/workflows/zapfast-p69-identity.yml").read_text()
        self.assertIn("--test zfl_archive_identity -- --test-threads=1", p69)
        self.assertIn("--test zfl_personal_history", p69)

    def test_h04_adr_scope_and_notification_probe_separate(self):
        adr8 = (ROOT / "docs/adr/0008-multi-device-coordination-h04.md").read_text()
        self.assertIn("P8-FINAL-04", adr8)
        self.assertIn("Status: APPROVED", adr8)
        self.assertIn("Owner decision `approved_option_a`", adr8)
        self.assertIn("Option B, optional manual transfer", adr8)
        self.assertIn("Rejected for this milestone", adr8)
        evidence = json.loads((ROOT / "agy/offline-engineering-evidence.json").read_text())
        self.assertEqual(evidence["h04_owner_decision"], "approved_option_a")
        disposition = evidence["h04_disposition"]
        self.assertEqual(disposition["selected"], "A")
        self.assertEqual(disposition["deferred_optional"], ["B"])
        self.assertEqual(disposition["rejected_for_personal_milestone"], ["C"])
        self.assertIs(disposition["decision_closed"], True)
        self.assertIs(disposition["runtime_changed"], False)
        self.assertIs(disposition["physical_acceptance_granted"], False)
        self.assertIs(evidence["final_implementation_accepted"], False)
        self.assertEqual(evidence["tasks"]["H04"]["formal_acceptance"], "owner_decision_approved_option_a")
        self.assertEqual(evidence["rows"]["P8-FINAL-04"]["formal_acceptance"], "owner_decision_approved_option_a")
        self.assertNotEqual(evidence["tasks"]["T26"]["formal_acceptance"], "owner_decision_approved_option_a")
        self.assertIn("multi-device", adr8.lower())
        self.assertIn("flock", adr8.lower())

        adr7 = (ROOT / "docs/adr/0007-background-notifications-and-transport.md").read_text()
        self.assertIn("Separate from `P8-FINAL-04`", adr7)
        self.assertIn("ZFL_ENABLE_SYNTHETIC_BG_TEST", adr7)

        # Verify runbook has no placeholder brackets, local paths, or unsafe DB+anchor write-resumption instructions.
        runbook = (ROOT / "docs/ssh-acceptance-runbook.md").read_text()
        self.assertNotIn("file:///home/", runbook)
        self.assertEqual(re.findall(r"<(?:artifact_id|sha256|rollback\.ipa)>", runbook), [])
        self.assertIn("StrictHostKeyChecking=yes", runbook)
        self.assertNotIn("StrictHostKeyChecking=no", runbook)
        self.assertIn("archive.sqlite-wal", runbook)
        self.assertIn("ANCHOR_FLAG_RESTORED_READONLY", runbook)
        self.assertIn("mode=2", runbook)
        self.assertIn("zfl-ssh-qualification-request.plist", runbook)
        self.assertIn("zfl-ssh-qualification-response.plist", runbook)

        # Verify zfl_live.rs / zfl_archive_identity.rs forbid silent reinit or same-key epoch=2 adoption,
        # and Objective-C ZFLLiveBackend.m exposes and wires read-only mode=2 opening.
        live_rs = (ROOT / "native/abi/zfl_live.rs").read_text()
        id_rs = (ROOT / "native/archive/zfl_archive_identity.rs").read_text()
        objc_m = (ROOT / "native/ui/ZFLLiveBackend.m").read_text()
        self.assertNotIn("}else if !dir_existed{", live_rs)
        self.assertNotIn("zfl_personal_archive_adopt_pre_hardening", live_rs)
        self.assertNotIn("adopt_pre_hardening_explicit", live_rs)
        self.assertNotIn("explicit_migration_tag", id_rs)
        self.assertIn("verify_db_commit_chain_streaming", live_rs)
        for ro_sym in (
            "openPersonalArchiveReadOnly:",
            "ZFLPersonalOpenArchiveReadOnly",
            "@property(nonatomic,readonly) BOOL archiveReadOnly;",
            "BOOL _archiveReadOnly;",
            "Open Old Archive Read-Only",
            ",2,&archive)",
        ):
            self.assertIn(ro_sym, objc_m, f"Missing Objective-C read-only archive symbol: {ro_sym}")

        # Compile & execute C99 disabled-by-default notification probe gate (0 default, 1 explicit test).
        with tempfile.TemporaryDirectory(prefix="zfl-h04-c99-") as td:
            c_file = Path(td) / "probe.c"
            c_file.write_text(C_PROBE)
            exe_default = Path(td) / "probe_default"
            exe_enabled = Path(td) / "probe_enabled"
            subprocess.run(
                ["cc", "-std=c99", "-Wall", "-Wextra", "-Werror", "-I", str(ROOT / "native/ui"), str(c_file), "-o", str(exe_default)],
                check=True,
            )
            subprocess.run([str(exe_default)], check=True)
            subprocess.run(
                [
                    "cc", "-std=c99", "-Wall", "-Wextra", "-Werror",
                    "-DZFL_ENABLE_SYNTHETIC_BG_TEST=1", "-I", str(ROOT / "native/ui"), str(c_file), "-o", str(exe_enabled),
                ],
                check=True,
            )
            subprocess.run([str(exe_enabled)], check=True)


if __name__ == "__main__":
    unittest.main()
