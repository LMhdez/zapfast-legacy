# ADR 0008 — Multi-Device & Distributed Writer Coordination (H04 / P8-FINAL-04)

Status: PROPOSED — **Owner decision `pending`** (2026-12-05).

> **Scope Alignment**: Backlog row `P8-FINAL-04` (`FINAL-04` in [ADR 0005](0005-archive-durability-and-recovery.md)) covers optional multi-device coordination and distributed writer exclusion beyond the single-device personal design. It MUST NOT be silently converted into a release requirement for the personal iPad 2 milestone, and MUST NOT be conflated with UI background notification gating ([ADR 0007](0007-background-notifications-and-transport.md)).

## Context

Under ADR 0005 and F1–F3 (`H01`–`H03`), ZapFast Legacy runs on a single personal device (iPad 2, ARMv7, iOS 9.3.5, 512 MB RAM) with:

- Account-bound Keychain master & archive ID (`zfl_identity_v1`, `format=2`).
- Single-writer POSIX kernel `flock(LOCK_EX | LOCK_NB)` exclusion (`WriterLease`) in the sibling anchor store.
- An independent HMAC-authenticated `ProductionAnchor` tracking monotonic generation, nonce epoch, reserved counter, O(1) commit chain, and 2-phase write-ahead crash recovery (`CLEAN` / `PENDING_COMMIT`).
- Restored or un-anchored backup archives forced read-only (`mode=2` / `ANCHOR_FLAG_RESTORED_READONLY`) until explicit epoch advancement or key rotation.

The open architectural question for `P8-FINAL-04` is whether any cross-device writer coordination or remote lease oracle should be added beyond this single-device boundary.

## Alternatives Considered

1. **Option A — Single-Device Writer + Kernel `flock` + Local Independent Anchor (Current Default)**
   - No permanent external server, cloud coordinator, or multi-device lease lock service.
   - Zero background network traffic or latency overhead per message append on A5 hardware.
   - Local writer concurrency prevented fail-closed via `flock(LOCK_EX | LOCK_NB)`; crashed processes automatically release `flock` without stranding the lock.
   - Restored backups from another copy or snapshot open strictly read-only (`ANCHOR_FLAG_RESTORED_READONLY`) so nonces from an uncertain prior state are never reused.
   - **Tradeoff / Stated Trust Boundary**: Simultaneous OS/filesystem snapshot rollback of BOTH `ZapFastArchiveV1/archive.sqlite` AND `.zfl-archive-anchor-v3/anchor-v4-*.bin` without changing anything externally cannot be detected locally. Concurrent active writing to the same archive from two separate physical devices is unsupported and prohibited.

2. **Option B — Explicit Manual Device Transfer (Verified Staging + Read-Only Restore + Fresh Key/Epoch)**
   - Keeps zero permanent coordination servers.
   - Moving to a replacement device exports a verified `RecoveryManifest` staging bundle (`stage_recovery_copy`), promotes on target (`promote_recovery_copy`) in `ANCHOR_FLAG_RESTORED_READONLY`, and retires the old writer or opens a fresh archive with rotated `(master, archive_id)` / incremented `nonce_epoch`.
   - **Tradeoff**: Requires explicit operator discipline to stop writing on the source device after export.

3. **Option C — External Multi-Device Distributed Lock / Freshness Anchor Service**
   - Uses a remote coordination service or hardware HSM oracle to serialize writers and detect dual DB+anchor snapshot rollbacks across devices.
   - **Rejected as Default**: Introduces permanent external infrastructure, credentials, offline unavailability failures, and operational complexity explicitly excluded from the personal single-device scope of ADR 0005.

## Owner Disposition

- **Decision State**: **`pending`** (requires explicit owner decision after physical T26 acceptance or at G1.3/final review).
- **Default Behavior Retained Until Decision**: Option A (single personal iPad writer with local `flock` exclusion, H01–H03 `ProductionAnchor`, and read-only restore enforcement).
- **Non-Requirement Guarantee**: `P8-FINAL-04` remains optional; do not promote Option C into an engineering blocker without explicit owner selection.
