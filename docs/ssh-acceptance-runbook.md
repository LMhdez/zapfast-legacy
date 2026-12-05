# Physical SSH Acceptance & Nonce-Safe Rollback Runbook (iPad 2, ARMv7, iOS 9.3.5)

This runbook governs physical `T26` device acceptance on the jailbroken iPad 2 (`ARMv7`, `iOS 9.3.5`, `512 MB RAM`). No device operations run during CI; every step below executes only on the operator's trusted host against an exact qualified Git commit and only under explicit owner authorization.

## 1. Exact Artifact Selection & Pre-Verified Rollback Staging

1. Pin exact offline-qualified commit `CANDIDATE_SHA` from `fix/agy-audit-01` (or the qualified release commit under review; never resolve floating branch tips at install time).
2. Download and hash-verify ALL three packages into a `0700` local directory (`umask 077`, outside git worktrees and shared temp paths) **before** touching the device:
   - `candidate-normal/ZapFastPreview.ipa` — extracted from `zapfast-p43-evidence` (`ZFL_SSH_QUALIFICATION=0`, normal build) on exact `CANDIDATE_SHA`.
   - `candidate-ssh-probe/ZapFastPreview.ipa` — extracted from `zapfast-p43-ssh-qualification-evidence` (`workflow_dispatch` with `ssh_qualification=true`, `ZFL_SSH_QUALIFICATION=1`) on the SAME exact `CANDIDATE_SHA`.
   - `rollback-compatible.ipa` — previously physical-accepted compatible normal IPA whose archive schema, anchor version (`ZFLANC4\0`), Keychain policy, and nonce monotonicity are verified compatible with on-device data **BEFORE** candidate install.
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

## 2. Exact On-Device Container, Bundle, and Keychain Map

Both `candidate-normal.ipa` and `candidate-ssh-probe.ipa` share the same `CFBundleIdentifier` and Keychain access group (`ZFLArchiveKeyQuery`). Resolve `BUNDLE_DIR` and `DATA_DIR` dynamically on-device inside the remote shell (never rely on hardcoded UUIDs or host-side placeholders):

- **App bundle (`BUNDLE_DIR`)**: `/var/containers/Bundle/Application/<BUNDLE_UUID>/ZapFastPreview.app` resolved dynamically via `CFBundleIdentifier` from `Info.plist`.
- **Sandbox data container (`DATA_DIR`)**: `/var/mobile/Containers/Data/Application/<DATA_UUID>` resolved dynamically via active application container mapping for that `CFBundleIdentifier`:
  - `Documents/zfl-preview-report.plist` — aggregate session/startup RSS telemetry (`startup_rss_bytes`, `launch_pid`, counters).
  - `Documents/zfl-ssh-qualification-request.plist` — one-shot cold-start probe request (`mode="status"`), consumed and unlinked on read (`ZFL_SSH_QUALIFICATION=1` only).
  - `Documents/zfl-ssh-qualification-response.plist` — `0600` status response published atomically via `link()` (`ZFLSSHQualificationStatus`).
  - `Documents/.zfl-ssh-nonces/` — monotonic nonce replay ledger directory (`0700`).
  - `Library/Application Support/ZapFastSession/` (`0700`, `NSFileProtectionCompleteUntilFirstUserAuthentication`, **`NSURLIsExcludedFromBackupKey = @YES`**) — holds `zfl-session.sqlite`; **excluded from conventional iTunes/iCloud backups**.
  - `Library/Application Support/ZapFastArchiveV1/` (`0700`) — holds `archive-id` (32-byte random ID, `0600`) and `archive.sqlite` (**NOT** under `Documents/`).
  - `Library/Application Support/.zfl-archive-anchor-v3/anchor-v4-<hex8>.bin` — sibling authenticated anchor derived from `store_root = db.parent().parent()` (`Library/Application Support/`).
- **Keychain master key**: stored under `kSecAttrAccessibleWhenUnlockedThisDeviceOnly` keyed by the 32-byte `archive-id`. Never export, log, or upload master key material; record only a separate boolean/status check confirming Keychain item availability/accessibility on-device. Never claim Keychain master-key or live Signal/session nonce state restoration from a file backup.

## 3. Pinned SSH Host Key, Quiescence, and Fail-Closed Sidecar Checks

1. Verify SSH host key against a pinned `known_hosts` file (strict host-key verification required; disabling host-key checks is forbidden):
   ```bash
   set -euo pipefail
   ssh -o BatchMode=yes -o StrictHostKeyChecking=yes -o UserKnownHostsFile="$PINNED_KNOWN_HOSTS" "root@${IPAD_HOST}" 'uname -a'
   ```
2. Terminate the running app on device and confirm complete process quiescence before inspecting containers or snapshots:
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
3. Dynamically resolve `BUNDLE_DIR` and `DATA_DIR` **inside the remote shell** by `CFBundleIdentifier` (never transfer host-local shell variables unvalidated or fall back on error), confirm absolute canonical paths, ownership (`mobile`), and quiescence, and check for SQLite sidecars **without masking `find` exit codes inside `if ... | grep`**:
   ```sh
   # POSIX /bin/sh compatible remote sidecar guard (capture find status directly; fail closed on any error or match)
   zfl_check_no_sidecars() {
     target_dir="$1"
     [ -n "$target_dir" ] || { echo "ABORT: empty target_dir" >&2; return 1; }
     case "$target_dir" in
       /*) ;;
       *) echo "ABORT: non-absolute target_dir: $target_dir" >&2; return 1 ;;
     esac
     if [ ! -d "$target_dir" ] || [ ! -r "$target_dir" ] || [ ! -x "$target_dir" ]; then
       echo "ABORT: inaccessible container directory: $target_dir" >&2
       return 1
     fi
     matches="$(find "$target_dir" \( \
       -name "archive.sqlite-journal" -o -name "archive.sqlite-wal" -o -name "archive.sqlite-shm" -o \
       -name "zfl-session.sqlite-journal" -o -name "zfl-session.sqlite-wal" -o -name "zfl-session.sqlite-shm" \
     \) -print)" || {
       rc=$?
       echo "ABORT: find failed with rc=$rc on $target_dir" >&2
       return 1
     }
     if [ -n "$matches" ]; then
       echo "ABORT: active SQLite sidecar(s) detected:" >&2
       printf '%s\n' "$matches" >&2
       return 1
     fi
   }
   ```
4. Execute `zfl_check_no_sidecars "$DATA_DIR"` immediately **before** AND immediately **after** snapshotting into a private host `0700` directory (`PRETEST_BACKUP_DIR`, separate from `POSTTEST_BACKUP_DIR`), together with a manifest recording `BUNDLE_DIR`, `DATA_DIR` UUID, owner/mode of every file, and SHA-256 digests of ciphertext `archive.sqlite`, `archive-id`, `.zfl-archive-anchor-v3/anchor-v4-*.bin`, and separate Keychain availability status (never key material). Validate read-only archive recovery (`zfl_personal_archive_open(..., create=2)`) on a synthetic/isolated host copy (`scripts/preview-recovery-package.py`) before trusting any backup procedure.
5. Never commit real user databases, anchor files, logs, or transcripts to GitHub or copy real user archives into host test fixtures.

## 4. Isolated SSH Status Probe (`ZFL_SSH_QUALIFICATION=1` Build ONLY)

`ZFLSSHQualificationStatus(0)` polls up to 5.0s (`ZFLSSHDeadline`) while inactive, and the moment `applicationState == UIApplicationStateActive` it calls `ZFLSSHFinish()` **before** performing a single non-blocking read of `Documents/zfl-ssh-qualification-request.plist`. Any request written after launch becomes active will **not** be read by that process.

- **Disposable Sandbox Gate**: **NEVER uninstall a personal installation to obtain an empty container**, and **NEVER invent a new `CFBundleIdentifier` or Keychain access group without separate evaluation and explicit owner approval**. Run the SSH probe ONLY on a **proven disposable sandbox/device** (pre-verified zero personal `ZapFastArchiveV1`, `ZapFastSession`, and Keychain archive entries). If no proven disposable sandbox/device exists, stop and mark Q3 SSH probe **`BLOCKED`**.

1. Confirm app quiescence (`! pgrep -x ZapFastPreview`), resolve `$DATA_DIR` inside the disposable sandbox, verify clean empty session/archive/response state, and query the device clock (`DEVICE_EPOCH=$(ssh ... 'date +%s')`).
2. Generate the private `0600` request locally via `scripts/p7-ssh-status.py` (never craft requests ad-hoc):
   ```bash
   python3 -B scripts/p7-ssh-status.py prepare \
     --device-epoch "$DEVICE_EPOCH" \
     --out "$WORK_DIR/zfl-ssh-qualification-request.plist"
   ```
3. Install `candidate-ssh-probe.ipa` (`ZFL_SSH_QUALIFICATION=1`), dynamically discover `$DATA_DIR`, and **BEFORE cold-launching the app** atomically stage the request file into `$DATA_DIR/Documents/.zfl-ssh-req.tmp`, set `chown mobile:mobile` and `chmod 0600`, and `mv` to `$DATA_DIR/Documents/zfl-ssh-qualification-request.plist`.
4. Cold-launch the app in foreground under explicit owner authorization; capture exact launch start timestamp (`LAUNCH_START`), live process PID (`LAUNCH_PID`), and installed executable SHA-256.
5. Within the 5s startup window, fetch `$DATA_DIR/Documents/zfl-ssh-qualification-response.plist` (`0600`) to the host `0700` directory and validate strict request/response correlation using `scripts/p7-ssh-status.py`:
   ```bash
   python3 -B scripts/p7-ssh-status.py verify \
     --request "$WORK_DIR/zfl-ssh-qualification-request.plist" \
     --response "$WORK_DIR/zfl-ssh-qualification-response.plist" \
     --launch-pid "$LAUNCH_PID" \
     --launch-start "$LAUNCH_START" \
     --device-epoch "$VERIFY_EPOCH"
   ```
6. Record startup/RSS telemetry separately from `Documents/zfl-preview-report.plist` (status response does not include RSS). On timeout, mismatch, or non-zero `verify` exit, fail closed, preserve all captured files/logs for diagnosis, and do **not** retry automatically or expand `mode="status"` to authenticated commands.
7. Negative verification matrix (verified offline in host suite and required before physical acceptance): reject late/post-active requests, expired (`>60s`), replay nonces, mismatched `launch_pid`, mismatched `build`, non-foreground launch, non-empty session/engine, and verify `candidate-normal.ipa` (`ZFL_SSH_QUALIFICATION=0`) leaves request untouched without emitting a response.
8. Before owner-authorized normal acceptance (`T26`), prefer an **in-place update without uninstall** (`appinst` with `candidate-normal.ipa` on verified compatible schema/key/nonce state, only after explicit owner authorization) and re-discover `BUNDLE_DIR` and `DATA_DIR` dynamically.

## 5. Safe Rollback & Post-Restore Nonce Safety Policy

- **NEVER** uninstall a personal container/data store automatically, and **NEVER** copy or overlay old `Library/Application Support/ZapFastArchiveV1/` (`archive.sqlite`, `archive-id`) and `.zfl-archive-anchor-v3/anchor-v4-*.bin` files back into a live writable container to resume writing under old `(master, archive_id)` keys. Resuming `mode=0` writes over restored state violates strictly monotonic epoch/counter guarantees and risks catastrophic 96-bit AES-GCM nonce reuse.
- **No Implicit Data Downgrade**: Downgrading application binaries (`rollback-compatible.ipa`) does **not** roll back on-disk schema, anchor generation, or nonce state. Only install `rollback-compatible.ipa` in-place after confirming forward/backward schema, Keychain, and anchor compatibility; if `appinst` fails or schema/key/nonce policies are incompatible, **leave all existing archive/session files intact untouched**, perform **no automatic deletion or overlay**, and report **`RECOVERY_BLOCKED`**.
- **Inspecting Preserved History After Rollback or Recovery (`stage_recovery_copy` / `promote_recovery_copy`)**:
  - Promoted archives (`ZFLANC4\0` with `ANCHOR_FLAG_RESTORED_READONLY`) and historical pre-test snapshots MUST be opened strictly **read-only (`mode=2`)** (`zfl_personal_archive_open(..., create=2)`).
  - Resuming writable personal history requires initializing a fresh archive (`mode=1`) under freshly rotated `(master, archive_id)` keys (`ZFLANC4\0` epoch bump / key rotation).
  - Un-anchored archives (legacy pre-hardening or missing `.zfl-archive-anchor-v3`) MUST NEVER be re-adopted as writable under the same `(master, archive_id)` key (eliminating RFC 8439 nonce-reuse ambiguity). Ordinary `mode=0` fails closed with `-2`, while Objective-C (`openPersonalArchiveReadOnly:` / `ZFLPersonalOpen` read-only fallback) opens them strictly in `mode=2` read-only (`archiveReadOnly == YES`) so existing history remains readable/exportable without ever generating new nonces; new writes require fresh key rotation (`mode=1` with a new random `archive_id`/master key).
