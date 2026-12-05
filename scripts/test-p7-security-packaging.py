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
import subprocess
from types import SimpleNamespace
import tempfile
import unittest
from unittest.mock import patch
import zipfile

import sbom_policy as policy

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
    def test_supplemental_license_text_must_match_source_pin(self):
        body = b"pinned license fixture"
        entry = {"name": "LICENSE-MIT", "url": "https://example.test/notice", "sha256": policy.sha(body)}
        with patch.object(g_sbom, "urlopen", return_value=io.BytesIO(body)):
            self.assertEqual(g_sbom.pinned_notices([entry])["LICENSE-MIT"], (body, entry["url"], entry["sha256"]))
        with patch.object(g_sbom, "urlopen", return_value=io.BytesIO(body + b"!")):
            with self.assertRaisesRegex(RuntimeError, "pinned notice digest mismatch"):
                g_sbom.pinned_notices([entry])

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
            root = Path(td)
            bundle, out, codec_lib = (root / name for name in ("bundle", "out", "lib"))
            release = root / "armv7-apple-ios/release"
            for directory in (bundle, codec_lib, release):
                directory.mkdir(parents=True)
            executable = b"synthetic executable bytes"
            (bundle / "ZapFastPreview").write_bytes(executable)
            mit = b"MIT License\nPermission is hereby granted\nTHE SOFTWARE IS PROVIDED\n"
            for name in ("Ninegram-LICENSE.txt", "whatsapp-rust-LICENSE.txt"):
                (bundle / name).write_bytes(mit)
            archives = []
            for name, (version, _, files) in policy.CODECS.items():
                notice = bundle / "Codec-Licenses" / f"{name}-{version}" / "COPYING"
                notice.parent.mkdir(parents=True)
                notice.write_text(f"{name} source license fixture")
                for archive in files:
                    (codec_lib / archive).write_text(f"fixture archive {archive}")
                archives.append((files[0], f"{name}.o"))

            artifacts = []
            for crate, license, suffix, member, features in (
                ("whatsapp-rust", "MIT", ".a", "whatsapp_rust.engine.o", ["mobile-core"]),
                ("ring", "MIT/Apache-2.0", ".rlib", "ring.compiled.o", []),
                ("host-only", "", ".so", "build-plugin.o", []),
            ):
                source = root / crate
                source.mkdir()
                manifest = source / "Cargo.toml"
                manifest.write_text(f'[package]\nname="{crate}"\nversion="1.0.0"\nlicense="{license}"\n')
                (source / "LICENSE").write_bytes(mit)
                obj = source / member
                obj.write_text("synthetic archive member")
                compiled = (root if suffix == ".so" else release) / f"lib{crate}{suffix}"
                subprocess.run(["ar", "rcs", compiled, obj], check=True)
                artifacts.append(dict(reason="compiler-artifact", package_id=crate, manifest_path=str(manifest),
                                      target=dict(name=crate, kind=["proc-macro" if suffix==".so" else "lib"]),
                                      filenames=[str(compiled)], profile=dict(test=False), features=features))
            variant = dict(artifacts[1], features=["build-std-variant"])
            artifacts.append(variant)
            engine = release / "libwhatsapp-rust.a"
            build_log = root / "build.log"
            build_log.write_text("\n".join(json.dumps(artifact) for artifact in artifacts))
            target_spec = root / "armv7-apple-ios.json"
            target_spec.write_text('{"arch":"arm"}')
            link_map = root / "link-map.txt"
            wrapped_ring = "whatsapp_rust-abcd.ring.ring.1234-cgu.0.rcgu.o.rcgu.o"
            objects = [("engine.a", "whatsapp_rust.engine.o"), ("engine.a", wrapped_ring), *archives]
            link_map.write_bytes((
                "# Object files:\n"
                + "".join(f"[ {i}] /link/{archive}({member})\n" for i, (archive, member) in enumerate(objects, 1))
                + "# Sections:\n# Symbols:\n# Address\tSize\tFile Name\n"
                + "".join(f"0x{i:04x} 0x0004 [ {i}] _linked_{i}\n" for i in range(1, len(objects) + 1))
            ).encode() + b"0x0001 0x0001 [ 1] _legacy_\xc0\n")
            args = SimpleNamespace(bundle=bundle, out=out, target_spec=target_spec, target_release=release,
                                   link_map=link_map, codec_lib=codec_lib, engine=engine, build_log=build_log,
                                   features="mobile-core", commit="a" * 40, run="10-1", profile="normal",
                                   upstream_root=None)
            inventory = g_sbom.generate(args)
            document = json.loads((out / policy.SBOM).read_text())
            self.assertEqual(document["spdxVersion"], "SPDX-2.3")
            names = {package["name"] for package in document["packages"]}
            self.assertEqual(names, {"ZapFastPreview", "ninegram", "whatsapp-rust", "opus",
                                     "opusfile", "libogg", "libwebp", "ring"})
            self.assertEqual(inventory["host_or_build_units"], [("host-only", "proc-macro")])
            ring = next(row for row in inventory["packages"] if row["name"] == "ring")
            self.assertEqual(ring["license"], "MIT OR Apache-2.0")
            self.assertEqual(ring["link_members"], [wrapped_ring])
            self.assertEqual(ring["cargo_feature_sets"], [[], ["build-std-variant"]])
            self.assertIn("ring 1.0.0 | MIT OR Apache-2.0", (out / policy.NOTICES).read_text())
            files = {path: ((out if (out / path).is_file() else bundle) / path).read_bytes()
                     for path in inventory["distribution_sha256"]}
            verify = lambda data, doc, members: policy.verify_inventory(data, doc, members.__getitem__, members,
                                                                       executable=executable, profile="normal")
            self.assertEqual(verify(inventory, document, files), len(names))
            for mutation, error in (
                ("slash", "invalid SPDX license expression"),
                ("phantom", "missing or unexpected linked codec"),
                ("missing", "missing or unexpected linked codec"),
                ("version", "codec pin mismatch"),
                ("notice", "distribution digest mismatch"),
                ("manifest", "SPDX package does not match inventory"),
            ):
                with self.subTest(mutation=mutation):
                    inv = json.loads(json.dumps(inventory))
                    doc = json.loads(json.dumps(document))
                    packaged = dict(files)
                    idx = next(i for i, row in enumerate(inv["packages"]) if row["name"] == "libwebp")
                    id = inv["packages"][idx]["spdx_id"]
                    spdx = next(row for row in doc["packages"] if row["SPDXID"] == id)
                    if mutation == "slash":
                        spdx["licenseDeclared"] = "MIT/Apache-2.0"
                    elif mutation == "phantom":
                        inv["packages"][idx]["name"] = "libvpx"
                    elif mutation == "missing":
                        inv["packages"].pop(idx)
                        doc["packages"].remove(spdx)
                    elif mutation == "version":
                        inv["packages"][idx]["version"] = "0.0"
                    elif mutation == "notice":
                        packaged[policy.NOTICES] = b""
                    else:
                        spdx["downloadLocation"] = "NOASSERTION"
                    with self.assertRaisesRegex(RuntimeError, error):
                        verify(inv, doc, packaged)
            args.profile = "ssh"
            args.run = "12-1"
            ssh = g_sbom.generate(args)
            self.assertNotEqual(ssh["document_namespace"], inventory["document_namespace"])

    def test_codedirectory_covers_entire_executable_and_both_entitlements(self):
        valid = build_synthetic_signed_arm_macho()
        signature_offset, _ = v_macho.parse_macho_deep(valid)["sig_range"]
        directory_offset = signature_offset + struct.unpack_from(">I", valid, signature_offset + 16)[0]
        for field, value, message in (
            (32, signature_offset - 1, "codeLimit must equal"),
            (24, 6, "missing special slot for DER entitlements"),
        ):
            with self.subTest(field=field):
                malformed = bytearray(valid)
                struct.pack_into(">I", malformed, directory_offset + field, value)
                with self.assertRaisesRegex(RuntimeError, message):
                    v_macho.parse_macho_deep(malformed)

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
