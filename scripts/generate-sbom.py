#!/usr/bin/env python3
"""Generate SPDX 2.3 SBOM and third-party license notices for ARMv7 target dependencies (ZFL-A01-003)."""
import argparse
import datetime
import json
from pathlib import Path
import re
import subprocess
import sys


def safe_spdx_id(raw: str) -> str:
    return "SPDXRef-" + re.sub(r"[^A-Za-z0-9.-]", "-", raw)


def generate_sbom_and_notices(
    metadata: dict,
    out_sbom: Path,
    out_notices: Path,
    upstream_rev: str = "c0d5bac823da23e23d0b749de947241fb5e67000",
    donor_rev: str = "336fe613098e4cba5f14de50a2d422b3ce1f8f5e",
) -> dict:
    packages_by_id = {pkg["id"]: pkg for pkg in metadata.get("packages", [])}
    resolve_nodes = metadata.get("resolve", {}).get("nodes", [])
    resolved_ids = [n["id"] for n in resolve_nodes] if resolve_nodes else list(packages_by_id.keys())

    spdx_packages = [
        {
            "SPDXID": "SPDXRef-Root-ZapFastPreview",
            "name": "ZapFastPreview",
            "versionInfo": "2.0",
            "downloadLocation": "https://github.com/LMhdez/zapfast-legacy",
            "filesAnalyzed": False,
            "licenseConcluded": "NOASSERTION",
            "licenseDeclared": "NOASSERTION",
            "supplier": "Organization: ZapFast Legacy",
        },
        {
            "SPDXID": "SPDXRef-Donor-Ninegram",
            "name": "ninegram",
            "versionInfo": donor_rev,
            "downloadLocation": f"https://github.com/IlyaBOT/ninegram/tree/{donor_rev}",
            "filesAnalyzed": False,
            "licenseConcluded": "MIT",
            "licenseDeclared": "MIT",
            "copyrightText": "Ninegram contributors (MIT License)",
        },
        {
            "SPDXID": "SPDXRef-Upstream-whatsapp-rust",
            "name": "whatsapp-rust",
            "versionInfo": upstream_rev,
            "downloadLocation": f"https://github.com/oxidezap/whatsapp-rust/tree/{upstream_rev}",
            "filesAnalyzed": False,
            "licenseConcluded": "MIT",
            "licenseDeclared": "MIT",
        },
    ]

    for codec_name, codec_lic in (
        ("libopus", "BSD-3-Clause"),
        ("opusfile", "BSD-3-Clause"),
        ("libogg", "BSD-3-Clause"),
        ("libwebp", "BSD-3-Clause"),
        ("libvpx", "BSD-3-Clause"),
    ):
        spdx_packages.append(
            {
                "SPDXID": safe_spdx_id(f"codec-{codec_name}"),
                "name": codec_name,
                "versionInfo": "pinned-static-armv7",
                "downloadLocation": "NOASSERTION",
                "filesAnalyzed": False,
                "licenseConcluded": codec_lic,
                "licenseDeclared": codec_lic,
            }
        )

    notice_rows = []
    seen_crate_keys = set()
    for pid in resolved_ids:
        pkg = packages_by_id.get(pid)
        if not pkg:
            continue
        name = pkg["name"]
        version = pkg["version"]
        key = (name, version)
        if key in seen_crate_keys:
            continue
        seen_crate_keys.add(key)
        lic = pkg.get("license") or "NOASSERTION"
        repo = pkg.get("repository") or pkg.get("homepage") or "NOASSERTION"
        authors = ", ".join(pkg.get("authors") or [])
        spdx_packages.append(
            {
                "SPDXID": safe_spdx_id(f"crate-{name}-{version}"),
                "name": name,
                "versionInfo": version,
                "downloadLocation": repo if repo != "NOASSERTION" else "NOASSERTION",
                "filesAnalyzed": False,
                "licenseConcluded": lic,
                "licenseDeclared": lic,
            }
        )
        notice_rows.append((name, version, lic, repo, authors))

    notice_rows.sort()
    relationships = [
        {
            "spdxElementId": "SPDXRef-DOCUMENT",
            "relationshipType": "DESCRIBES",
            "relatedSpdxElement": "SPDXRef-Root-ZapFastPreview",
        }
    ]
    for pkg in spdx_packages[1:]:
        relationships.append(
            {
                "spdxElementId": "SPDXRef-Root-ZapFastPreview",
                "relationshipType": "DEPENDS_ON",
                "relatedSpdxElement": pkg["SPDXID"],
            }
        )

    sbom = {
        "spdxVersion": "SPDX-2.3",
        "dataLicense": "CC0-1.0",
        "SPDXID": "SPDXRef-DOCUMENT",
        "name": "ZapFastPreview-armv7-ios",
        "documentNamespace": f"https://github.com/LMhdez/zapfast-legacy/sbom/{upstream_rev}",
        "creationInfo": {
            "created": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
            "creators": ["Tool: zapfast-legacy/scripts/generate-sbom.py"],
        },
        "packages": spdx_packages,
        "relationships": relationships,
    }

    out_sbom.parent.mkdir(parents=True, exist_ok=True)
    out_notices.parent.mkdir(parents=True, exist_ok=True)
    out_sbom.write_text(json.dumps(sbom, indent=2) + "\n")

    lines = [
        "ZapFast Legacy — Third-Party Software Notices (Target: armv7-apple-ios)",
        f"Upstream engine: oxidezap/whatsapp-rust @ {upstream_rev} (MIT)",
        f"UI donor base: IlyaBOT/ninegram @ {donor_rev} (MIT)",
        "Bundled static codecs: libopus, opusfile, libogg, libwebp, libvpx (BSD-3-Clause)",
        "",
        f"Resolved Rust Crates ({len(notice_rows)}):",
    ]
    for name, version, lic, repo, authors in notice_rows:
        detail = f"- {name} {version} | License: {lic}"
        if repo and repo != "NOASSERTION":
            detail += f" | Source: {repo}"
        if authors:
            detail += f" | Authors: {authors}"
        lines.append(detail)
    out_notices.write_text("\n".join(lines) + "\n")
    return sbom


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest-path", type=Path)
    parser.add_argument("--metadata-json", type=Path)
    parser.add_argument("--out-sbom", type=Path, required=True)
    parser.add_argument("--out-notices", type=Path, required=True)
    parser.add_argument("--upstream-rev", default="c0d5bac823da23e23d0b749de947241fb5e67000")
    parser.add_argument("--donor-rev", default="336fe613098e4cba5f14de50a2d422b3ce1f8f5e")
    parser.add_argument("--filter-platform", default="armv7s-apple-ios")
    args = parser.parse_args(argv)

    if args.metadata_json:
        meta = json.loads(args.metadata_json.read_text())
    elif args.manifest_path:
        raw = subprocess.check_output(
            [
                "cargo",
                "metadata",
                "--manifest-path",
                str(args.manifest_path),
                "--format-version",
                "1",
                "--filter-platform",
                args.filter_platform,
                "--locked",
            ],
            text=True,
        )
        meta = json.loads(raw)
    else:
        print("FAIL: either --manifest-path or --metadata-json is required", file=sys.stderr)
        return 1

    sbom = generate_sbom_and_notices(
        meta,
        args.out_sbom,
        args.out_notices,
        upstream_rev=args.upstream_rev,
        donor_rev=args.donor_rev,
    )
    print(f"PASS: generated SBOM ({len(sbom['packages'])} packages) and notices")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
