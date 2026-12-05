#!/usr/bin/env python3
"""Behavioral regression suite for AGY-FIX-01 security, packaging, SBOM, toolchain pin, Mach-O/CS_CodeDirectory, and runbook checks."""
import hashlib
import importlib.util
import io
import json
from pathlib import Path
import plistlib
import re
import struct
import tempfile
import unittest
import zipfile

ROOT = Path(__file__).resolve().parents[1]


def load_module(name, relpath):
    spec = importlib.util.spec_from_file_location(name, ROOT / relpath)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


v_tc = load_module("verify_toolchain_archive", "scripts/verify-toolchain-archive.py")
g_sbom = load_module("generate_sbom", "scripts/generate-sbom.py")
v_macho = load_module("verify_macho_ipa", "scripts/verify_macho_ipa.py")


def build_synthetic_signed_arm_macho(
    *,
    code_payload=b"\x00\xf0\x20\xe3" * 1024,
    entry_pc=0x4000,
    corrupt_page0=False,
    empty_special5=False,
    forbidden_sym=None,
    bad_dylib=None,
):
    """Construct a valid minimal 32-bit ARMv7 MH_EXECUTE Mach-O with LC_SEGMENT(__TEXT), LC_UNIXTHREAD, LC_SYMTAB, LC_LOAD_DYLIB, and CS_CodeDirectory."""
    ent_xml = plistlib.dumps({"keychain-access-groups": ["com.lmhdez.zapfast-legacy.preview"]})
    # Minimal canonical DER matching preview-recovery-package.expected_der()
    def tlv(tag, val):
        n = len(val)
        l = bytes([n]) if n < 128 else bytes([0x80 + ((n.bit_length() + 7) // 8)]) + n.to_bytes((n.bit_length() + 7) // 8, "big")
        return bytes([tag]) + l + val

    ent_der = tlv(0x31, tlv(0x30, tlv(0x0C, b"keychain-access-groups") + tlv(0x30, tlv(0x0C, b"com.lmhdez.zapfast-legacy.preview"))))

    # Load commands:
    # 1. LC_SEGMENT (__TEXT): size 56
    # 2. LC_VERSION_MIN_IPHONEOS: size 16 (version 0x90300)
    # 3. LC_UNIXTHREAD: size 16 + 17*4 = 84
    # 4. LC_LOAD_DYLIB: size 24 + padded path
    # 5. LC_SYMTAB: size 24
    # 6. LC_CODE_SIGNATURE: size 16
    dylib_str = (bad_dylib or "/System/Library/Frameworks/Foundation.framework/Foundation").encode() + b"\x00"
    while len(dylib_str) % 4 != 0:
        dylib_str += b"\x00"
    dylib_cmd_sz = 24 + len(dylib_str)

    sym_name = (forbidden_sym or "_NSLog").encode() + b"\x00"
    strtab = b"\x00" + sym_name
    nlist = struct.pack("<IBBH I", 1, 0x01, 0, 0, 0)  # N_UNDF | N_EXT

    ncmds = 6
    cmdsize = 56 + 16 + 84 + dylib_cmd_sz + 24 + 16
    header_and_cmds_end = 28 + cmdsize
    # Pad code segment so text starts at offset 0 and file size covers header+cmds+code_payload
    text_vm = 0x4000
    pre_sym = bytearray(header_and_cmds_end)
    pre_sym.extend(code_payload)
    while len(pre_sym) % 4 != 0:
        pre_sym.append(0)
    symoff = len(pre_sym)
    pre_sym.extend(nlist)
    stroff = len(pre_sym)
    pre_sym.extend(strtab)
    while len(pre_sym) % 16 != 0:
        pre_sym.append(0)
    sig_off = len(pre_sym)
    code_limit = sig_off

    text_size = max(sig_off, 0x2000)

    # Build LC_CODE_SIGNATURE superblob with CodeDirectory (0), XML ent (5), DER ent (7)
    blob_xml = struct.pack(">II", 0xFADE7171, 8 + len(ent_xml)) + ent_xml
    blob_der = struct.pack(">II", 0xFADE7172, 8 + len(ent_der)) + ent_der

    hash_size = 20  # SHA-1
    page_shift = 12  # 4096
    page_bytes = 1 << page_shift
    n_special = 7
    n_code = (code_limit + page_bytes - 1) // page_bytes

    ident = b"com.lmhdez.zapfast-legacy.preview\x00"
    ident_offset = 44
    hash_offset = ident_offset + len(ident) + n_special * hash_size
    cd_len = hash_offset + n_code * hash_size

    cd = bytearray(cd_len)
    struct.pack_into(
        ">9I4BI",
        cd,
        0,
        0xFADE0C02,
        cd_len,
        0x20001,
        0,
        hash_offset,
        ident_offset,
        n_special,
        n_code,
        code_limit,
        hash_size,
        1,  # SHA-1
        0,
        page_shift,
        0,
    )
    cd[ident_offset : ident_offset + len(ident)] = ident

    # Fill special slots -5 and -7
    h5 = bytes(hash_size) if empty_special5 else hashlib.sha1(blob_xml).digest()
    h7 = hashlib.sha1(blob_der).digest()
    cd[hash_offset - 5 * hash_size : hash_offset - 4 * hash_size] = h5
    cd[hash_offset - 7 * hash_size : hash_offset - 6 * hash_size] = h7

    off0 = 12 + 8 * 3
    off5 = off0 + cd_len
    off7 = off5 + len(blob_xml)
    super_len = off7 + len(blob_der)

    # Assemble header & load commands BEFORE computing page hashes!
    struct.pack_into("<7I", pre_sym, 0, 0xFEEDFACE, 12, 9, 2, ncmds, cmdsize, 0x85)
    p = 28
    # LC_SEGMENT (__TEXT)
    struct.pack_into("<II16s8I", pre_sym, p, 0x1, 56, b"__TEXT", text_vm, text_size, 0, sig_off, 5, 5, 0, 0)
    p += 56
    # LC_VERSION_MIN_IPHONEOS
    struct.pack_into("<4I", pre_sym, p, 0x25, 16, 0x90300, 0)
    p += 16
    # LC_UNIXTHREAD
    regs = [0] * 17
    regs[15] = entry_pc
    struct.pack_into("<4I17I", pre_sym, p, 0x5, 84, 1, 17, *regs)
    p += 84
    # LC_LOAD_DYLIB
    struct.pack_into("<6I", pre_sym, p, 0xC, dylib_cmd_sz, 24, 2, 0x10000, 0x10000)
    pre_sym[p + 24 : p + dylib_cmd_sz] = dylib_str
    p += dylib_cmd_sz
    # LC_SYMTAB
    struct.pack_into("<6I", pre_sym, p, 0x2, 24, symoff, 1, stroff, len(strtab))
    p += 24
    # LC_CODE_SIGNATURE
    struct.pack_into("<4I", pre_sym, p, 0x1D, 16, sig_off, super_len)
    p += 16
    assert p == header_and_cmds_end

    # Fill code page hashes over assembled header + code + symtab
    raw_for_hash = bytes(pre_sym)
    for i in range(n_code):
        chunk = raw_for_hash[i * page_bytes : min((i + 1) * page_bytes, code_limit)]
        h = hashlib.sha1(chunk).digest()
        pos = hash_offset + i * hash_size
        cd[pos : pos + hash_size] = h

    superblob = (
        struct.pack(">III", 0xFADE0CC0, super_len, 3)
        + struct.pack(">IIIIII", 0, off0, 5, off5, 7, off7)
        + bytes(cd)
        + blob_xml
        + blob_der
    )
    assert len(superblob) == super_len

    if corrupt_page0:
        pre_sym[header_and_cmds_end] ^= 0xFF

    return bytes(pre_sym) + superblob


class P7SecurityPackagingTests(unittest.TestCase):
    def test_toolchain_archive_pin_verification(self):
        with tempfile.TemporaryDirectory() as td:
            p = Path(td) / "toolchain.tar.xz"
            payload = b"toolchain-bytes-" * 64
            p.write_bytes(payload)
            digest = hashlib.sha256(payload).hexdigest()
            size, actual = v_tc.verify_toolchain_archive(p, expected_sha256=digest, expected_size=len(payload))
            self.assertEqual((size, actual), (len(payload), digest))

            # 1-byte tamper rejected
            tampered = bytearray(payload)
            tampered[10] ^= 0x01
            p.write_bytes(bytes(tampered))
            with self.assertRaisesRegex(ValueError, "SHA-256 mismatch"):
                v_tc.verify_toolchain_archive(p, expected_sha256=digest, expected_size=len(payload))

            # Size mismatch rejected
            p.write_bytes(payload + b"\x00")
            with self.assertRaisesRegex(ValueError, "size mismatch"):
                v_tc.verify_toolchain_archive(p, expected_sha256=digest, expected_size=len(payload))

    def test_generate_sbom_and_notices_complete(self):
        with tempfile.TemporaryDirectory() as td:
            d = Path(td)
            meta = {
                "packages": [
                    {
                        "id": "whatsapp-rust 0.8.0",
                        "name": "whatsapp-rust",
                        "version": "0.8.0",
                        "license": "MIT",
                        "repository": "https://github.com/oxidezap/whatsapp-rust",
                    },
                    {
                        "id": "ring 0.17.8",
                        "name": "ring",
                        "version": "0.17.8",
                        "license": "ISC AND MIT",
                        "authors": ["Brian Smith"],
                    },
                ],
                "resolve": {"nodes": [{"id": "whatsapp-rust 0.8.0"}, {"id": "ring 0.17.8"}]},
            }
            sbom_path = d / "SBOM.spdx.json"
            notices_path = d / "Rust-THIRD-PARTY-NOTICES.txt"
            sbom = g_sbom.generate_sbom_and_notices(meta, sbom_path, notices_path)
            self.assertEqual(sbom["spdxVersion"], "SPDX-2.3")
            names = {p["name"] for p in sbom["packages"]}
            self.assertTrue({"ZapFastPreview", "ninegram", "whatsapp-rust", "libopus", "libwebp", "ring"}.issubset(names))
            notices = notices_path.read_text()
            self.assertIn("ring 0.17.8 | License: ISC AND MIT", notices)
            self.assertIn("whatsapp-rust", notices)

    def test_macho_deep_codedirectory_and_ipa_bundle_verifier(self):
        good_bin = build_synthetic_signed_arm_macho()
        res = v_macho.parse_macho_deep(good_bin)
        self.assertEqual(res["undefined_symbols_count"], 1)

        # Negative 1: 1-byte code page flip caught by CodeDirectory SHA-1
        bad_code = build_synthetic_signed_arm_macho(corrupt_page0=True)
        with self.assertRaisesRegex(RuntimeError, "CodeDirectory hash mismatch"):
            v_macho.parse_macho_deep(bad_code)

        # Negative 2: empty special slot -5 hash rejected
        bad_slot5 = build_synthetic_signed_arm_macho(empty_special5=True)
        with self.assertRaisesRegex(RuntimeError, "special slot -5 hash is empty"):
            v_macho.parse_macho_deep(bad_slot5)

        # Negative 3: entry PC outside __TEXT rejected
        bad_pc = build_synthetic_signed_arm_macho(entry_pc=0x900000)
        with self.assertRaisesRegex(RuntimeError, "outside __TEXT"):
            v_macho.parse_macho_deep(bad_pc)

        # Negative 4: forbidden _clock_gettime undefined symbol rejected
        bad_sym = build_synthetic_signed_arm_macho(forbidden_sym="_clock_gettime")
        with self.assertRaisesRegex(RuntimeError, "forbidden Mach-O undefined symbol"):
            v_macho.parse_macho_deep(bad_sym)

        # Negative 5: unexpected libsqlite3 dylib rejected
        bad_lib = build_synthetic_signed_arm_macho(bad_dylib="/usr/lib/libsqlite3.dylib")
        with self.assertRaisesRegex(RuntimeError, "unexpected system SQLite dylib"):
            v_macho.parse_macho_deep(bad_lib)

        # Build complete synthetic IPA and verify bundled assets, SBOM, Info.plist Version 2.0
        base = "Payload/ZapFastPreview.app/"
        info = plistlib.dumps(
            {
                "CFBundleShortVersionString": "2.0",
                "CFBundleIcons": {"CFBundlePrimaryIcon": {"CFBundleIconFiles": ["AppIcon60x60@2x.png"]}},
                "CFBundleIcons~ipad": {"CFBundlePrimaryIcon": {"CFBundleIconFiles": ["AppIcon76x76~ipad.png"]}},
            },
            fmt=plistlib.FMT_XML,
        )
        sbom_bytes = json.dumps({"spdxVersion": "SPDX-2.3", "packages": [{"name": "whatsapp-rust"}, {"name": "libwebp"}, {"name": "opus"}]}).encode()

        def make_ipa(omit_member=None):
            buf = io.BytesIO()
            with zipfile.ZipFile(buf, "w") as z:
                entries = {
                    base + "Info.plist": info,
                    base + "ZapFastPreview": good_bin,
                    base + "Ninegram-LICENSE.txt": b"MIT License\n",
                    base + "whatsapp-rust-LICENSE.txt": b"MIT License\n",
                    base + "Rust-THIRD-PARTY-NOTICES.txt": b"Third-party software notices for whatsapp-rust and crates\n" * 3,
                    base + "SBOM.spdx.json": sbom_bytes,
                }
                for asset in sorted(v_macho.EXPECTED_ASSETS):
                    entries[base + asset] = (ROOT / "native/ui/assets" / asset).read_bytes()
                for k, val in entries.items():
                    if k != omit_member:
                        z.writestr(k, val)
            return buf.getvalue()

        ipa_ok = make_ipa()
        out = v_macho.verify_ipa_bundle_deep(ipa_ok)
        self.assertEqual(out["assets_verified"], len(v_macho.EXPECTED_ASSETS))

        with self.assertRaisesRegex(RuntimeError, "missing SBOM"):
            v_macho.verify_ipa_bundle_deep(make_ipa(omit_member=base + "SBOM.spdx.json"))
        with self.assertRaisesRegex(RuntimeError, "missing bundled PNG asset"):
            v_macho.verify_ipa_bundle_deep(make_ipa(omit_member=base + "tab-account.png"))

    def test_png_assets_present_and_valid(self):
        assets_dir = ROOT / "native/ui/assets"
        for asset in sorted(v_macho.EXPECTED_ASSETS):
            p = assets_dir / asset
            self.assertTrue(p.is_file(), f"missing {p}")
            w, h = v_macho.verify_png_bytes(p.read_bytes(), asset)
            self.assertGreater(w, 0)
            self.assertGreater(h, 0)

    def test_ssh_runbook_uses_8_args_and_strict_ssh_checks(self):
        doc = (ROOT / "docs/ssh-acceptance-runbook.md").read_text()
        self.assertNotIn("--require-exact-sha", doc)
        self.assertNotIn("killall -TERM ZapFast ", doc)
        self.assertIn("ZapFastPreview", doc)
        self.assertEqual(doc.count("verify-rehearsal-package.py"), 2)
        self.assertIn("set -euo pipefail", doc)


if __name__ == "__main__":
    unittest.main()
