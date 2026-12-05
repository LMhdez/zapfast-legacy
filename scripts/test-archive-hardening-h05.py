#!/usr/bin/env python3
"""Verify H01-H05 archive hardening contracts and H04 disabled-by-default background probe."""
from pathlib import Path
import subprocess
import tempfile
import unittest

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


class HardeningH05Tests(unittest.TestCase):
    def test_h01_to_h05_rust_symbols_present(self):
        src = (ROOT / "native/archive/zfl_archive_identity.rs").read_text()
        for sym in (
            "pub mod hardening",
            "struct AnchorRecord",
            "struct RecoveryManifest",
            "struct WriterLease",
            "struct EpochWriter",
            "fn save_anchor_monotonic(",
            "fn stage_recovery_copy(",
            "fn promote_recovery_copy(",
            "fn h01_anchor_tamper_wrong_key_account_and_downgrade_rejected(",
            "fn h02_epoch_nonce_uniqueness_crash_and_restored_readonly_enforced(",
            "fn h03_h05_recovery_stage_verified_promotion_space_tamper_and_rollback(",
        ):
            self.assertIn(sym, src, sym)

    def test_h04_adr_and_disabled_by_default_probe(self):
        adr = (ROOT / "docs/adr/0007-background-notifications-and-transport.md").read_text()
        self.assertIn("PROPOSED", adr)
        self.assertIn("pending", adr.lower())
        self.assertIn("ZFL_ENABLE_SYNTHETIC_BG_TEST", adr)

        with tempfile.TemporaryDirectory(prefix="zfl-h04-") as td:
            c_file = Path(td) / "probe.c"
            c_file.write_text(C_PROBE)
            exe_default = Path(td) / "probe_default"
            exe_enabled = Path(td) / "probe_enabled"
            subprocess.run(
                [
                    "cc",
                    "-std=c99",
                    "-Wall",
                    "-Wextra",
                    "-Werror",
                    "-I",
                    str(ROOT / "native/ui"),
                    str(c_file),
                    "-o",
                    str(exe_default),
                ],
                check=True,
            )
            subprocess.run([str(exe_default)], check=True)
            subprocess.run(
                [
                    "cc",
                    "-std=c99",
                    "-Wall",
                    "-Wextra",
                    "-Werror",
                    "-DZFL_ENABLE_SYNTHETIC_BG_TEST=1",
                    "-I",
                    str(ROOT / "native/ui"),
                    str(c_file),
                    "-o",
                    str(exe_enabled),
                ],
                check=True,
            )
            subprocess.run([str(exe_enabled)], check=True)


if __name__ == "__main__":
    unittest.main()
