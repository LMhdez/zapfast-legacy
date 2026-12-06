#!/usr/bin/env python3
"""
Deterministic end-to-end specification regeneration entrypoint for LMhdez/zapfast-legacy.

Rebuilds all 21 canonical JSON deliverables, 4 Markdown specifications,
4-repo module-level coverage matrix, and 21 JSON Draft 2020-12 schemas
from committed source inputs and extracted upstream/downstream inventories,
then runs schema + traceability + unit reconciliation validation.
"""

import argparse
import pathlib
import subprocess
import sys

REPO = pathlib.Path(__file__).resolve().parent.parent.parent


def run_step(rel_script: str, extra_args=()):
    cmd = [sys.executable, "-B", str(REPO / rel_script), *extra_args]
    print(f"==> Running: {' '.join(cmd)}")
    subprocess.run(cmd, cwd=str(REPO), check=True)


def main():
    parser = argparse.ArgumentParser(description="Rebuild ZapFast Legacy canonical spec & validate.")
    parser.add_argument(
        "--capture-screenshots",
        action="store_true",
        help="Also attempt headless Desktop reference PNG capture (requires compiled binary + Xvfb).",
    )
    parser.add_argument(
        "--skip-validate",
        action="store_true",
        help="Skip running validate_spec.py and test-spec-reconciliation.py after generation.",
    )
    args = parser.parse_args()

    run_step("scripts/spec/build_canonical_spec.py")
    run_step("scripts/spec/build_module_coverage.py")
    run_step("scripts/spec/build_engineering_superiority.py")
    run_step("scripts/spec/build_visual_deliverables.py")
    run_step("scripts/spec/generate_schemas.py")
    if args.capture_screenshots:
        run_step("scripts/spec/capture_desktop_screenshots.py")
    run_step("scripts/generate_spec_docs.py")

    if not args.skip_validate:
        run_step("scripts/validate_spec.py")
        run_step("scripts/test-spec-reconciliation.py", ("-v",))

    print("ALL SPEC GENERATION & VERIFICATION STEPS SUCCEEDED.")


if __name__ == "__main__":
    main()
