#!/usr/bin/env bash
# One operator checkpoint. Explicit --headless launches only offline test candidates; no account login or real send.
set -euo pipefail
REPO=LMhdez/zapfast-legacy
RUN=46925013790
DEVICE_REF=f7dd47995479b4485376c5832003800868615e93
BATCH_REF=5c954b99da1c5cc2e5edc62bfd8b24edeec4a63b
MODE="${1:-}"
if [[ "$MODE" != "--prepare" && "$MODE" != "--report" && "$MODE" != "--headless" ]]; then
  printf 'Usage: %s --prepare|--headless|--report -- [SSH arguments] root@device\n' "$0" >&2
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
get_script batch-canary.py "$BATCH_REF" 100b66626c204ac015dd8ebed3ad3ee5a0a82e43
if [[ "$MODE" == "--report" ]]; then
  python3 -E "$WORK/batch-canary.py" --report -- "${SSH_ARGS[@]}"
  exit
fi
gh run watch "$RUN" --repo "$REPO" --exit-status
get_script device-canary.py "$DEVICE_REF" 3f8ba94bd7907ec174e907014f4b9060c5b0341b
# Device canary creates its own isolated synthetic directories and runs core
# regressions, P1.5 crash/recovery, P3.1 ABI and P6.1 inline media contract. No pairing or app modification.
python3 -E "$WORK/device-canary.py" p3-abi "$RUN" -- "${SSH_ARGS[@]}"
# Batch runner verifies both IPAs before any installation and refuses to replace
# a different existing build. A retry is safe for exact byte-identical installs.
if [[ "$MODE" == "--headless" ]]; then
  python3 -E "$WORK/batch-canary.py" --headless -- "${SSH_ARGS[@]}"
else
  python3 -E "$WORK/batch-canary.py" --install -- "${SSH_ARGS[@]}"
fi
printf '\nOffline preparation completed. No WhatsApp account was used.\n'
