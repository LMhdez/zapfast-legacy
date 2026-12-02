#!/usr/bin/env bash
# One operator checkpoint. No account login, automatic app launch, or real send.
set -euo pipefail
REPO=LMhdez/zapfast-legacy
RUN=46922049516
DEVICE_REF=a45d55a3b705e90737fc55a215e09b98b59c22ae
BATCH_REF=9c6ff85643b4abc2153487dc2cc38115d62f2b5c
MODE="${1:-}"
if [[ "$MODE" != "--prepare" && "$MODE" != "--report" ]]; then
  printf 'Usage: %s --prepare|--report -- [SSH arguments] root@device\n' "$0" >&2
  exit 2
fi
shift
[[ "${1:-}" == "--" ]] || { echo "Missing SSH separator --" >&2; exit 2; }
shift
(( $# > 0 )) || { echo "Missing SSH arguments" >&2; exit 2; }
SSH_ARGS=("$@")
umask 077
WORK=$(mktemp -d)
trap 'rm -f -- "$WORK/device-canary.py" "$WORK/batch-canary.py"; rmdir -- "$WORK"' EXIT
get_script() {
  local name="$1" ref="$2" blob="$3"
  gh api "repos/$REPO/contents/scripts/$name?ref=$ref" --jq .content |
    base64 -d > "$WORK/$name"
  python3 -E - "$WORK/$name" "$blob" <<'PY'
import hashlib, pathlib, sys
data=pathlib.Path(sys.argv[1]).read_bytes()
actual=hashlib.sha1(b"blob "+str(len(data)).encode()+b"\0"+data).hexdigest()
if actual != sys.argv[2]:
    raise SystemExit("Pinned script blob mismatch")
PY
}
get_script batch-canary.py "$BATCH_REF" e61b38fdafbd26c1bb984b2d2db95b4dcc218504
if [[ "$MODE" == "--report" ]]; then
  python3 -E "$WORK/batch-canary.py" --report -- "${SSH_ARGS[@]}"
  exit
fi
gh run watch "$RUN" --repo "$REPO" --exit-status
get_script device-canary.py "$DEVICE_REF" 222c0bf5beeb11a34132d9ecbc9a6693eb1bd8b2
# Device canary creates its own isolated synthetic directories and runs core
# regressions, P1.5 crash/recovery and P3.1 ABI. No pairing or app modification.
python3 -E "$WORK/device-canary.py" p3-abi "$RUN" -- "${SSH_ARGS[@]}"
# Batch runner verifies both IPAs before any installation and refuses to replace
# a different existing build. A retry is safe for exact byte-identical installs.
python3 -E "$WORK/batch-canary.py" --install -- "${SSH_ARGS[@]}"
printf '\nOffline preparation completed. No WhatsApp account was used.\n'
