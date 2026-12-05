#!/usr/bin/env python3
"""Deep offline ARMv7 Mach-O, CodeDirectory SHA-1/SHA-256, and IPA bundle/SBOM verifier (ZFL-A10-003, SMOKE-01)."""
import hashlib
import json
import plistlib
import struct
import zipfile

MH_MAGIC = 0xFEEDFACE
CPU_TYPE_ARM = 12
CPU_SUBTYPE_ARM_V7 = 9
MH_EXECUTE = 2

LC_SEGMENT = 0x1
LC_SYMTAB = 0x2
LC_UNIXTHREAD = 0x5
LC_LOAD_DYLIB = 0xC
LC_LOAD_WEAK_DYLIB = 0x80000018
LC_CODE_SIGNATURE = 0x1D
LC_VERSION_MIN_IPHONEOS = 0x25
LC_BUILD_VERSION = 0x32
LC_MAIN = 0x80000028

N_TYPE = 0x0E
N_UNDF = 0x0
N_EXT = 0x01

CSMAGIC_EMBEDDED_SIGNATURE = 0xFADE0CC0
CSMAGIC_CODEDIRECTORY = 0xFADE0C02
CSMAGIC_REQUIREMENTS = 0xFADE0C01
CSMAGIC_ENTITLEMENTS = 0xFADE7171
CSMAGIC_DER_ENTITLEMENTS = 0xFADE7172

EXPECTED_ASSETS = {
    "tab-chats.png",
    "tab-chats@2x.png",
    "tab-settings.png",
    "tab-settings@2x.png",
    "tab-account.png",
    "tab-account@2x.png",
    "AppIcon60x60@2x.png",
    "AppIcon76x76~ipad.png",
    "AppIcon76x76@2x~ipad.png",
    "AppIcon83.5x83.5@2x~ipad.png",
}

FORBIDDEN_IMPORTS = ("_clock_gettime", "_fclonefileat")


def require(ok, msg):
    if not ok:
        raise RuntimeError(msg)


def verify_png_bytes(data, name="asset.png"):
    require(len(data) >= 33 and data[:8] == b"\x89PNG\r\n\x1a\n", f"invalid PNG header: {name}")
    ihdr_len, ihdr_type = struct.unpack_from(">I4s", data, 8)
    require(ihdr_type == b"IHDR" and ihdr_len == 13, f"missing/bad IHDR chunk: {name}")
    width, height = struct.unpack_from(">II", data, 16)
    require(0 < width <= 4096 and 0 < height <= 4096, f"invalid PNG dimensions: {name}")
    return width, height


def parse_macho_deep(binary):
    require(len(binary) >= 28, "binary too small for Mach-O header")
    magic, cpu, sub, kind, ncmd, cmdsize, _flags = struct.unpack_from("<7I", binary, 0)
    require(
        (magic, cpu, sub & 0xFFFFFF, kind) == (MH_MAGIC, CPU_TYPE_ARM, CPU_SUBTYPE_ARM_V7, MH_EXECUTE),
        "not ARMv7 MH_EXECUTE",
    )
    require(0 < ncmd <= cmdsize // 8 and 28 + cmdsize <= len(binary), "bad Mach-O load commands")

    pos = 28
    versions = []
    text_seg = None
    entry_addrs = []
    symtab = None
    dylibs = []
    sig_range = None

    for _ in range(ncmd):
        cmd, size = struct.unpack_from("<II", binary, pos)
        require(8 <= size <= 28 + cmdsize - pos, "invalid load command size")
        if cmd == LC_SEGMENT:
            require(size >= 56, "truncated LC_SEGMENT")
            segname_raw, vmaddr, vmsize, fileoff, filesize, _maxprot, _initprot, nsects, _sflags = struct.unpack_from(
                "<16s8I", binary, pos + 8
            )
            segname = segname_raw.split(b"\x00", 1)[0]
            require(fileoff <= len(binary) and fileoff + filesize <= len(binary), f"segment {segname!r} out of file bounds")
            require(size >= 56 + nsects * 68, f"truncated sections in {segname!r}")
            for s in range(nsects):
                sec_off = pos + 56 + s * 68
                _sname, _sgname, _addr, s_size, s_off, _align, _reloff, _nreloc, s_flags = struct.unpack_from(
                    "<16s16s7I", binary, sec_off
                )
                sec_type = s_flags & 0xFF
                if sec_type not in (0x1, 0xC) and s_size > 0:  # S_ZEROFILL / S_THREAD_LOCAL_ZEROFILL
                    require(s_off <= len(binary) and s_off + s_size <= len(binary), "section out of bounds")
            if segname == b"__TEXT":
                text_seg = (vmaddr, vmsize, fileoff, filesize)
        elif cmd == LC_VERSION_MIN_IPHONEOS:
            require(size >= 16, "invalid LC_VERSION_MIN_IPHONEOS")
            versions.append(struct.unpack_from("<I", binary, pos + 8)[0])
        elif cmd == LC_BUILD_VERSION:
            raise RuntimeError("forbidden LC_BUILD_VERSION command")
        elif cmd == LC_UNIXTHREAD:
            require(size >= 16 + 17 * 4, "truncated LC_UNIXTHREAD")
            flavor, count = struct.unpack_from("<II", binary, pos + 8)
            require(flavor == 1 and count >= 17, "unexpected ARM thread state")
            pc = struct.unpack_from("<I", binary, pos + 16 + 15 * 4)[0]
            entry_addrs.append(("unixthread", pc))
        elif cmd == LC_MAIN:
            require(size >= 24, "truncated LC_MAIN")
            entryoff, _stacksize = struct.unpack_from("<QQ", binary, pos + 8)
            entry_addrs.append(("main", entryoff))
        elif cmd == LC_SYMTAB:
            require(size >= 24, "truncated LC_SYMTAB")
            symoff, nsyms, stroff, strsize = struct.unpack_from("<4I", binary, pos + 8)
            require(symoff + nsyms * 12 <= len(binary), "symtab out of bounds")
            require(stroff + strsize <= len(binary), "strtab out of bounds")
            symtab = (symoff, nsyms, stroff, strsize)
        elif cmd in (LC_LOAD_DYLIB, LC_LOAD_WEAK_DYLIB):
            require(size >= 24, "truncated LC_LOAD_DYLIB")
            name_off = struct.unpack_from("<I", binary, pos + 8)[0]
            require(name_off < size, "bad dylib name offset")
            raw_name = binary[pos + name_off : pos + size].split(b"\x00", 1)[0]
            dylibs.append(raw_name.decode("utf-8", errors="replace"))
        elif cmd == LC_CODE_SIGNATURE:
            require(size >= 16, "invalid LC_CODE_SIGNATURE")
            off, count = struct.unpack_from("<II", binary, pos + 8)
            require(0 < off < off + count <= len(binary), "invalid signature bounds")
            require(sig_range is None, "duplicate LC_CODE_SIGNATURE")
            sig_range = (off, count)
        pos += size

    require(pos == 28 + cmdsize, "load command padding mismatch")
    require(versions == [0x90300], f"unexpected deployment version: {versions}")
    require(text_seg is not None and text_seg[1] > 0, "missing __TEXT segment")
    require(len(entry_addrs) >= 1, "missing LC_UNIXTHREAD/LC_MAIN entry point")

    text_vm, text_vmsz, text_foff, text_fsz = text_seg
    for kind_entry, val in entry_addrs:
        if kind_entry == "unixthread":
            require(text_vm <= val < text_vm + text_vmsz, f"LC_UNIXTHREAD pc 0x{val:x} outside __TEXT")
        else:
            require(val < text_fsz and text_foff + val < len(binary), f"LC_MAIN entryoff 0x{val:x} outside __TEXT")

    require(not any("libsqlite3" in d for d in dylibs), f"unexpected system SQLite dylib in Mach-O: {dylibs}")

    undef_syms = []
    if symtab is not None:
        symoff, nsyms, stroff, strsize = symtab
        strtab = binary[stroff : stroff + strsize]
        for i in range(nsyms):
            n_strx, n_type, _sect, _desc, _val = struct.unpack_from("<IBBH I", binary, symoff + i * 12)
            if (n_type & N_TYPE) == N_UNDF and (n_type & N_EXT) and n_strx < len(strtab):
                end = strtab.find(b"\x00", n_strx)
                name = (strtab[n_strx:] if end == -1 else strtab[n_strx:end]).decode("utf-8", errors="replace")
                undef_syms.append(name)
                require(name not in FORBIDDEN_IMPORTS, f"forbidden Mach-O undefined symbol: {name}")

    require(sig_range is not None, "missing LC_CODE_SIGNATURE")
    sig_off, sig_len = sig_range
    verify_code_signature(binary, sig_off, sig_len)

    return {
        "dylibs": dylibs,
        "undefined_symbols_count": len(undef_syms),
        "entry": entry_addrs[0],
        "sig_range": sig_range,
    }


def verify_code_signature(binary, sig_off, sig_len):
    sig = binary[sig_off : sig_off + sig_len]
    require(len(sig) >= 12, "truncated CS_SuperBlob")
    magic, length, count = struct.unpack_from(">III", sig, 0)
    require(magic == CSMAGIC_EMBEDDED_SIGNATURE and 12 + 8 * count <= length <= len(sig), "invalid CS_SuperBlob")

    blobs = {}
    ranges = []
    for i in range(count):
        slot, off = struct.unpack_from(">II", sig, 12 + 8 * i)
        require(slot not in blobs, f"duplicate CS slot {slot}")
        require(12 + 8 * count <= off <= length - 8, f"bad CS slot offset {slot}")
        b_magic, b_size = struct.unpack_from(">II", sig, off)
        require(8 <= b_size <= length - off, f"bad CS blob size {slot}")
        require(all(off + b_size <= a or off >= b for a, b in ranges), "overlapping CS blobs")
        ranges.append((off, off + b_size))
        blobs[slot] = (b_magic, sig[off : off + b_size])

    require(0 in blobs and blobs[0][0] == CSMAGIC_CODEDIRECTORY, "missing CS_CodeDirectory (slot 0)")
    require(5 in blobs and blobs[5][0] == CSMAGIC_ENTITLEMENTS, "missing XML entitlements (slot 5)")
    require(7 in blobs and blobs[7][0] == CSMAGIC_DER_ENTITLEMENTS, "missing DER entitlements (slot 7)")

    cd = blobs[0][1]
    require(len(cd) >= 44, "truncated CodeDirectory")
    (
        cd_magic,
        cd_len,
        _version,
        _flags,
        hash_off,
        ident_off,
        n_special,
        n_code,
        code_limit,
        hash_size,
        hash_type,
        _platform,
        page_shift,
        _spare2,
    ) = struct.unpack_from(">9I4BI", cd, 0)

    require(cd_magic == CSMAGIC_CODEDIRECTORY and cd_len == len(cd), "CodeDirectory header mismatch")
    require(ident_off < len(cd), "invalid CodeDirectory identOffset")
    require(code_limit == sig_off, f"CodeDirectory codeLimit must equal signature offset ({code_limit} != {sig_off})")
    require(n_special >= 7, "CodeDirectory missing special slot for DER entitlements (-7)")
    require(page_shift >= 12 and page_shift <= 16, f"unexpected CodeDirectory pageSize shift {page_shift}")
    page_bytes = 1 << page_shift

    if hash_type == 1:
        require(hash_size == 20, "SHA-1 CodeDirectory must have hashSize=20")
        hasher = hashlib.sha1
    elif hash_type == 2:
        require(hash_size == 32, "SHA-256 CodeDirectory must have hashSize=32")
        hasher = hashlib.sha256
    else:
        raise RuntimeError(f"unsupported CodeDirectory hashType {hash_type}")

    expected_pages = (code_limit + page_bytes - 1) // page_bytes
    require(n_code == expected_pages and n_code > 0, f"CodeDirectory nCodeSlots {n_code} != {expected_pages}")
    special_start = hash_off - n_special * hash_size
    require(44 <= ident_off < special_start and cd.find(b"\0", ident_off, special_start) > ident_off,
            "CodeDirectory identifier overlaps hash table or is unterminated")
    require(hash_off + n_code * hash_size <= len(cd), "CodeDirectory code slot table out of bounds")

    for i in range(n_code):
        start = i * page_bytes
        end = min(start + page_bytes, code_limit)
        actual = hasher(binary[start:end]).digest()
        slot_pos = hash_off + i * hash_size
        recorded = cd[slot_pos : slot_pos + hash_size]
        require(actual == recorded, f"CodeDirectory hash mismatch on page {i}")

    if 2 in blobs:
        require(blobs[2][0] == CSMAGIC_REQUIREMENTS, "invalid CS_Requirements (slot 2)")
    for slot in ((2, 5, 7) if 2 in blobs else (5, 7)):
        slot_pos = hash_off - slot * hash_size
        recorded = cd[slot_pos : slot_pos + hash_size]
        require(recorded != bytes(hash_size), f"CodeDirectory special slot -{slot} hash is empty")
        require(hasher(blobs[slot][1]).digest() == recorded, f"CodeDirectory special slot -{slot} hash mismatch")


def verify_ipa_bundle_deep(ipa_bytes, app_name="ZapFastPreview", *, inventory_profile=None):
    base = f"Payload/{app_name}.app/"
    with zipfile.ZipFile(io_bytes := __import__("io").BytesIO(ipa_bytes)) as z:
        names = set(z.namelist())
        require(base + "Info.plist" in names and base + app_name in names, "missing executable or Info.plist")
        require(base + "Ninegram-LICENSE.txt" in names, "missing Ninegram-LICENSE.txt")
        require(base + "whatsapp-rust-LICENSE.txt" in names, "missing whatsapp-rust-LICENSE.txt")
        require(base + "Rust-THIRD-PARTY-NOTICES.txt" in names, "missing Rust-THIRD-PARTY-NOTICES.txt")
        require(base + "SBOM.spdx.json" in names, "missing SBOM.spdx.json")

        sbom_raw = z.read(base + "SBOM.spdx.json")
        sbom = json.loads(sbom_raw.decode("utf-8"))
        require(sbom.get("spdxVersion") == "SPDX-2.3", "invalid SBOM spdxVersion")
        pkg_names = {p.get("name") for p in sbom.get("packages", [])}
        require({"whatsapp-rust", "libwebp", "opus"}.issubset(pkg_names), f"SBOM missing core packages: {pkg_names}")

        notices = z.read(base + "Rust-THIRD-PARTY-NOTICES.txt").decode("utf-8")
        require("whatsapp-rust" in notices and len(notices) > 100, "invalid Rust-THIRD-PARTY-NOTICES.txt")

        for asset in EXPECTED_ASSETS:
            member = base + asset
            require(member in names, f"missing bundled PNG asset: {asset}")
            verify_png_bytes(z.read(member), asset)

        info = plistlib.loads(z.read(base + "Info.plist"))
        require(info.get("CFBundleShortVersionString") == "2.0", "Info.plist CFBundleShortVersionString must be 2.0")
        icons = info.get("CFBundleIcons", {}).get("CFBundlePrimaryIcon", {}).get("CFBundleIconFiles", [])
        ipad_icons = info.get("CFBundleIcons~ipad", {}).get("CFBundlePrimaryIcon", {}).get("CFBundleIconFiles", [])
        require(bool(icons) and bool(ipad_icons), "Info.plist missing CFBundleIcons metadata")

        binary = z.read(base + app_name)
        if inventory_profile is not None:
            import sbom_policy as policy

            members = [name.removeprefix(base) for name in z.namelist() if name.startswith(base)]
            require(len(set(members)) == len(members), "duplicate IPA member")

            def read(name):
                require(name in members, f"missing inventory/notice member: {name}")
                return z.read(base + name)

            policy.verify_inventory(policy.read_json(read(policy.INVENTORY)), policy.read_json(sbom_raw),
                                    read, members, executable=binary, profile=inventory_profile)
    macho_info = parse_macho_deep(binary)
    return {"macho": macho_info, "sbom_packages": len(sbom.get("packages", [])), "assets_verified": len(EXPECTED_ASSETS)}
