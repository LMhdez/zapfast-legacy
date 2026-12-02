#!/usr/bin/env bash
# One operator checkpoint. No account login, automatic app launch, or real send.
set -euo pipefail
REPO=LMhdez/zapfast-legacy
RUN=46922955147
DEVICE_REF=c026c4147ed28b2052b29d2d41c58c78275783d8
BATCH_REF=52e07e39161419364cac81dde9ca4c1f652bacb4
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
get_script batch-canary.py "$BATCH_REF" 2d4315aea88084c16350e9e90b06b0d47dbf0cd3
if [[ "$MODE" == "--report" ]]; then
  python3 -E "$WORK/batch-canary.py" --report -- "${SSH_ARGS[@]}"
  exit
fi
gh run watch "$RUN" --repo "$REPO" --exit-status
get_script device-canary.py "$DEVICE_REF" 762a85d3c8f67bc532629f869844e484e9ef4005
# Device canary creates its own isolated synthetic directories and runs core
# regressions, P1.5 crash/recovery, P3.1 ABI and P6.1 inline media contract. No pairing or app modification.
python3 -E "$WORK/device-canary.py" p3-abi "$RUN" -- "${SSH_ARGS[@]}"
# Batch runner verifies both IPAs before any installation and refuses to replace
# a different existing build. A retry is safe for exact byte-identical installs.
python3 -E "$WORK/batch-canary.py" --install -- "${SSH_ARGS[@]}"
printf '\nOffline preparation completed. No WhatsApp account was used.\n'
