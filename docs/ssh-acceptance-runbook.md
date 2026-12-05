# Operator SSH Installation & Physical Acceptance Runbook (T26)

> Target Device: iPad 2 (A5, ARMv7, 512 MB RAM, iOS 9.3.5).
> Offline CI verification covers compilation, linking, entitlements, host contracts, and fault injection; physical device T26 metrics and live server interoperability require operator execution.

## 1. Distinct CI Artifacts

Two separate ARMv7 IPA builds are produced from the exact qualified commit:

1. **Normal Preview IPA** (`ZFL_SSH_QUALIFICATION=0`, triggered on push to `implementation/agy-final-offline`)
   - Contains **no** `ZFL_SSH_QUALIFICATION_STATUS_V1` marker or `zfl-ssh-qualification-request.plist` handler.
   - Intended for daily personal use once acceptance passes.
2. **SSH Qualification IPA** (`ZFL_SSH_QUALIFICATION=1`, triggered via `workflow_dispatch` with `ssh_qualification=true`)
   - Exposes the isolated cold-start read-only SSH qualification path ([ZFLSSHQualification.h](file:///home/antigravity/LMhdez/zapfast-legacy-final-offline/native/ui/ZFLSSHQualification.h)).

Verify any downloaded CI ZIP before transfer using:
```bash
python3 -B agy/verify-rehearsal-package.py evidence.zip metadata.json <artifact_id> <sha256> <commit> <run_id> <branch> <0|1>
```

## 2. Pre-Install Safety & Rollback Capture

1. Verify SSH connectivity and ensure `ZapFastPreview` is not active cleanly (`ps aux | grep ZapFastPreview`).
2. Record exact currently installed bundle binary SHA-256 and container UUID before modifying anything (`scripts/stage-p7.py` / `scripts/stage-p7-ssh-hardened.py`).
3. Stage the verified IPA + known-good rollback IPA on the operator Pi (`scripts/install-p7.py --install` or `scripts/install-p7-ssh.py --install`).
4. Never install over an active live session or unclean journal state without capturing a verified backup first.

## 3. Physical Acceptance Checklist (T26)

- [ ] **Startup & Cold Launch**: App launches cleanly; `ZFLDemoRSS()` baseline captured via `Documents/zfl-preview-report.plist`.
- [ ] **QR / Phone Pairing**: Pair to test WhatsApp account; confirm `zfl-session.sqlite` and `ZapFastArchiveV1/archive.sqlite` creation with `0600` inside `0700`.
- [ ] **Messaging & Groups (T03–T09)**: Direct & group text, quoted reply, mentions, edit/revoke/react, poll vote, mark-read (respecting read-receipt privacy switch).
- [ ] **Media & PTT (T10–T19)**: HD/SD photo send & inline preview, document PDF, voice PTT recording & waveform, WebP animated/static sticker, batch multi-file send.
- [ ] **VoIP Voice & Video (T02/T23)**:
  - Outgoing & incoming voice call: state progresses `Dialing…`/`Incoming call…` → `Connecting…` → `Connected`; AudioQueue starts ONLY at `Active (4)`.
  - 1:1 & group video call: real remote H.264 render, camera flip, mute/unmute, speaker/receiver routing, orientation change, hangup & rapid consecutive calls with 0 crash/UAF.
- [ ] **Background/Reconnect & H01–H03**: Foreground background lifecycle pause/resume, `AnchorStore` + `EpochWriter` + read-only restore / epoch advance behavior verified.
- [ ] **Final Telemetry Capture**: Record physical RSS, VoIP H.264 FPS, and CPU% into physical T26 report.

## 4. Safe Rollback Procedure

If any step fails:
1. Terminate `ZapFastPreview` gracefully.
2. Re-install previously pinned rollback IPA (`appinst <rollback.ipa>`).
3. Verify installed binary SHA-256 matches pre-install rollback binary hash and confirm container/session preservation.
4. For production daily use, replace SSH qualification build (`1`) with verified normal build (`0`).
