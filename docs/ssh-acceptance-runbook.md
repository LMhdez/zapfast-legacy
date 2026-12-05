# Physical SSH Acceptance & Nonce-Safe Rollback Runbook (iPad 2, ARMv7, iOS 9.3.5)

This runbook governs physical `T26` device acceptance on the jailbroken iPad 2 (`ARMv7`, `iOS 9.3.5`, `512 MB RAM`). No device operations run during CI; every step below executes only on the operator's trusted host against an exact qualified Git commit.

## 1. Exact Artifact Selection & Pre-Verified Rollback Staging

1. Pin exact offline-qualified commit `CANDIDATE_SHA` from `fix/agy-audit-01` (or the qualified release commit under review; never resolve floating branch tips at install time).
2. Download and hash-verify ALL three packages into a `0700` local directory (`umask 077`, outside git worktrees and shared temp paths) **before** touching the device:
   - `candidate-normal/ZapFastPreview.ipa` — extracted from `zapfast-p43-evidence` (`ZFL_SSH_QUALIFICATION=0`, normal build) on exact `CANDIDATE_SHA`.
   - `candidate-ssh-probe/ZapFastPreview.ipa` — extracted from `zapfast-p43-ssh-qualification-evidence` (`workflow_dispatch` with `ssh_qualification=true`, `ZFL_SSH_QUALIFICATION=1`) on the SAME exact `CANDIDATE_SHA`.
   - `rollback-compatible.ipa` — previously physical-accepted compatible normal IPA (pre-verified signature, bundle ID, and SHA-256 BEFORE candidate install so emergency rollback never depends on post-failure network downloads).
3. Verify both candidate CI artifact ZIPs locally with all 8 required arguments (`archive metadata artifact_id digest head run branch mode`) before deployment (abort immediately on any non-zero exit code):
   ```bash
   set -euo pipefail
   python3 -B agy/verify-rehearsal-package.py \
     "$WORK_DIR/normal.zip" "$WORK_DIR/normal-meta.json" \
     "$NORMAL_ARTIFACT_ID" "$NORMAL_ARTIFACT_DIGEST" \
     "$CANDIDATE_SHA" "$NORMAL_RUN_ID" "$CANDIDATE_BRANCH" 0

   python3 -B agy/verify-rehearsal-package.py \
     "$WORK_DIR/ssh.zip" "$WORK_DIR/ssh-meta.json" \
     "$SSH_ARTIFACT_ID" "$SSH_ARTIFACT_DIGEST" \
     "$CANDIDATE_SHA" "$SSH_RUN_ID" "$CANDIDATE_BRANCH" 1
   ```

## 2. Pinned SSH Host Key & Quiescence Checks

1. Verify SSH host key against a pinned `known_hosts` file (strict host-key verification required; disabling host-key checks is forbidden):
   ```bash
   set -euo pipefail
   ssh -o BatchMode=yes -o StrictHostKeyChecking=yes -o UserKnownHostsFile="$PINNED_KNOWN_HOSTS" "root@${IPAD_HOST}" 'uname -a'
   ```
2. Terminate the running app on device and confirm complete process quiescence before inspecting containers or snapshots (do not ignore non-zero SSH failures):
   ```bash
   set -euo pipefail
   ssh -o BatchMode=yes -o StrictHostKeyChecking=yes -o UserKnownHostsFile="$PINNED_KNOWN_HOSTS" "root@${IPAD_HOST}" '
     set -eu
     if pgrep -x ZapFastPreview >/dev/null 2>&1; then
       killall -TERM ZapFastPreview
       sleep 2
     fi
     ! pgrep -x ZapFastPreview >/dev/null 2>&1
   '
   ```
3. Dynamically discover the active app bundle and sandbox data container on device (never reuse cached container UUIDs across installations):
   ```bash
   BUNDLE_DIR="..." # resolved dynamically via Info.plist CFBundleIdentifier
   DATA_DIR="..."   # resolved dynamically from current Mobile/Containers/Data/Application/*/
   ```
4. Verify **zero SQLite sidecar files** remain anywhere inside the archive or session directories before snapshot or archive operations (fail closed on any sidecar or SSH error):
   ```bash
   set -euo pipefail
   ssh -o BatchMode=yes -o StrictHostKeyChecking=yes -o UserKnownHostsFile="$PINNED_KNOWN_HOSTS" "root@${IPAD_HOST}" '
     set -eu
     for pat in "archive.sqlite-journal" "archive.sqlite-wal" "archive.sqlite-shm" "zfl-session.sqlite-journal" "zfl-session.sqlite-wal" "zfl-session.sqlite-shm"; do
       if find "$DATA_DIR" -name "$pat" | grep -q .; then
         echo "ABORT: active SQLite sidecar detected: $pat" >&2
         exit 1
       fi
     done
   '
   ```
5. Preserve pre-test archive & anchor state in a local `0700` host directory (`PRETEST_BACKUP_DIR`) separate from any post-test qualification captures (`POSTTEST_BACKUP_DIR`). Never commit real user databases, anchor files, logs, or transcripts to GitHub or copy real user archives into host test fixtures.

## 3. Isolated SSH Status Probe (`ZFL_SSH_QUALIFICATION=1` Build ONLY)

Enforce all preconditions of `ZFLSSHQualification.h` (`zfl_ssh_can_observe(foreground, engine, session, consumed)`):

1. Install `candidate-ssh-probe.ipa` into a **clean** container with:
   - App brought to active foreground (`foreground == true`)
   - **No** active WhatsApp engine started (`engine == false`)
   - **No** linked/existing session (`session == false`)
   - **No** prior `zfl-ssh-qualification-response.plist` (`consumed == false`)
2. Discover the newly installed `DATA_DIR`, write `zfl-ssh-qualification-request.plist` atomically (`mode="status"`, 32-hex nonce, timestamp `0 <= age <= 60s`), wait for `0600` `zfl-ssh-qualification-response.plist` (created via non-existing `link(temp, out)`), record probe status & memory headroom, and immediately uninstall `candidate-ssh-probe.ipa`.
3. Install `candidate-normal.ipa` (`ZFL_SSH_QUALIFICATION=0`) and re-discover the updated `BUNDLE_DIR` / `DATA_DIR` dynamically before user session acceptance (`T26`).

## 4. Safe Rollback & Post-Restore Nonce Safety Policy

- **NEVER** copy or overlay old `Documents/` (`ZapFastArchiveV1/archive.sqlite`) and `Library/` (`.zfl-archive-anchor-v3`) files back into a live writable container to resume writing under old `(master, archive_id)` keys. Restoring old DB+anchor state and resuming `mode=0` writes violates strictly monotonic epoch/counter guarantees and risks catastrophic 96-bit AES-GCM nonce reuse.
- **Software Rollback to Prior IPA**: Uninstall the candidate build and install pre-verified `rollback-compatible.ipa` into a clean container cleanly without overlaying stale DB+anchor files back to writable `mode=0`.
- **Inspecting Preserved History After Rollback or Recovery (`stage_recovery_copy` / `promote_recovery_copy`)**:
  - Promoted archives (`ZFLANC4\0` with `ANCHOR_FLAG_RESTORED_READONLY`) and historical pre-test snapshots MUST be opened strictly **read-only (`mode=2`)** (`zfl_personal_archive_open(..., create=2)`).
  - Resuming writable personal history requires initializing a fresh archive (`mode=1`) under freshly rotated `(master, archive_id)` keys (`ZFLANC4\0` epoch bump / key rotation).
  - Un-anchored archives (legacy pre-hardening or missing `.zfl-archive-anchor-v3`) MUST NEVER be re-adopted as writable under the same `(master, archive_id)` key (eliminating RFC 8439 nonce-reuse ambiguity). Ordinary `mode=0` fails closed with `-2`, while Objective-C (`openPersonalArchiveReadOnly:` / `ZFLPersonalOpen` read-only fallback) opens them strictly in `mode=2` read-only (`archiveReadOnly == YES`) so existing history remains readable/exportable without ever generating new nonces; new writes require fresh key rotation (`mode=1` with a new random `archive_id`/master key).
