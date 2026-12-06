#!/usr/bin/env python3
"""Cumulative host checks. Fast is offline; global fetches pinned build inputs."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
BASELINE = "54aff28e0df428d7c4518a3c36244f10dd5db307"
UPSTREAM = "c0d5bac823da23e23d0b749de947241fb5e67000"
REQUIRED = (
    "test-archive-sql.py", "test-batch-teardown.py",
    "test-p68-host-contract.py", "test-p68-recovery-host.py",
    "test-p68-recovery-policy.py", "test-p69-media-canary.py",
    "test-p69-media-package.py", "test-p69-stage.py",
)
CURRENT_REQUIRED = REQUIRED + (
    "test-p7-lifecycle.py",
    "test-p7-notifications.py",
    "test-p7-ssh-qualification.py",
    "test-p7-ssh-status.py",
    "test-p7-ssh-launch-backups.py",
    "test-p7-security-packaging.py",
    "test-t24-synthetic-benchmark.py",
    "test-ui-residual-contracts.py",
    "test-voip-p0-contracts.py",
)
PARITY_REQUIRED = {"test-demo-tour-249.py", "test-zfl-core-and-kit.py"}
WORKFLOW = ".github/workflows/zapfast-p69-identity.yml"
NAMES = (
    "Prepare exact existing archive adapter and identity tests",
    "Exercise read-only identity authentication and non-destructive failure",
    "Exercise every existing offline adapter contract on Linux",
    "Pinned upstream offline crypto and streaming regressions",
    "Build exact pinned codec libraries and decode real synthetic samples",
)
HEADER = "#!/usr/bin/env bash\nset -euo pipefail\n"
INSTALL_FFMPEG = "if ! command -v ffmpeg; then sudo apt-get update -qq; sudo apt-get install -y --no-install-recommends ffmpeg; fi"
CHECK_FFMPEG = "command -v ffmpeg >/dev/null\ncommand -v ffprobe >/dev/null"

def require(ok, message):
    if not ok:
        raise RuntimeError(message)

def run(argv, cwd, env=None):
    print("=== " + " ".join(map(str, argv)) + " ===", flush=True)
    subprocess.run([str(x) for x in argv], cwd=cwd, env=env, check=True)

def revision(source):
    return subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=source, text=True).strip()

def inventory(source, baseline=False):
    if baseline:
        require(revision(source) == BASELINE, "historical audit requires exact baseline")
        for args in (["git", "diff", "--quiet"], ["git", "diff", "--cached", "--quiet"]):
            run(args, source)
    paths = sorted((source / "scripts").glob("test-*.py"))
    require(all(p.is_file() and not p.is_symlink() for p in paths), "invalid test path")
    expected = set(REQUIRED) - {"test-p69-media-package.py"} if baseline else set(CURRENT_REQUIRED)
    if not baseline and (source / "native/core/Cargo.lock").is_file():
        expected.update(PARITY_REQUIRED)
    missing = expected - {p.name for p in paths}
    require(not missing, "missing required tests: " + ", ".join(sorted(missing)))
    return paths

def syntax_paths(source, baseline=False):
    directory = source / "scripts"
    names = {directory / x for x in ("batch-canary.py", "display-sleep.py", "ui-launch-retry.py")}
    patterns = ("*p68*.py", "preview-recovery-*.py", "*p69*.py")
    if not baseline:
        patterns += ("*p7*.py",)
    for pattern in patterns:
        matches = list(directory.glob(pattern))
        require(matches, "missing syntax inventory: " + pattern)
        names.update(matches)
    require(all(p.is_file() and not p.is_symlink() for p in names), "invalid syntax path")
    return sorted(names)

def fast(source, baseline=False):
    require(sys.platform.startswith("linux"), "Linux host required (portable C policy test)")
    for tool in ("git", "bash", os.environ.get("CC", "cc")):
        require(shutil.which(tool), "missing prerequisite: " + tool)
    tests = inventory(source, baseline)
    print("HOST INVENTORY: " + ", ".join(p.name for p in tests), flush=True)
    with tempfile.TemporaryDirectory(prefix="zfl-host-fast-") as temp:
        env = dict(os.environ, PYTHONPYCACHEPREFIX=str(Path(temp) / "pycache"),
                   CARGO_TARGET_DIR=str(Path(temp) / "cargo-target"))
        run([sys.executable, "-m", "py_compile", *syntax_paths(source, baseline)], source, env)
        run(["bash", "-n", "scripts/checkpoint-batch.sh"], source, env)
        for test in tests:
            run([sys.executable, test], source, env)
        if not baseline:
            run([sys.executable, "-B", "agy/qualify_residual.py"], source, env)
            if (source / "native/core/Cargo.lock").is_file():
                run([sys.executable, "-B", "-m", "unittest",
                     "test_ci_global.GlobalCI.test_parity_requires_exact_steps_and_executed_behavior"], source / "agy", env)
    print(f"PASS: {'historical baseline audit' if baseline else 'current fast host'} ({len(tests)} scripts)", flush=True)

def block(text, name):
    lines = text.splitlines()
    marker = "      - name: " + name
    require(lines.count(marker) == 1, "workflow step missing/ambiguous: " + name)
    i = lines.index(marker) + 1
    while i < len(lines) and lines[i] != "        run: |":
        require(not lines[i].startswith("      - "), "missing run block: " + name)
        i += 1
    require(i < len(lines), "missing run block: " + name)
    j = i + 1
    while j < len(lines) and (lines[j].startswith("          ") or not lines[j]):
        j += 1
    return "\n".join(x[10:] if x.startswith("          ") else x for x in lines[i+1:j]).rstrip() + "\n"

def equivalent_scripts(source):
    """Fail closed while old workflow remains the canonical coverage reference."""
    text = (source / WORKFLOW).read_text()
    bodies = [block(text, name) for name in NAMES]
    require(bodies[4].count(INSTALL_FFMPEG) == 1, "codec prerequisite changed")
    return {
        "identity.sh": HEADER + bodies[0] + "(\ncd upstream\n" + bodies[1] + ")\n" + bodies[2],
        "upstream-media.sh": HEADER + bodies[3],
        "codecs.sh": HEADER + bodies[4].replace(INSTALL_FFMPEG, CHECK_FFMPEG),
    }

def verify_equivalence(source):
    for name, body in equivalent_scripts(source).items():
        actual = ROOT / "scripts" / "host-checks" / name
        require(actual.read_text() == body, "host check differs from existing workflow: " + name)
    print("PASS: exact existing workflow command bodies (ffmpeg preinstalled)", flush=True)

def global_host(source):
    for tool in ("rustup", "cargo", "ffmpeg", "ffprobe", "make", "curl", "tar", "sha256sum", "pkg-config"):
        require(shutil.which(tool), "missing global prerequisite (install separately): " + tool)
    verify_equivalence(source)
    fast(source)
    with tempfile.TemporaryDirectory(prefix="zfl-host-global-") as temp:
        root = Path(temp)
        work = root / "candidate"
        work.mkdir()
        for directory in ("native", "scripts"):
            shutil.copytree(source / directory, work / directory, ignore=shutil.ignore_patterns("__pycache__", "*.pyc"))
        upstream = work / "upstream"
        upstream.mkdir()
        run(["git", "init", "-q"], upstream)
        run(["git", "fetch", "--depth=1", "https://github.com/oxidezap/whatsapp-rust.git", UPSTREAM], upstream)
        run(["git", "checkout", "--detach", "FETCH_HEAD"], upstream)
        require(revision(upstream) == UPSTREAM, "upstream revision mismatch")
        pristine = root / "pristine"
        run(["git", "worktree", "add", "--detach", pristine, UPSTREAM], upstream)
        require(revision(pristine) == UPSTREAM, "pristine revision mismatch")
        run(["rustup", "toolchain", "install", "1.100.0", "--profile", "minimal"], work)
        checks = ROOT / "scripts" / "host-checks"
        env = dict(os.environ, RUNNER_TEMP=str(root / "codec-temp"), CARGO_BUILD_JOBS="2")
        Path(env["RUNNER_TEMP"]).mkdir()
        run(["bash", checks / "identity.sh"], work, env)
        run(["bash", checks / "upstream-media.sh"], pristine, env)
        run(["bash", checks / "codecs.sh"], work, env)
    print("PASS: global host (fast + identity + all native contracts + upstream crypto/stream + codecs)", flush=True)

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("fast", "global", "inventory", "verify-equivalence"))
    parser.add_argument("--source", type=Path, default=ROOT)
    parser.add_argument("--historical-baseline", action="store_true", help="audit exact historical baseline only; not qualification")
    args = parser.parse_args()
    source = args.source.resolve()
    try:
        require(not args.historical_baseline or args.mode in ("fast", "inventory"), "historical audit cannot qualify global host")
        if args.mode == "inventory":
            print("\n".join(p.name for p in inventory(source, args.historical_baseline)))
        elif args.mode == "verify-equivalence":
            verify_equivalence(source)
        elif args.mode == "fast":
            fast(source, args.historical_baseline)
        else:
            global_host(source)
        return 0
    except (RuntimeError, OSError, subprocess.CalledProcessError) as exc:
        print("FAIL: host regression: " + str(exc), file=sys.stderr, flush=True)
        return 1

if __name__ == "__main__":
    raise SystemExit(main())
