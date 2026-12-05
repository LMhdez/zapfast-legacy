# ZapFast Legacy Security Architecture

## 1. Threat Model & Target Constraints

ZapFast Legacy is a personal single-device WhatsApp Web/VoIP client targeting iPad 2 (ARMv7, iOS 9.3.5, 512 MB RAM). It runs without permanent external relay servers, remote anchors, or background daemons.

## 2. Cryptographic & Storage Boundaries

- **Live Session SQLite (`zfl-session.sqlite`)**: Separate from personal archive and laboratory DBs. Absolute path and filename allow-list validated at FFI entry (`zfl_live_open`).
- **Personal Archive (`ZapFastArchiveV1/archive.sqlite`)**:
  - Account-bound identity header (`zfl_identity_v1`, `format=2`): `HMAC-SHA256(HKDF(master, salt=archive_id, "zapfast-legacy/archive/v2/identity-auth"), ...)`, immutable triggers preventing overwrite/update/delete, verified constant-time (`subtle::ConstantTimeEq`).
  - Pre-commit single-use nonce reservation (`zfl_nonce_v1`): reservation commits BEFORE encryption is attempted; any failure/crash permanently burns the nonce.
  - Read-only restored mode (`reopen_personal_readonly` / `ANCHOR_FLAG_RESTORED_READONLY`): restored backups cannot issue writes until explicit nonce-epoch advancement.
- **F3 Hardening (`native/archive/zfl_archive_identity.rs::hardening`, H01–H03)**:
  - **H01 Independent Anchor Store**: Binary 104-byte HMAC-authenticated `AnchorRecord` (`HKDF` info `"zapfast-legacy/archive/v3/anchor-auth"`) stored in a separate `0700` directory with `0600`, `nlink==1`, no-symlink checks, monotonic `generation` & `nonce_epoch`. Rejects tampering, wrong key/account/id, and generation downgrades fail-closed.
  - **H02 Epoch-Scoped Nonce Ledger & Writer Exclusion**: 96-bit nonces `[epoch: u32 || counter: u64]` advance and persist durably BEFORE SQLite nonce reservation and payload sealing. Exclusive `WriterLease` (`O_CREAT|O_EXCL|O_NOFOLLOW`) prevents concurrent writer corruption.
  - **H03 Verified Recovery Staging, Promotion & Rollback**: Stages verified private copies with 124-byte `RecoveryManifest`, validates digest/schema/generation/free space BEFORE touching live data, saves recoverable pre-promotion backup, and rolls back atomically on mid-promotion failure.
  - **Stated Single-Device Trust Boundary**: Local anchor/epoch hardening protects against DB/anchor desync, corruption, partial rollback, generation downgrade, wrong identity/key, and crash reuse. Simultaneous OS-level snapshot rollback of BOTH DB and independent anchor store cannot be detected without an external freshness oracle; restored copies enforce read-only until explicit epoch bump.

## 3. FFI & Concurrency Memory Safety (F1 P0 Fixes)

- **Opaque Token Registries**: `*mut Live` (64 slots) and `*mut PersonalArchive` (32 slots) encode monotonic sequence + slot index + parity bit; native callers never dereference raw pointers across FFI. Every export borrows `Arc<LiveInner>` or `Arc<Mutex<PersonalArchiveInner>>` safely via `live_borrow` / `archive_borrow`.
- **Canonical Call State Machine**: Shared C header enum `ZFL_VOIP_IDLE(0)..ZFL_VOIP_ACTIVE(4)` + checked atomic transitions with monotonic `call_generation` guards prevent premature media startup and stale call events.
- **VoIP Media Reference Lifetime (`ZFLVoipMediaBridge`)**: AudioQueue and VideoToolbox callbacks hold `ZFLVoipMediaBridge` with atomic `_alive`, zero KVC on CoreAudio RT threads, serial `_videoQ` encoder invalidation, and per-participant (`pid`) isolated 4-slot H.264 `ZFLVoipDecoderPool` torn down after `VTDecompressionSessionWaitForAsynchronousFrames`.

## 4. Network, TLS & Privacy Controls

- TLS verification strictly enforced (`danger-skip-tls-verify` triggers compile-time error).
- View-once & locked dialogs excluded from forwarding, local full-text search, and chat exports.
- Notifications redacted or suppressed unless foreground/privacy policy explicitly permits; `ZFL_ENABLE_SYNTHETIC_BG_TEST` defaults to `0` (zero background network/daemon activity in IPA builds).
