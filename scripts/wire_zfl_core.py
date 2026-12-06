#!/usr/bin/env python3
"""Wire native/core (zfl_core) cleanly into an upstream whatsapp-rust checkout offline."""
import argparse
import pathlib
import shutil
import sys


ZFL_CORE_LOCK_STANZA = '''
[[package]]
name = "zfl_core"
version = "0.1.0"
dependencies = [
 "ring",
 "serde",
 "serde_json",
 "unicode-segmentation",
 "url",
]
'''


def main() -> int:
    parser = argparse.ArgumentParser(description="Wire zfl_core into whatsapp-rust checkout")
    parser.add_argument("--core", required=True, help="Path to native/core directory")
    parser.add_argument("--upstream", required=True, help="Path to upstream whatsapp-rust directory")
    args = parser.parse_args()

    core_src = pathlib.Path(args.core).resolve()
    upstream = pathlib.Path(args.upstream).resolve()
    assert (core_src / "Cargo.toml").is_file(), f"Missing {core_src / 'Cargo.toml'}"
    assert (upstream / "Cargo.toml").is_file(), f"Missing {upstream / 'Cargo.toml'}"
    assert (upstream / "Cargo.lock").is_file(), f"Missing {upstream / 'Cargo.lock'}"

    dest_core = upstream / "zfl_core"
    if dest_core.exists():
        shutil.rmtree(dest_core)
    dest_core.mkdir(parents=True, exist_ok=True)
    shutil.copy2(core_src / "Cargo.toml", dest_core / "Cargo.toml")
    if (core_src / "LICENSE").is_file():
        shutil.copy2(core_src / "LICENSE", dest_core / "LICENSE")
    shutil.copytree(core_src / "src", dest_core / "src")

    # Inherit workspace lints inside whatsapp-rust without affecting standalone native/core builds.
    core_toml = dest_core / "Cargo.toml"
    core_toml_txt = core_toml.read_text()
    if "[lints]" not in core_toml_txt:
        core_toml_txt += "\n[lints]\nworkspace = true\n"
        core_toml.write_text(core_toml_txt)

    root_toml = upstream / "Cargo.toml"
    toml_txt = root_toml.read_text()
    if '"zfl_core"' not in toml_txt:
        assert '[workspace]\nmembers = [\n    ".",\n' in toml_txt, "Unexpected [workspace] members block"
        toml_txt = toml_txt.replace(
            '[workspace]\nmembers = [\n    ".",\n',
            '[workspace]\nmembers = [\n    ".",\n    "zfl_core",\n',
            1,
        )
    if 'zfl_core = { path = "zfl_core" }' not in toml_txt:
        anchor = '[dependencies]\n'
        assert toml_txt.count(anchor) == 1, "Expected unique [dependencies] section"
        add_block = (
            '[dependencies]\n'
            'zfl_core = { path = "zfl_core" }\n'
            'rustls = { version = "0.23", default-features = false, features = ["ring"] }\n'
            'url = "=2.5.9"\n'
            'webpki-roots = "1.0.10"\n'
        )
        toml_txt = toml_txt.replace(anchor, add_block, 1)
    toml_txt = toml_txt.replace(
        'tokio = { workspace = true, features = ["rt", "sync", "time"], optional = true }',
        'tokio = { workspace = true, features = ["rt", "sync", "time", "net"], optional = true }',
        1,
    )
    root_toml.write_text(toml_txt)

    lock_path = upstream / "Cargo.lock"
    lock_txt = lock_path.read_text()
    marker = 'name = "whatsapp-rust"\nversion = "0.8.0"\ndependencies = [\n'
    pos = lock_txt.find(marker)
    assert pos != -1, "whatsapp-rust dependencies stanza not found in Cargo.lock"
    end_pos = lock_txt.find("]\n", pos)
    assert end_pos != -1
    block = lock_txt[pos + len(marker) : end_pos]
    entries = [line.strip().rstrip(",").strip('"') for line in block.strip().splitlines() if line.strip()]
    for pkg in ("rustls", "url", "webpki-roots", "zfl_core"):
        if pkg not in entries:
            entries.append(pkg)
    entries = sorted(set(entries))
    new_block = "".join(f' "{e}",\n' for e in entries)
    lock_txt = lock_txt[: pos + len(marker)] + new_block + lock_txt[end_pos:]
    if 'name = "zfl_core"\n' not in lock_txt:
        lock_txt = lock_txt.rstrip() + "\n" + ZFL_CORE_LOCK_STANZA
    lock_path.write_text(lock_txt)
    print(f"Wired zfl_core cleanly into {upstream}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
