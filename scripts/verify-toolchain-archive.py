#!/usr/bin/env python3
"""Fail-closed verifier for the pinned iOS ARMv7 cross-toolchain archive (ZFL-A01-004)."""
import argparse
import hashlib
from pathlib import Path
import sys

PINNED_URL = "https://github.com/L1ghtmann/llvm-project/releases/download/test-210562a/iOSToolchain-x86_64.tar.xz"
PINNED_SHA256 = "a72a7a577e2fbe2838b6b5e9c72034fa7d114af96f0e1d4b016f18730ce4056e"
PINNED_SIZE_BYTES = 86163280


def verify_toolchain_archive(
    archive_path: Path,
    expected_sha256: str = PINNED_SHA256,
    expected_size: int = PINNED_SIZE_BYTES,
) -> tuple[int, str]:
    p = Path(archive_path)
    if not p.is_file() or p.is_symlink():
        raise ValueError(f"Invalid toolchain archive path: {p}")
    actual_size = p.stat().st_size
    if actual_size != expected_size:
        raise ValueError(
            f"Toolchain archive size mismatch: expected {expected_size} bytes, got {actual_size}"
        )
    h = hashlib.sha256()
    with p.open("rb") as f:
        while True:
            chunk = f.read(1024 * 1024)
            if not chunk:
                break
            h.update(chunk)
    actual_sha256 = h.hexdigest()
    if actual_sha256 != expected_sha256.lower():
        raise ValueError(
            f"Toolchain archive SHA-256 mismatch: expected {expected_sha256}, got {actual_sha256}"
        )
    return actual_size, actual_sha256


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path, help="Path to toolchain.tar.xz")
    parser.add_argument("--sha256", default=PINNED_SHA256)
    parser.add_argument("--size", type=int, default=PINNED_SIZE_BYTES)
    args = parser.parse_args(argv)
    try:
        size, digest = verify_toolchain_archive(args.archive, args.sha256, args.size)
    except (OSError, ValueError) as exc:
        print(f"FAIL: {exc}", file=sys.stderr)
        return 1
    print(f"PASS: verified toolchain archive size={size} sha256={digest}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
