# Operator SSH Installation & Physical Acceptance Runbook (T26)

> Target Device: iPad 2 (`iPad2,4`, ARMv7, 512 MB RAM, iOS `9.3.5`).
> Offline CI verifies compilation, ARMv7 Mach-O linkage, XML/DER entitlements, codec licenses, host contracts, and host fault injection. Physical iPad T02/T23/T24/T26 metrics and live server interoperability require operator execution using the exact commands below.

## 1. Prerequisites & Artifact Resolution (No Placeholders)

Set the exact qualified branch and commit SHA produced by CI, then resolve and download both artifacts cleanly via `gh`:

```bash
export REPO="LMhdez/zapfast-legacy"
export BRANCH="implementation/agy-final-offline"
export HEAD_SHA="$(git ls-remote "https://github.com/$REPO.git" "refs/heads/$BRANCH" | awk '{print $1}')"
export STAGE_DIR="$HOME/zfl-t26-stage-${HEAD_SHA:0:8}"
mkdir -p -m 0700 "$STAGE_DIR"

# Resolve exact run IDs on $HEAD_SHA (must match conclusion=success)
export RUN_NORMAL="$(gh run list -R "$REPO" --commit "$HEAD_SHA" --workflow zapfast-p43.yml --event push --json databaseId,conclusion --jq '.[] | select(.conclusion=="success") | .databaseId' | head -n1)"
export RUN_SSH="$(gh run list -R "$REPO" --commit "$HEAD_SHA" --workflow zapfast-p43.yml --event workflow_dispatch --json databaseId,conclusion --jq '.[] | select(.conclusion=="success") | .databaseId' | head -n1)"

export ART_NORMAL="$(gh api "repos/$REPO/actions/runs/$RUN_NORMAL/artifacts" --jq '.artifacts[] | select(.name=="zapfast-p43-evidence" and .expired==false) | .id')"
export ART_SSH="$(gh api "repos/$REPO/actions/runs/$RUN_SSH/artifacts" --jq '.artifacts[] | select(.name=="zapfast-p43-ssh-qualification-evidence" and .expired==false) | .id')"

gh api "repos/$REPO/actions/artifacts/$ART_NORMAL" > "$STAGE_DIR/normal-meta.json"
gh api "repos/$REPO/actions/artifacts/$ART_SSH" > "$STAGE_DIR/ssh-meta.json"
gh api "repos/$REPO/actions/artifacts/$ART_NORMAL/zip" > "$STAGE_DIR/normal-evidence.zip"
gh api "repos/$REPO/actions/artifacts/$ART_SSH/zip" > "$STAGE_DIR/ssh-evidence.zip"

export SHA_NORMAL_ZIP="$(sha256sum "$STAGE_DIR/normal-evidence.zip" | awk '{print $1}')"
export SHA_SSH_ZIP="$(sha256sum "$STAGE_DIR/ssh-evidence.zip" | awk '{print $1}')"

python3 -B agy/verify-rehearsal-package.py \
  "$STAGE_DIR/normal-evidence.zip" "$STAGE_DIR/normal-meta.json" \
  "$ART_NORMAL" "$SHA_NORMAL_ZIP" "$HEAD_SHA" "$RUN_NORMAL" "$BRANCH" 0

python3 -B agy/verify-rehearsal-package.py \
  "$STAGE_DIR/ssh-evidence.zip" "$STAGE_DIR/ssh-meta.json" \
  "$ART_SSH" "$SHA_SSH_ZIP" "$HEAD_SHA" "$RUN_SSH" "$BRANCH" 1

unzip -p "$STAGE_DIR/normal-evidence.zip" ZapFastPreview.ipa > "$STAGE_DIR/normal.ipa"
unzip -p "$STAGE_DIR/ssh-evidence.zip" ZapFastPreview.ipa > "$STAGE_DIR/ssh.ipa"
```

## 2. Pre-Install Device Inventory, Container Backup & Rollback Capture

Set `IPAD_SSH` to your iPad SSH target (e.g., `root@192.168.1.50`):

```bash
export IPAD_SSH="root@ipad2.local"

# 1. Verify exact hardware/OS and confirm no active ZapFastPreview process
ssh "$IPAD_SSH" 'sysctl -n hw.machine && sw_vers -productVersion 2>/dev/null || plutil -key ProductVersion /System/Library/CoreServices/SystemVersion.plist'
ssh "$IPAD_SSH" 'ps ax -o pid,user,stat,comm | grep -F ZapFastPreview || echo "STOPPED"'

# 2. Locate bundle and data containers + capture currently installed binary SHA-256
export BUNDLE_DIR="$(ssh "$IPAD_SSH" 'for d in /var/containers/Bundle/Application/*/ZapFastPreview.app /var/mobile/Containers/Bundle/Application/*/ZapFastPreview.app; do [ -d "$d" ] && dirname "$d" && break; done')"
export DATA_DIR="$(ssh "$IPAD_SSH" 'for p in /var/mobile/Containers/Data/Application/*/.com.apple.mobile_container_manager.metadata.plist; do grep -q com.lmhdez.zapfast-legacy.preview "$p" && dirname "$p" && break; done')"
ssh "$IPAD_SSH" "sha256sum '$BUNDLE_DIR/ZapFastPreview.app/ZapFastPreview'" | tee "$STAGE_DIR/pre-install-binary.sha256"

# 3. Preserve full pre-install data container tarball + prior bundle binary before installing
mkdir -p -m 0700 "$STAGE_DIR/pre-install-backup"
ssh "$IPAD_SSH" "tar -C '$DATA_DIR' -cf - Documents Library" > "$STAGE_DIR/pre-install-backup/data-container.tar"
scp "$IPAD_SSH:$BUNDLE_DIR/ZapFastPreview.app/ZapFastPreview" "$STAGE_DIR/pre-install-backup/ZapFastPreview.prior.bin"
ls -lh "$STAGE_DIR/pre-install-backup/"
```

## 3. Staged Install (SSH Qualification IPA First, Normal IPA After Acceptance)

1. Stage and install the SSH qualification IPA (`ZFL_SSH_QUALIFICATION=1`, exposed via `native/ui/ZFLSSHQualification.h`):

```bash
scp "$STAGE_DIR/ssh.ipa" "$IPAD_SSH:/tmp/zfl-ssh-candidate.ipa"
ssh "$IPAD_SSH" 'appinst /tmp/zfl-ssh-candidate.ipa && rm -f /tmp/zfl-ssh-candidate.ipa'
ssh "$IPAD_SSH" 'NEW_APP=$(for d in /var/containers/Bundle/Application/*/ZapFastPreview.app; do [ -d "$d" ] && echo "$d" && break; done); sha256sum "$NEW_APP/ZapFastPreview"'
```

2. Perform cold-start launch and capture baseline telemetry:

```bash
export REQUEST_NONCE="$(python3 -c 'import secrets; print(secrets.token_hex(16))')"
python3 - "$STAGE_DIR/ssh-request.plist" "$REQUEST_NONCE" <<'PY'
import plistlib, sys, time
with open(sys.argv[1], "wb") as f:
    plistlib.dump({"schema": 1, "mode": "status", "nonce": sys.argv[2], "issued_at": time.time()}, f)
PY
scp "$STAGE_DIR/ssh-request.plist" "$IPAD_SSH:$DATA_DIR/Documents/zfl-ssh-qualification-request.plist"
ssh "$IPAD_SSH" "chmod 0600 '$DATA_DIR/Documents/zfl-ssh-qualification-request.plist' && chown mobile:mobile '$DATA_DIR/Documents/zfl-ssh-qualification-request.plist'"
# Launch ZapFast Preview on device, wait 5s, read response + RSS plist:
ssh "$IPAD_SSH" "plutil '$DATA_DIR/Documents/zfl-ssh-qualification-response.plist' '$DATA_DIR/Documents/zfl-preview-report.plist'"
```

## 4. Physical Acceptance Matrix (T02–T26, H01–H05)

Execute interactively on the iPad and verify corresponding container outputs:

- **T02 / Runtime Permissions & Auth (T03)**: Trigger QR/phone pairing in Preview Controls; confirm iOS Camera/Microphone/Photo permission prompts grant cleanly; verify permissions on session & archive dirs (`0700` dir, `0600` DB & sibling `.zfl-archive-anchor-v3/anchor-v4-*.bin`):
  ```bash
  ssh "$IPAD_SSH" "ls -la '$DATA_DIR/Documents/ZapFastArchiveV1' '$DATA_DIR/Documents/.zfl-archive-anchor-v3'"
  ```
- **T04 / H01–H03 Archive Integrity, Writer Exclusion & Safe Restore Rehearsal**:
  1. Append 20+ messages (text + media ref) across self, 1:1, and group chats; close app cleanly.
  2. Snapshot archive + anchor safely on Pi/workstation before rehearsal:
     ```bash
     ssh "$IPAD_SSH" "tar -C '$DATA_DIR/Documents' -cf - ZapFastArchiveV1 .zfl-archive-anchor-v3" > "$STAGE_DIR/live-archive-backup.tar"
     ```
  3. **Safe Restore Rehearsal (Host/Isolated Copy First)**: Unpack `live-archive-backup.tar` into isolated staging dir on operator host (`chmod 0700`) and verify read-only backup open (`mode=2` refuses appends while paging old messages) BEFORE touching device files.
  4. Verify on device relaunch that prior saved dialogs/messages load cleanly via `PersonalArchiveInner`, and confirm `.zfl-archive-anchor-v3/archive.v3.lock` never blocks restart after graceful stop or forced `kill -9`.
- **T05–T22 / Messaging, Groups, Media, PTT, Stickers, Search & Export**: Verify peer DM text, group admin/subject/members, reply/quote, react, edit/revoke, poll vote, HD/SD image, PDF export, voice PTT waveform & Opus playback, WebP static/animated stickers, batch multi-file send, per-dialog drafts, locked-chat exclusion from local search/export, and foreground network reconnect.
- **T23 / VoIP Voice & H.264 Video**:
  1. Outgoing & incoming voice call: confirm label order `Dialing…`/`Incoming call…` → `Connecting…` (`st == 3`) → `Connected` (`st == 4`); confirm audio does not start early at `Connecting…`.
  2. 1:1 & group video call: verify decoded remote video renders, orientation rotation, front/rear camera toggle, mute toggle, speaker/receiver routing, PLI keyframe recovery, hangup, and 3+ rapid consecutive calls without crash/UAF.
- **T24 / Physical A5 Memory & CPU Capture**: Record `ZFLDemoRSS()` before call, active connected, and active video call plus device sustained CPU% and FPS directly from `Documents/zfl-preview-report.plist` and Xcode/on-device `top`/`vmmap`.
- **H04 Decision**: Record explicit owner disposition in post-acceptance summary whether Option A (single-device `flock` + `ProductionAnchor` default per `docs/adr/0008-multi-device-coordination-h04.md`) is accepted (`no external coordinator`).

## 5. Rollback Procedure & Final Normal Build Swap

If any physical acceptance check fails:

```bash
# 1. Stop Preview process and restore known-good prior/rollback IPA + container backup
ssh "$IPAD_SSH" 'killall -TERM ZapFastPreview 2>/dev/null || true'
ssh "$IPAD_SSH" "tar -C '$DATA_DIR' -xf -" < "$STAGE_DIR/pre-install-backup/data-container.tar"
# Re-install your saved known-good rollback IPA (e.g., CI89 or prior accepted stage):
scp "$HOME/zfl-known-good-rollback.ipa" "$IPAD_SSH:/tmp/zfl-rollback.ipa"
ssh "$IPAD_SSH" 'appinst /tmp/zfl-rollback.ipa && rm -f /tmp/zfl-rollback.ipa'
ssh "$IPAD_SSH" "sha256sum '$BUNDLE_DIR/ZapFastPreview.app/ZapFastPreview'"
diff -u "$STAGE_DIR/pre-install-binary.sha256" <(ssh "$IPAD_SSH" "sha256sum '$BUNDLE_DIR/ZapFastPreview.app/ZapFastPreview'")
```

Once SSH acceptance passes completely, replace the SSH lab IPA with the clean **Normal Preview IPA** (`$STAGE_DIR/normal.ipa`, `ZFL_SSH_QUALIFICATION=0`):

```bash
ssh "$IPAD_SSH" 'killall -TERM ZapFastPreview 2>/dev/null || true'
scp "$STAGE_DIR/normal.ipa" "$IPAD_SSH:/tmp/zfl-normal.ipa"
ssh "$IPAD_SSH" 'appinst /tmp/zfl-normal.ipa && rm -f /tmp/zfl-normal.ipa'
```
