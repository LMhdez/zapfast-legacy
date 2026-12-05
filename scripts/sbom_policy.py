"""Distribution inventory shared by Preview packaging and readback."""
import hashlib
import io
import json
from pathlib import PurePosixPath
import re
import zipfile

INVENTORY = "Build-Inventory.json"
RUST_TEXTS = "Rust-License-Texts.zip"
SBOM = "SBOM.spdx.json"
NOTICES = "Rust-THIRD-PARTY-NOTICES.txt"
CODECS = {
    "libwebp": ("1.6.0", "https://storage.googleapis.com/downloads.webmproject.org/releases/webp/libwebp-1.6.0.tar.gz",
                ("libwebp.a", "libwebpdemux.a", "libsharpyuv.a")),
    "libogg": ("1.3.6", "https://downloads.xiph.org/releases/ogg/libogg-1.3.6.tar.gz", ("libogg.a",)),
    "opus": ("1.6.1", "https://downloads.xiph.org/releases/opus/opus-1.6.1.tar.gz", ("libopus.a",)),
    "opusfile": ("0.12", "https://downloads.xiph.org/releases/opus/opusfile-0.12.tar.gz",
                 ("libopusfile.a", "libopusurl.a")),
}
REVIEWED_CARGO_LICENSES = {
    "MIT/Apache-2.0": "MIT OR Apache-2.0",
    "Apache-2.0/MIT": "Apache-2.0 OR MIT",
    "Unlicense/MIT": "Unlicense OR MIT",
    "Apache-2.0 / MIT": "Apache-2.0 OR MIT",
}


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def read_json(data):
    def unique(pairs):
        value = dict(pairs)
        require(len(value) == len(pairs), "duplicate inventory/SBOM JSON key")
        return value

    return json.loads(data, object_pairs_hook=unique)


def check_expression(expression):
    # The independent SPDX tools check the grammar and the SPDX identifier
    # list in CI. Reject raw legacy delimiters at every package readback.
    require(isinstance(expression, str) and re.fullmatch(r"[A-Za-z0-9.()+ -]+", expression),
            f"invalid SPDX license expression: {expression!r}")
    return expression


def cargo_expression(raw):
    return check_expression(REVIEWED_CARGO_LICENSES.get(raw, raw or "NOASSERTION"))


def verify_inventory(inventory, document, read, members, *, executable, profile):
    require(inventory.get("schema") == 1 and inventory.get("profile") == profile,
            "invalid build inventory profile/schema")
    require(inventory["executable_sha256"] == sha(executable), "inventory executable digest mismatch")
    require(document["documentNamespace"] == inventory["document_namespace"], "SBOM namespace mismatch")
    require(document.get("spdxVersion") == "SPDX-2.3", "invalid SBOM version")

    files = inventory["distribution_sha256"]
    codec_paths = {name for name in members if name.startswith("Codec-Licenses/")}
    require(set(files) == {SBOM, NOTICES, RUST_TEXTS, "Ninegram-LICENSE.txt",
                           "whatsapp-rust-LICENSE.txt", *codec_paths}, "incomplete notice/SBOM digest inventory")
    for path, digest in files.items():
        content = read(path)
        require(content and sha(content) == digest, f"distribution digest mismatch: {path}")

    packages = {row["SPDXID"]: row for row in document["packages"]}
    require(len(packages) == len(document["packages"]), "duplicate SPDX package")
    rows = {row["spdx_id"]: row for row in inventory["packages"]}
    require(len(rows) == len(inventory["packages"]) and rows.keys() == packages.keys(),
            "SPDX and build inventory packages differ")
    codec_rows = {row["name"]: row for row in rows.values() if row["kind"] == "codec"}
    require(codec_rows.keys() == CODECS.keys(), "missing or unexpected linked codec")
    codec_archives = set()
    for name, (version, source, archives) in CODECS.items():
        row = codec_rows[name]
        require(row["version"] == version and row["source"] == source, f"codec pin mismatch: {name}")
        require(set(row["archives"]) == set(archives), f"codec archive inventory mismatch: {name}")
        require(any(archive["selected_members"] for archive in row["archives"].values()),
                f"codec has no link-map members: {name}")
        for archive in row["archives"].values():
            require(re.fullmatch(r"[0-9a-f]{64}", archive["sha256"]), "invalid archive SHA-256")
        codec_archives.update(row["archives"])
        require(any(path.startswith(f"Codec-Licenses/{name}-{version}/")
                    and PurePosixPath(path).name in ("COPYING", "LICENSE") for path in codec_paths),
                f"missing codec license: {name}")
    require(set(inventory["codec_build_archives"]) == codec_archives,
            "built and inventoried codec archives differ")

    expected_texts = {}
    notice_text = read(NOTICES).decode("utf-8")
    for id, row in rows.items():
        pkg = packages[id]
        license = check_expression(row["license"])
        for field in ("licenseDeclared", "licenseConcluded"):
            check_expression(pkg[field])
        require((pkg["name"], pkg["versionInfo"], pkg["downloadLocation"], pkg["licenseDeclared"])
                == (row["name"], row["version"], row["source"], license),
                f"SPDX package does not match inventory: {id}")
        if row["kind"] == "rust":
            require(f"{id} | {row['name']} {row['version']} | {license}" in notice_text,
                    f"missing Rust notice: {id}")
            require(bool(row["license_texts"]) != bool(row["notice_gap"]), f"invalid Rust notice disposition: {id}")
            expected_texts.update(row["license_texts"])

    with zipfile.ZipFile(io.BytesIO(read(RUST_TEXTS))) as texts:
        require(sorted(texts.namelist()) == sorted(expected_texts), "Rust license text inventory mismatch")
        for path, digest in expected_texts.items():
            content = texts.read(path)
            require(content.strip() and sha(content) == digest, f"Rust license digest mismatch: {path}")

    for license in ("Ninegram-LICENSE.txt", "whatsapp-rust-LICENSE.txt"):
        text = read(license)
        require(b"Permission is hereby granted" in text and b"THE SOFTWARE IS PROVIDED" in text,
                f"incomplete MIT license: {license}")
    return len(packages)
