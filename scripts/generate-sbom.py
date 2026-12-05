#!/usr/bin/env python3
"""Build a Preview SPDX document from the actual Cargo artifacts and Mach-O link map."""
import argparse
import datetime
import json
from pathlib import Path
import re
import subprocess
import tomllib
from urllib.request import urlopen
import zipfile

from sbom_policy import CODECS, INVENTORY, NOTICES, RUST_TEXTS, SBOM, cargo_expression, require, sha

UPSTREAM = "c0d5bac823da23e23d0b749de947241fb5e67000"
DONOR = "336fe613098e4cba5f14de50a2d422b3ce1f8f5e"
REPO = "https://github.com/LMhdez/zapfast-legacy"
RUST_SOURCE = "https://github.com/rust-lang/rust/tree/0ef1bc386059596dada8fb65b50425aab2ea637a/library"
NOTICE_CATALOG = Path(__file__).resolve().parents[1] / "qualification/preview-notice-sources.json"


def package_id(*parts):
    return "SPDXRef-" + "-".join(re.sub(r"[^A-Za-z0-9.-]", "-", part) for part in parts)


def row(kind, name, version, source, license, *, identity=None, **details):
    parts = (kind, name, version) if identity is None else (kind, name, version, sha(identity.encode())[:12])
    return dict(spdx_id=package_id(*parts), kind=kind, name=name, version=version,
                source=source, license=license, **details)


def linker_objects(link_map):
    objects = {}
    selected = set()
    section = None
    for line in link_map.splitlines():
        if line.startswith("#"):
            if line.endswith(":"):
                section = line
            continue
        if section == "# Object files:":
            match = re.fullmatch(r"\[\s*(\d+)\]\s+(.+)", line)
            if match:
                objects[int(match[1])] = match[2]
        elif section == "# Symbols:":
            match = re.search(r"\[\s*(\d+)\]", line)
            if match:
                selected.add(int(match[1]))
    require(objects and selected and selected <= objects.keys(), "missing linker map object/symbol inventory")
    by_archive = {}
    for index in sorted(selected):
        match = re.fullmatch(r".*/([^/]+\.a)\((.+)\)", objects[index])
        if match:
            by_archive.setdefault(match[1], []).append(match[2])
    require(by_archive.get("engine.a"), "link map has no surviving engine.a members")
    return by_archive


def crate_manifest(path):
    data = tomllib.loads(path.read_text())
    fields = ("name", "version", "license", "license-file", "repository", "homepage")
    package = {key: data["package"][key] for key in fields if key in data["package"]}
    inherited = {key for key, value in package.items() if isinstance(value, dict) and value.get("workspace")}
    for directory in path.parents:
        if not inherited:
            break
        manifest = directory / "Cargo.toml"
        if not manifest.is_file():
            continue
        workspace = tomllib.loads(manifest.read_text()).get("workspace", {}).get("package", {})
        for key in inherited & workspace.keys():
            package[key] = (directory / workspace[key]) if key == "license-file" else workspace[key]
        inherited -= workspace.keys()
    require(not inherited, f"unresolved Cargo workspace package fields: {path.name}, {sorted(inherited)}")
    return package


def source_notices(manifest, package, id):
    directory = manifest.parent
    paths = {path for path in directory.iterdir() if path.is_file()
             and re.match(r"^(LICENSE|LICENCE|COPYING|NOTICE|PATENTS|AUTHORS)(?:[-._].*)?$", path.name, re.I)}
    if package.get("license-file"):
        path = directory / package["license-file"]
        require(path.is_file(), f"declared Rust license file is missing: {id}")
        paths.add(path)
    # Rust build-std manifests live under rust/library/<crate>.
    if manifest.parents[1].name == "library":
        paths.update(path for path in manifest.parents[2].glob("LICENSE-*") if path.is_file())
    texts = {f"{id}/{path.name}": path.read_bytes() for path in sorted(paths)}
    return {path: data for path, data in texts.items() if data.strip()}


def pinned_notices(entries):
    notices = {}
    for entry in entries:
        with urlopen(entry["url"], timeout=20) as response:
            data = response.read(1024 * 1024 + 1)
        require(0 < len(data) <= 1024 * 1024 and sha(data) == entry["sha256"],
                f"pinned notice digest mismatch: {entry['name']}")
        if entry.get("format") == "rust-doc-header":
            data = data.partition(b"\n\n")[0] + b"\n"
            require(data.startswith(b"//!") and b"Mark Adler" in data, "missing crc32c Zlib attribution")
        notices[entry["name"]] = (data, entry["url"], entry["sha256"])
    return notices


def inherited_notices(manifest, package, upstream_root, catalog, cache):
    name, version = package["name"], package["version"]
    if upstream_root and manifest.is_relative_to(upstream_root):
        names = [(upstream_root / "LICENSE", "LICENSE-OXIDEZAP-MIT")]
        if name == "wacore-libsignal":
            names.append((manifest.parent / "src/curve/LICENSE", "LICENSE-CURVE-BSD-3-Clause"))
        if name == "waproto":
            names.append((manifest.parent / "licenses/BUFFA-APACHE-2.0", "LICENSE-BUFFA-APACHE-2.0"))
        records = {}
        for path, label in names:
            data = path.read_bytes()
            source = f"https://github.com/oxidezap/whatsapp-rust/blob/{UPSTREAM}/{path.relative_to(upstream_root)}"
            records[label] = (data, source, sha(data))
        return records
    if "rustlib/src/rust/library/" in manifest.as_posix():
        group = "rust"
    elif name.startswith("rtc-") and version == "0.21.1":
        group = "rtc"
    elif name == "crc32c" and version == "0.6.8":
        group = "crc32c"
    else:
        return {}
    if group not in cache:
        cache[group] = pinned_notices(catalog[group])
    return cache[group]


def cargo_artifacts(log, target_release):
    for line in log.splitlines():
        if not line.startswith("{"):
            continue
        event = json.loads(line)
        if event.get("reason") != "compiler-artifact":
            continue
        paths = [Path(path).resolve() for path in event["filenames"]]
        kinds = event["target"]["kind"]
        target = any(path.is_relative_to(target_release) for path in paths)
        if event["profile"]["test"] or "custom-build" in kinds or "proc-macro" in kinds or not target:
            yield ("host-or-build", event, [])
        else:
            libraries = [path for path in paths if path.suffix in (".rlib", ".a") and path.is_relative_to(target_release)]
            if libraries:
                yield ("target", event, libraries)


def rust_inventory(log, target_release, members, features, upstream_license, upstream_root=None):
    artifacts = list(cargo_artifacts(log, target_release))
    rlib_ids = {
        archive.stem.removeprefix("lib")
        for _, _, libraries in artifacts for archive in libraries if archive.suffix == ".rlib"
    }
    rows = {}
    texts = {}
    support = set()
    covered = set()
    catalog = json.loads(NOTICE_CATALOG.read_text())
    cache = {}
    for scope, event, libraries in artifacts:
        if scope == "host-or-build":
            support.add((event["package_id"], ",".join(event["target"]["kind"])))
            continue
        manifest = Path(event.get("manifest_path") or event["target"]["src_path"])
        if manifest.name != "Cargo.toml":
            manifest = next((p / "Cargo.toml" for p in manifest.parents if (p / "Cargo.toml").is_file()))
        package = crate_manifest(manifest)
        name, version = package["name"], package["version"]
        root = name == "whatsapp-rust" and any(path.suffix == ".a" for path in libraries)
        if root:
            require(set(features) <= set(event["features"]), "whatsapp-rust Cargo build features mismatch")
        source = f"https://github.com/oxidezap/whatsapp-rust/tree/{UPSTREAM}" if root else (
            package.get("repository") or package.get("homepage") or "NOASSERTION"
        )
        if "rustlib/src/rust/library/" in manifest.as_posix():
            source = RUST_SOURCE
        license = cargo_expression(package.get("license"))
        raw_members = set()
        for archive in libraries:
            output = subprocess.check_output(["ar", "t", archive], text=True)
            raw_members.update(output.splitlines())
        archive_ids = {archive.stem.removeprefix("lib") for archive in libraries if archive.suffix == ".rlib"}
        # ThinLTO wraps dependency objects in the root staticlib's filename.
        # Use the exact Cargo rlib identity embedded in that object name.
        lto_members = {member for member in members if archive_ids.intersection(member.split("."))}
        if root:
            # The root staticlib includes dependency objects, not just its own CGUs.
            crate = event["target"]["name"].replace("-", "_")
            raw_members = {
                name for name in raw_members
                if name.startswith((f"{crate}.", f"{crate}-")) and not rlib_ids.intersection(name.split("."))
            }
        matched = sorted((raw_members & members) | lto_members)
        covered.update(matched)
        # Match rlib members where the linker still identifies them. ThinLTO
        # can inline crate code into a different compilation unit.
        key = event["package_id"]
        item = row("rust", name, version, source, license, identity=key, cargo_id=key,
                   cargo_feature_sets=[sorted(event["features"])],
                   declared_license_source=package.get("license"), link_members=matched,
                   linkage="link-map-members" if matched else "target-staticlib-input-unresolved",
                   engine_root=root)
        if root:
            item["upstream_revision"] = UPSTREAM
        notices = source_notices(manifest, package, item["spdx_id"])
        if root:
            notices[f"{item['spdx_id']}/LICENSE"] = upstream_license
        supplements = inherited_notices(manifest, package, upstream_root, catalog, cache)
        for name, (content, _, _) in supplements.items():
            notices[f"{item['spdx_id']}/{name}"] = content
        item["supplemental_notice_sources"] = {
            f"{item['spdx_id']}/{name}": {"url": url, "source_sha256": digest}
            for name, (_, url, digest) in supplements.items()
        }
        item["license_texts"] = {path: sha(data) for path, data in notices.items()}
        item["notice_gap"] = None if notices else "No license text located in the crate source package"
        if key in rows:
            earlier = rows[key]
            merged = set(earlier["link_members"]) | set(item["link_members"])
            feature_sets = sorted({tuple(features) for features in earlier["cargo_feature_sets"] + item["cargo_feature_sets"]})
            evidence = dict(link_members=sorted(merged), cargo_feature_sets=[list(features) for features in feature_sets],
                            linkage="link-map-members" if merged else "target-staticlib-input-unresolved")
            item.update(evidence)
            require(dict(earlier, **evidence) == item, f"ambiguous target crate {key}")
        rows[key] = item
        texts.update(notices)
    require(sum(item["engine_root"] for item in rows.values()) == 1 and covered, "missing Cargo/link-map reconciliation")
    require(len({item["spdx_id"] for item in rows.values()}) == len(rows), "duplicate Cargo SPDX identifier")
    return sorted(rows.values(), key=lambda item: item["spdx_id"]), texts, sorted(support), sorted(members - covered)


def generate(args):
    bundle, out = args.bundle, args.out
    exe = (bundle / "ZapFastPreview").read_bytes()
    target_hash = sha(args.target_spec.read_bytes())
    link_map = args.link_map.read_bytes()
    # ld64 writes raw symbol bytes. Only the map headers, object names and
    # numeric object references are needed for attribution.
    linked = linker_objects(link_map.decode("utf-8", errors="surrogateescape"))
    packages = [
        row("app", "ZapFastPreview", "2.0", REPO, "NOASSERTION"),
        row("donor", "ninegram", DONOR, f"https://github.com/IlyaBOT/ninegram/tree/{DONOR}", "MIT"),
    ]
    archives = {path.name: sha(path.read_bytes()) for path in args.codec_lib.glob("*.a")}
    require(archives.keys() == {name for _, _, files in CODECS.values() for name in files},
            "unexpected or missing built native codec archive")
    require(set(linked) <= {"engine.a", *archives}, "unexpected static archive in Preview link map")
    for name, (version, source, inputs) in CODECS.items():
        package_archives = {archive: dict(sha256=archives[archive], selected_members=linked.get(archive, []))
                            for archive in inputs}
        require(any(record["selected_members"] for record in package_archives.values()),
                f"{name} has no members with surviving linker symbols")
        packages.append(row("codec", name, version, source, "BSD-3-Clause", archives=package_archives))

    upstream_license = (bundle / "whatsapp-rust-LICENSE.txt").read_bytes()
    rust, texts, host, unmapped = rust_inventory(
        args.build_log.read_text(errors="surrogateescape"), args.target_release.resolve(),
        set(linked["engine.a"]), args.features.split(","), upstream_license, args.upstream_root,
    )
    packages.extend(rust)
    snapshot = sha(exe)
    namespace = f"{REPO}/sbom/{args.commit}/{args.run}/{args.profile}/{snapshot}"
    root = packages[0]["spdx_id"]
    document = {
        "spdxVersion": "SPDX-2.3", "dataLicense": "CC0-1.0", "SPDXID": "SPDXRef-DOCUMENT",
        "name": f"ZapFastPreview-armv7-ios-{args.profile}", "documentNamespace": namespace,
        "creationInfo": {
            "created": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
            "creators": ["Tool: zapfast-legacy/scripts/generate-sbom.py"],
        },
        "packages": [
            dict(SPDXID=item["spdx_id"], name=item["name"], versionInfo=item["version"],
                 downloadLocation=item["source"], filesAnalyzed=False,
                 licenseConcluded="NOASSERTION" if item["kind"] == "rust" else item["license"],
                 licenseDeclared=item["license"], copyrightText="NOASSERTION")
            for item in packages
        ],
        "relationships": [
            dict(spdxElementId="SPDXRef-DOCUMENT", relationshipType="DESCRIBES", relatedSpdxElement=root),
            *(dict(spdxElementId=root, relatedSpdxElement=item["spdx_id"],
                   relationshipType="STATIC_LINK" if item["kind"] == "codec" else "DEPENDS_ON",
                   comment=item.get("linkage", "Pinned application source"))
              for item in packages[1:])
        ],
    }
    out.mkdir(parents=True, exist_ok=True)
    (out / SBOM).write_text(json.dumps(document, indent=2) + "\n")
    lines = ["ZapFast Preview Rust third-party notices", f"whatsapp-rust upstream: {UPSTREAM}",
             "See Rust-License-Texts.zip for source notice files and Build-Inventory.json for unresolved attribution.", ""]
    lines.extend(f"{item['spdx_id']} | {item['name']} {item['version']} | {item['license']} | {item['source']}" for item in rust)
    (out / NOTICES).write_text("\n".join(lines) + "\n")
    with zipfile.ZipFile(out / RUST_TEXTS, "w", zipfile.ZIP_DEFLATED) as archive:
        for path, data in sorted(texts.items()):
            archive.writestr(path, data)
    distribution = {name: sha((out / name).read_bytes()) for name in (SBOM, NOTICES, RUST_TEXTS)}
    license_paths = [bundle / "Ninegram-LICENSE.txt", bundle / "whatsapp-rust-LICENSE.txt",
                     *(path for path in (bundle / "Codec-Licenses").rglob("*") if path.is_file())]
    distribution.update({str(path.relative_to(bundle)): sha(path.read_bytes()) for path in license_paths})
    inventory = dict(schema=1, profile=args.profile, commit=args.commit, build=args.run,
                     executable_sha256=snapshot, document_namespace=namespace,
                     cargo_package="whatsapp-rust", cargo_features=args.features.split(","), default_features=False,
                     target=args.target_spec.stem, target_spec_sha256=target_hash, link_map_sha256=sha(link_map),
                     engine_sha256=sha(args.engine.read_bytes()), codec_build_archives=archives,
                     packages=packages, host_or_build_units=host, unmapped_engine_members=unmapped,
                     distribution_sha256=distribution)
    (out / INVENTORY).write_text(json.dumps(inventory, indent=2) + "\n")
    return inventory


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("bundle", "out", "build-log", "target-spec", "target-release", "link-map", "codec-lib", "engine"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    for name in ("commit", "run", "features"):
        parser.add_argument(f"--{name}", required=True)
    parser.add_argument("--upstream-root", type=Path, required=True)
    parser.add_argument("--profile", choices=("normal", "ssh"), required=True)
    inventory = generate(parser.parse_args())
    print(f"PASS: generated SBOM and distribution inventory ({len(inventory['packages'])} packages)")


if __name__ == "__main__":
    main()
