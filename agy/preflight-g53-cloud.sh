#!/usr/bin/env bash
# G5.3: read-only repository diagnostic inside the Google-managed Remote Agent.
# Run from the attached, clean repository, not a local machine or Raspberry Pi.
# No install, remote writes, device access, credential export, or task journal.
set -euo pipefail
umask 077
export PYTHONDONTWRITEBYTECODE=1
pin=63028affda10732238565b6113abb9047ba661c3
repo=LMhdez/zapfast-legacy
printf 'UTC=%s\n' "$(date -u +%FT%TZ)"
uname -sm
test "$(uname -s)" = Linux || { echo "BLOCKED: Linux host regression required"; exit 1; }
cd "$(git rev-parse --show-toplevel)"
test -z "$(git status --porcelain --untracked-files=all)" || { echo "BLOCKED: dirty attached checkout"; exit 1; }
printf 'HEAD=%s\n' "$(git rev-parse HEAD)"
git cat-file -e "$pin^{commit}" || { echo "BLOCKED: exact prep commit missing; fetch prep/agy-oneshot with approved read access"; exit 1; }
git merge-base --is-ancestor "$pin" HEAD || { echo "BLOCKED: wrong checkout; select prep/agy-oneshot, do not reset"; exit 1; }
printf '\n=== Tool inventory ===\n'
missing=0
for tool in git python3 cc bash curl rustup cargo make ffmpeg ffprobe tar sha256sum pkg-config; do
  if command -v "$tool" >/dev/null; then printf '%s=present\n' "$tool"
  else printf '%s=MISSING\n' "$tool"; missing=1; fi
done
# agy is a client UI, not a required executable inside the managed guest.
if command -v agy >/dev/null; then agy --version || true; else echo "agy=not installed in guest (expected possible)"; fi
printf '\n=== Read-only GitHub access ===\n'
if command -v gh >/dev/null; then
  gh api "repos/$repo" --jq '{private,archived,permissions:{pull:.permissions.pull,push:.permissions.push}}' || echo 'GitHub API permissions not verified'
  gh api "repos/$repo/actions/runs/47307243577" --jq '{id,head_sha,status,conclusion}' || echo 'CI read not verified'
  gh api "repos/$repo/actions/artifacts/15818163691" --jq '{id,expired,expires_at,digest}' || echo 'Compiler metadata not verified'
else
  echo 'gh=MISSING; check actual authenticated GitHub integration/API equivalent before GO'
fi
# Do not print origin URLs or git config (possible embedded credentials).
git ls-remote --exit-code origin refs/heads/prep/agy-oneshot
printf '\n=== Resource inventory ===\n'
if command -v free >/dev/null; then free -m; fi
df -h .
printf '\n=== External private state storage probe ===\n'
root="$(git rev-parse --show-toplevel)"
parent="$(dirname "$root")"
if d="$(mktemp -d "$parent/.agy-g53-state-probe-XXXXXXXX")"; then
  if printf '%s\n' 'G53_SYNTHETIC_PROBE' > "$d/probe" && grep -qx G53_SYNTHETIC_PROBE "$d/probe"; then
    echo 'PASS: external state write/read probe'
  else
    echo 'BLOCKED: state read/write failed'
  fi
  rm -f -- "$d/probe"
  rmdir -- "$d"
else
  echo 'BLOCKED: external state directory unavailable; do not broaden permissions automatically'
fi
printf '\n=== Fast regression ===\n'
if [ "$missing" != 0 ]; then
  echo 'BLOCKED: missing guest tools; report exact prerequisites, no automatic installs'
  exit 1
fi
python3 -B agy/validate_readiness.py
python3 -B agy/validate_backlog.py
python3 -B scripts/host-regression.py fast
test -z "$(git status --porcelain --untracked-files=all)"
echo 'G53_CLOUD_DIAGNOSTIC_COMPLETE (not GO; no product acceptance)'
