# ZapFast Legacy Security Architecture

## 1. Threat Model & Target Constraints

ZapFast Legacy is a personal single-device WhatsApp Web/VoIP client targeting iPad 2 (ARMv7, iOS 9.3.5, 512 MB RAM). It runs without permanent external relay servers, remote anchors, or background daemons.

## 2. Cryptographic & Storage Boundaries

- **Live Session SQLite (`zfl-session.sqlite`)**: Separate from personal archive and laboratory DBs. Absolute path and filename allow-list validated at FFI entry (`zfl_live_open`).
- **Personal Archive (`ZapFastArchiveV1/archive.sqlite`)**:
  - Account-bound identity header (`zfl_identity_v1`, `format=2`): `HMAC-SHA256(HKDF(master, salt=archive_id, "zapfast-legacy/archive/v2/identity-auth"), ...)`, immutable triggers preventing overwrite/update/delete, verified constant-time (`subtle::ConstantTimeEq`).
  - Pre-commit single-use nonce reservation (`zfl_nonce_v1`): reservation commits BEFORE encryption is attempted; any failure/crash permanently burns the nonce.
  - Read-only restored mode (`reopen_personal_readonly` / `ANCHOR_FLAG_RESTORED_READONLY`): restored/uncertain backups cannot issue writes under their old identity; new writable history requires fresh master and archive ID.
- **Hardening & Production PersonalArchive Integration (`native/archive/zfl_archive_identity.rs::hardening` + `PersonalArchiveInner` in `zfl_live.rs`, H01–H03)**:
  - **H01 Independent ProductionAnchor (`ZFLANC4\0`, 173 bytes)**: Stored in sibling `0700` dir (`.zfl-archive-anchor-v3`, `0600`, `nlink==1`, no-symlink) using O(1) incremental append updates and bounded 64-row streaming chain verification (`verify_db_commit_chain_streaming` / `verify_db_prefix_commit_chain_streaming`) at trust boundaries (`open_mode`, `stage_recovery_copy`, `promote_recovery_copy`), detecting interior row deletion or substitution even when row count, `MAX(seq)`, `MAX(slot)`, and tail row are preserved. Missing `.zfl-archive-anchor-v3` or anchor file fails closed (`-2`) on writable `mode=0` open with zero same-key re-adoption (preventing RFC 8439 AES-256-GCM nonce reuse across old/un-anchored keys); old or un-anchored archives open strictly read-only via `mode=2` (`ZFLPersonalOpen` / `openPersonalArchiveReadOnly:` in `ZFLLiveBackend.m`), and resuming writable history requires fresh key rotation (`mode=1` with a new `archive_id`/master key).
  - **H02 Epoch-Scoped Nonce Ledger & True POSIX `flock` Writer Exclusion**: True kernel `flock(LOCK_EX | LOCK_NB)` via `WriterLease` (released cleanly by OS kernel upon abrupt `SIGKILL`/process death, preventing stranded locks). Writes derive monotonic 96-bit `[epoch: u32 || counter: u64]` nonces under 2-phase write-ahead `PENDING_COMMIT` -> `CLEAN` protocol resolving Crash Windows A/B/C/D on reopen; restored copies enforce `ANCHOR_FLAG_RESTORED_READONLY`.
  - **H03 Streaming Verified Staging, Promotion & Truthful Rollback**: Uses 64 KiB streaming SHA-256/HMAC digests & atomic copies (`STREAM_CHUNK_BYTES = 65536`, no 1 MiB cap), 172-byte `ZFLREC4\0` `RecoveryManifest` binding `ProductionAnchor` (`ZFLANC4\0`) chain state, isolated DB/identity/chain verification, shared `WriterLease` + zero-sidecar checks, recoverable `promotion.journal` + pre-promotion backups, and truthful status reporting (`PromotionRolledBack` only when restored live DB+anchor verify byte-equal; `RollbackFailedPreservedInBackup` when rollback I/O fails).
  - **Stated Single-Device Trust Boundary**: Local anchor/epoch hardening protects against DB/anchor desync, interior row deletion/substitution, corruption, partial DB rollback, generation downgrade, wrong identity/key, anchor/directory deletion, interrupted writes, and mid-promotion faults. Simultaneous OS/filesystem snapshot rollback of BOTH `archive.sqlite` and `.zfl-archive-anchor-v3` cannot be detected without an external freshness oracle; restored copies and un-anchored backups enforce strict read-only access (`mode=2`) until fresh-key (`mode=1`) rotation.

**H04 decision (ADR 0008, approved 2026-12-05):** retain a single local writer; no remote coordinator or shared writable archive across devices. Optional manual transfer is deferred. This does not restrict WhatsApp linked devices or replace physical qualification of H01–H03/H05. The simultaneous DB+anchor rollback limitation remains.

## 3. FFI & Concurrency Memory Safety (F1 P0 Fixes)

- **Opaque Token Registries**: `*mut Live` (64 slots) and `*mut PersonalArchive` (32 slots) encode monotonic sequence + slot index + parity bit; native callers never dereference raw pointers across FFI. Every export borrows `Arc<LiveInner>` or `Arc<Mutex<PersonalArchiveInner>>` safely via `live_borrow` / `archive_borrow`.
- **Canonical Call State Machine**: Shared C header enum `ZFL_VOIP_IDLE(0)..ZFL_VOIP_ACTIVE(4)` + checked atomic transitions with monotonic `call_generation` guards prevent premature media startup and stale call events.
- **VoIP Media Reference Lifetime (`ZFLVoipMediaBridge`)**: AudioQueue and VideoToolbox callbacks hold `ZFLVoipMediaBridge` with atomic `_alive`, zero KVC on CoreAudio RT threads, serial `_videoQ` encoder invalidation, and per-participant (`pid`) isolated 4-slot H.264 `ZFLVoipDecoderPool` torn down after `VTDecompressionSessionWaitForAsynchronousFrames`.

## 4. Network, TLS & Privacy Controls

- TLS verification strictly enforced (`danger-skip-tls-verify` triggers compile-time error).
- View-once & locked dialogs excluded from forwarding, local full-text search, and chat exports.
- Notifications redacted or suppressed unless foreground/privacy policy explicitly permits; `ZFL_ENABLE_SYNTHETIC_BG_TEST` defaults to `0` (zero background network/daemon activity in IPA builds).
