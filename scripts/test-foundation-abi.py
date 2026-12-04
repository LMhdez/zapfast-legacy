#!/usr/bin/env python3
"""Offline T01 foundation, release-profile, TLS/alloc contract and C ABI checks."""
import sys
sys.dont_write_bytecode = True
import hashlib
import importlib.util
import json
import re
import shutil
import subprocess
import tempfile
import unittest
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
WORKFLOW_P43 = ROOT / ".github" / "workflows" / "zapfast-p43.yml"
WORKFLOW_P69 = ROOT / ".github" / "workflows" / "zapfast-p69-identity.yml"
IDENTITY_SH = ROOT / "scripts" / "host-checks" / "identity.sh"
ABI_H = ROOT / "native" / "abi" / "zfl_abi.h"
ABI_RS = ROOT / "native" / "abi" / "zfl_abi.rs"
ABI_PROBE = ROOT / "native" / "abi" / "zfl_abi_probe.m"
ZFL_LIVE = ROOT / "native" / "abi" / "zfl_live.rs"

EXPECTED_SYMBOLS = (
    "zfl_abi_version",
    "zfl_open_offline",
    "zfl_poll",
    "zfl_probe",
    "zfl_cancel",
    "zfl_stop",
    "zfl_destroy",
)


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class CompilerRestoreTests(unittest.TestCase):
    """P0-01: qualified compiler preservation and restore verification."""

    def setUp(self):
        self.restore = load_module(
            "restore_qualified_compiler",
            ROOT / "scripts" / "restore-qualified-compiler.py",
        )
        t = tempfile.TemporaryDirectory(prefix="zfl-t01-restore-")
        self.addCleanup(t.cleanup)
        self.root = Path(t.name)
        self.dest = self.root / "dest"
        self.dest.mkdir()
        self.run_meta = dict(
            id=self.restore.RUN,
            head_sha=self.restore.HEAD,
            head_branch="prep/agy-oneshot",
            path=".github/workflows/agy-compiler-preservation.yml",
            event="push",
            status="completed",
            conclusion="success",
        )
        self.art_meta = dict(
            id=self.restore.ARTIFACT,
            name=self.restore.NAME,
            digest="sha256:" + self.restore.DIGEST,
            expired=False,
            workflow_run=dict(
                id=self.restore.RUN,
                head_sha=self.restore.HEAD,
                head_branch="prep/agy-oneshot",
            ),
        )

    def _wrapper(self, extra=False, bad_origin=False):
        orig = self.restore.original
        inner = self.root / "inner.zip"
        stage, lib = b"stage", b"library"
        with zipfile.ZipFile(inner, "w") as z:
            z.writestr("stage1.tar.gz", stage)
            z.writestr("library.tar.gz", lib)
            z.writestr(
                "out/compiler-artifacts.sha256",
                hashlib.sha256(stage).hexdigest()
                + "  stage1.tar.gz\n"
                + hashlib.sha256(lib).hexdigest()
                + "  library.tar.gz\n",
            )
        outer = self.root / "wrapper.zip"
        with zipfile.ZipFile(outer, "w") as z:
            z.write(inner, "original-compiler.zip")
            z.writestr(
                "original-run.json",
                json.dumps(
                    dict(
                        id=orig.RUN,
                        head_sha=orig.HEAD,
                        head_branch="main",
                        status="completed",
                        conclusion="success",
                        path=".github/workflows/zapfast-p04.yml",
                    )
                ),
            )
            z.writestr(
                "original-artifact.json",
                json.dumps(
                    dict(
                        id=orig.ARTIFACT,
                        name=orig.NAME,
                        digest="sha256:" + orig.DIGEST,
                        expired=bad_origin,
                        workflow_run=dict(
                            id=orig.RUN, head_sha=orig.HEAD, head_branch="main"
                        ),
                    )
                ),
            )
            if extra:
                z.writestr("../escape", b"bad")
        return (
            outer,
            hashlib.sha256(outer.read_bytes()).hexdigest(),
            hashlib.sha256(inner.read_bytes()).hexdigest(),
        )

    def test_valid_restore_and_negative_guards(self):
        self.restore.validate(self.run_meta, self.art_meta)
        p, outer_sha, inner_sha = self._wrapper()
        self.restore.restore(p, self.dest, outer_sha, inner_sha)
        self.assertEqual((self.dest / "stage1.tar.gz").read_bytes(), b"stage")
        with self.assertRaisesRegex(ValueError, "destination must be empty"):
            self.restore.restore(p, self.dest, outer_sha, inner_sha)

    def test_tamper_and_origin_rejection(self):
        p, outer_sha, inner_sha = self._wrapper()
        with self.assertRaisesRegex(ValueError, "preserved ZIP digest"):
            self.restore.restore(p, self.dest, "0" * 64, inner_sha)
        with self.assertRaisesRegex(ValueError, "original ZIP digest"):
            self.restore.restore(p, self.dest, outer_sha, "0" * 64)
        bad_extra, e_sha, ei_sha = self._wrapper(extra=True)
        with self.assertRaisesRegex(ValueError, "unexpected preserved members"):
            self.restore.restore(bad_extra, self.dest, e_sha, ei_sha)
        bad_orig, o_sha, oi_sha = self._wrapper(bad_origin=True)
        with self.assertRaisesRegex(ValueError, "original artifact metadata"):
            self.restore.restore(bad_orig, self.dest, o_sha, oi_sha)


class ReleaseProfileAndTlsGuardTests(unittest.TestCase):
    """P0-01 / P0-02 / P2-01: release profile, target patches, TLS & alloc."""

    def test_p43_release_profile_and_import_guards(self):
        text = WORKFLOW_P43.read_text()
        for snippet in (
            "IPHONEOS_DEPLOYMENT_TARGET: '9.0'",
            "CARGO_PROFILE_RELEASE_OPT_LEVEL=3",
            "CARGO_PROFILE_RELEASE_LTO=thin",
            "CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16",
            "CARGO_PROFILE_RELEASE_STRIP=none",
            "CARGO_PROFILE_RELEASE_DEBUG=0",
            "CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true",
            "CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS=true",
            'RUSTFLAGS="--cfg mio_unsupported_force_waker_pipe"',
            'perlasm_format: "ios32"',
            'not(target_os = "ios")',
            "if grep -q 'openssl_poly1305_neon2_' ../out/imports.txt; then exit 1; fi",
            "if grep -E '(_clock_gettime|_fclonefileat)$' ../out/imports.txt; then exit 1; fi",
            'if grep -q "libsqlite3" ../out/dylibs.txt; then echo "Unexpected system SQLite dependency"; exit 1; fi',
            "0x90000",
            "if c==0x32:",
        ):
            self.assertIn(snippet, text, f"Missing release/target guard: {snippet}")

    def test_p43_tls_trust_negative_canary(self):
        text = WORKFLOW_P43.read_text()
        for snippet in (
            '#[cfg(feature = "danger-skip-tls-verify")]',
            'compile_error!("legacy TLS qualification requires certificate verification")',
            '("trusted-localhost", trusted.clone(), "localhost", true)',
            '("wrong-hostname", trusted.clone(), "wrong.invalid", false)',
            '("untrusted-ca-default-roots", default_roots, "localhost", false)',
        ):
            self.assertIn(snippet, text, f"Missing TLS guard: {snippet}")

    def test_runtime_alloc_and_tls_offline_contract_wired(self):
        live = ZFL_LIVE.read_text()
        self.assertIn(
            "pub(crate) fn offline_runtime_alloc_contract()",
            live,
            "Missing offline_runtime_alloc_contract in native/abi/zfl_live.rs",
        )
        self.assertIn("offline_archive_crypto_contract()", live)
        self.assertIn("offline_file_abi_contract(", live)
        identity_sh = IDENTITY_SH.read_text()
        workflow_p69 = WORKFLOW_P69.read_text()
        for text, name in ((identity_sh, "identity.sh"), (workflow_p69, "zapfast-p69-identity.yml")):
            self.assertIn("offline_runtime_alloc_contract()", text, f"Not wired in {name}")
            self.assertIn("runtime_alloc", text, f"Test dispatch missing in {name}")
        subprocess.run(
            ["python3", "scripts/host-regression.py", "verify-equivalence"],
            cwd=ROOT,
            check=True,
        )


class NarrowAbiTests(unittest.TestCase):
    """P3-01: fixed-width C ABI header, Rust exports and ARMv7 layout probe."""

    def test_c_header_layout_and_constants(self):
        cc = shutil.which("cc")
        self.assertIsNotNone(cc, "C compiler required")
        with tempfile.TemporaryDirectory(prefix="zfl-t01-abi-") as tmp:
            src = Path(tmp) / "abi_layout_check.c"
            exe = Path(tmp) / "abi_layout_check"
            src.write_text(
                """
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include "zfl_abi.h"

_Static_assert(sizeof(uint32_t) == 4, "uint32_t width");
_Static_assert(sizeof(int32_t) == 4, "int32_t width");
_Static_assert(sizeof(zfl_event) == 16, "zfl_event size");
_Static_assert(offsetof(zfl_event, kind) == 0, "kind offset");
_Static_assert(offsetof(zfl_event, request_id) == 4, "request_id offset");
_Static_assert(offsetof(zfl_event, status) == 8, "status offset");
_Static_assert(offsetof(zfl_event, value) == 12, "value offset");

_Static_assert(ZFL_OK == 0, "ZFL_OK");
_Static_assert(ZFL_EMPTY == 1, "ZFL_EMPTY");
_Static_assert(ZFL_BUSY == 2, "ZFL_BUSY");
_Static_assert(ZFL_INVALID == -1, "ZFL_INVALID");
_Static_assert(ZFL_STATE == -2, "ZFL_STATE");
_Static_assert(ZFL_FAILED == -3, "ZFL_FAILED");

_Static_assert(ZFL_READY == 1, "ZFL_READY");
_Static_assert(ZFL_PROBE == 2, "ZFL_PROBE");
_Static_assert(ZFL_CANCELLED == 3, "ZFL_CANCELLED");
_Static_assert(ZFL_STOPPED == 4, "ZFL_STOPPED");
_Static_assert(ZFL_ERROR == 5, "ZFL_ERROR");

int main(void) {
    zfl_event ev = { ZFL_READY, 42u, ZFL_OK, 7u };
    if (ev.kind != 1u || ev.request_id != 42u || ev.status != 0 || ev.value != 7u) {
        return 1;
    }
    printf("PASS: zfl_abi.h layout and enum contract\\n");
    return 0;
}
"""
            )
            subprocess.run(
                [
                    cc,
                    "-std=c11",
                    "-Wall",
                    "-Wextra",
                    "-Werror",
                    "-I",
                    str(ABI_H.parent),
                    str(src),
                    "-o",
                    str(exe),
                ],
                check=True,
            )
            out = subprocess.run([str(exe)], check=True, capture_output=True, text=True)
            self.assertIn("PASS: zfl_abi.h layout and enum contract", out.stdout)

    def test_rust_abi_exports_and_probe_contract(self):
        abi_rs = ABI_RS.read_text()
        abi_h = ABI_H.read_text()
        probe = ABI_PROBE.read_text()
        for sym in EXPECTED_SYMBOLS:
            self.assertRegex(
                abi_rs,
                rf'#\[unsafe\(no_mangle\)\]\s+pub\s+(?:unsafe\s+)?extern\s+"C"\s+fn\s+{sym}\b',
                f"Missing no_mangle C export for {sym}",
            )
            self.assertIn(sym, abi_h, f"Missing header declaration for {sym}")
        self.assertIn("#[repr(C)]", abi_rs)
        self.assertIn("Rust panic=abort; no unwinding across this ABI.", abi_h)
        self.assertIn('!path.starts_with("p3-abi-")', abi_rs)
        self.assertIn("create_new(true)", abi_rs)
        self.assertIn('_Static_assert(sizeof(void *) == 4, "ARMv7 pointer ABI");', probe)
        self.assertIn("P31 EXISTING DATABASE REFUSAL PASS", probe)


if __name__ == "__main__":
    unittest.main(verbosity=2)
