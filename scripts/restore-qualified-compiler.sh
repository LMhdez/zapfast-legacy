#!/usr/bin/env bash
set -euo pipefail
# Exact verified copy; no selection by latest name or fallback to unqualified compiler.
test "$#" = 1
: "${GITHUB_REPOSITORY:?}" "${GH_TOKEN:?}"
source_dir="$(cd "$(dirname "$0")" && pwd)"
dest="$(cd "$1" && pwd)"
scratch="$(mktemp -d)"
trap 'rm -rf -- "$scratch"' EXIT
gh api "repos/$GITHUB_REPOSITORY/actions/runs/47287429691" > "$scratch/run.json"
gh api "repos/$GITHUB_REPOSITORY/actions/artifacts/15818163691" > "$scratch/artifact.json"
gh api "repos/$GITHUB_REPOSITORY/actions/artifacts/15818163691/zip" > "$scratch/preserved.zip"
python3 "$source_dir/restore-qualified-compiler.py" "$scratch/preserved.zip" "$dest" --run-json "$scratch/run.json" --artifact-json "$scratch/artifact.json"
(cd "$dest"; sha256sum -c out/compiler-artifacts.sha256)
