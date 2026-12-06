"""Build the real POSIX test ABI after CI has fetched the pinned dependencies."""
import os
from pathlib import Path
import shutil
import subprocess


def build_core(core, scratch, *, unit_tests=False):
    cargo = shutil.which("cargo")
    cc = shutil.which("clang") or shutil.which("cc")
    if not cargo or not cc:
        raise RuntimeError("pinned Rust 1.100.0 and a C compiler are required")
    target = Path(os.environ.get("CARGO_TARGET_DIR", scratch / "target")).resolve()
    env = dict(os.environ, CARGO_TARGET_DIR=str(target))
    if unit_tests:
        subprocess.run([cargo, "+1.100.0", "test", "--offline", "--locked"], cwd=core, env=env, check=True)
    subprocess.run([cargo, "+1.100.0", "build", "--offline", "--locked", "--release"],
                   cwd=core, env=env, check=True)
    return cc, target / "release" / "libzfl_core.a"
