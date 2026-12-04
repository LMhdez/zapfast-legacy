#!/usr/bin/env bash
# Run as the ordinary user on the intended Linux/WSL AGY workstation, not Pi.
# Diagnostic only; creates a new private checkout and state directory; no remote writes.
set -euo pipefail
umask 077
export PYTHONDONTWRITEBYTECODE=1
repo=LMhdez/zapfast-legacy
pin=a9bebaf24d575fce8bab5429dceeb19de6f9084e
printf 'UTC=%s\n' "$(date -u +%FT%TZ)"
uname -sm
if [ "$(uname -s)" != Linux ]; then
  echo 'BLOCKED: host regression requires Linux (native or WSL).' >&2
  exit 1
fi
printf '\n=== Tool inventory ===\n'
missing=0
for tool in agy gh git python3 cc bash curl rustup cargo make ffmpeg ffprobe tar sha256sum pkg-config; do
  if command -v "$tool" >/dev/null; then
    printf '%s=present\n' "$tool"
  else
    printf '%s=MISSING\n' "$tool"
    missing=1
  fi
done
if [ "$missing" != 0 ]; then
  echo 'BLOCKED: missing local prerequisites; no automatic installation.' >&2
  exit 1
fi
printf '\n=== Antigravity ===\n'
agy --version
agy models
printf '\n=== Local resource inventory ===\n'
free -m
df -h "$HOME"
printf '\n=== GitHub authenticated permissions (no token) ===\n'
gh api "repos/$repo" --jq '{private,archived,permissions:{pull:.permissions.pull,push:.permissions.push}}'
gh api "repos/$repo" --jq '.permissions.push == true' | grep -qx true
gh api "repos/$repo/actions/runs/47307243577" --jq '{id,head_sha,status,conclusion}'
gh api "repos/$repo/actions/runs/47287429691/artifacts" --jq '.artifacts[] | select(.id==15818163691) | {id,expired,expires_at,digest}'
printf '\n=== Isolated checkout and state ===\n'
root="$(mktemp -d "$HOME/agy-zapfast-g53-XXXXXXXX")"
mkdir -m 700 "$root/state"
git clone --no-checkout "https://github.com/$repo.git" "$root/repo"
cd "$root/repo"
git checkout --detach "$pin"
test "$(git rev-parse HEAD)" = "$pin"
test -z "$(git status --porcelain --untracked-files=all)"
python3 -B agy/validate_readiness.py
python3 -B agy/validate_backlog.py
python3 -B scripts/host-regression.py fast
test -z "$(git status --porcelain --untracked-files=all)"
printf '\nG53_PREFLIGHT_CHECKOUT=%s\nG53_PRIVATE_STATE=%s\n' "$PWD" "$root/state"
printf '%s\n' 'Host preflight finished. This is not GO. Open agy here without a task prompt, inspect /model, /usage, /config, /permissions, then exit. Do not start implementation.'
