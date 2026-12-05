# ADR 0008 — Multi-Device & Distributed Writer Coordination (H04 / P8-FINAL-04)

Status: APPROVED — **Owner decision `approved_option_a`** (2026-12-05).

> **Scope Alignment**: Backlog row `P8-FINAL-04` (`FINAL-04` in [ADR 0005](0005-archive-durability-and-recovery.md)) covers optional multi-device coordination and distributed writer exclusion beyond the single-device personal design. It MUST NOT be silently converted into a release requirement for the personal iPad 2 milestone, and MUST NOT be conflated with UI background notification gating ([ADR 0007](0007-background-notifications-and-transport.md)).

## Context

Under ADR 0005 and F1–F3 (`H01`–`H03`), ZapFast Legacy runs on a single personal device (iPad 2, ARMv7, iOS 9.3.5, 512 MB RAM) with:

- Account-bound Keychain master & archive ID (`zfl_identity_v1`, `format=2`).
- Single-writer POSIX kernel `flock(LOCK_EX | LOCK_NB)` exclusion (`WriterLease`) in the sibling anchor store.
- An independent HMAC-authenticated `ProductionAnchor` tracking monotonic generation, nonce epoch, reserved counter, O(1) commit chain, and 2-phase write-ahead crash recovery (`CLEAN` / `PENDING_COMMIT`).
- Restored or un-anchored backup archives forced read-only (`mode=2` / `ANCHOR_FLAG_RESTORED_READONLY`). An uncertain or restored prior state is not a writable migration source under the same key; new writable history requires a fresh `(master, archive_id)` identity.

The open architectural question for `P8-FINAL-04` is whether any cross-device writer coordination or remote lease oracle should be added beyond this single-device boundary.

## Alternatives Considered

1. **Option A — Single-Device Writer + Kernel `flock` + Local Independent Anchor (Selected)**
   - No permanent external server, cloud coordinator, or multi-device lease lock service.
   - No additional network traffic or network round-trip per append; local I/O and cryptographic costs still require physical measurement on A5.
   - Local writer concurrency prevented fail-closed via `flock(LOCK_EX | LOCK_NB)`; crashed processes automatically release `flock` without stranding the lock.
   - Restored backups from another copy or snapshot open strictly read-only (`ANCHOR_FLAG_RESTORED_READONLY`) so nonces from an uncertain prior state are never reused.
   - **Tradeoff / Stated Trust Boundary**: Simultaneous OS/filesystem snapshot rollback of BOTH `ZapFastArchiveV1/archive.sqlite` AND `.zfl-archive-anchor-v3/anchor-v4-*.bin` without changing anything externally cannot be detected locally. Concurrent active writing to the same archive from two separate physical devices is unsupported and prohibited.

2. **Option B — Explicit Manual Device Transfer (Verified Staging + Read-Only Restore + Fresh Key/Epoch)**
   - Keeps zero permanent coordination servers.
   - Moving to a replacement device exports a verified `RecoveryManifest` staging bundle (`stage_recovery_copy`), promotes on target (`promote_recovery_copy`) in `ANCHOR_FLAG_RESTORED_READONLY`, and retires the old writer before starting a fresh writable archive with a new `(master, archive_id)` identity. A same-key epoch bump is not accepted as a substitute for fresh identity when prior nonce history is uncertain.
   - **Tradeoff**: Requires explicit operator discipline to stop writing on the source device after export.

3. **Option C — External Multi-Device Distributed Lock / Freshness Anchor Service**
   - Uses a remote coordination service or hardware HSM oracle to serialize writers and detect dual DB+anchor snapshot rollbacks across devices.
   - **Rejected for the personal milestone**: Introduces permanent external infrastructure, credentials, offline unavailability failures, and operational complexity explicitly excluded from the personal single-device scope of ADR 0005.

## Owner Disposition

- **Decision State**: **`approved_option_a`**. Owner explicitly approved the recommendation to adopt A, retain B as optional future work, and reject C for this milestone in the project conversation on 2026-12-05 at 11:23 UTC.
- **Selected**: Option A. Retain the existing local single writer, kernel `flock`, independent authenticated ProductionAnchor, read-only recovery, and fresh-key policy for new writable history. No new runtime service, dependency, infrastructure or migration.
- **Deferred**: Option B, optional manual transfer to a replacement device. Existing recovery primitives remain available, but this decision does not certify end-to-end migration or authorize copying live key material.
- **Rejected for this milestone**: Option C. Reopen only on a demonstrated cross-device archive-writing requirement and a new explicit owner decision.
- **Scope**: H04 / P8-FINAL-04 architectural disposition is closed. WhatsApp linked-device protocol and per-device session storage remain independent of this archive decision. No shared writable archive or cloned writable cryptographic identity across devices.
- **Residual risk accepted within scope**: simultaneous rollback of both the local DB and authenticated anchor is not detectable locally. Do not resume writes on a restored/uncertain snapshot under the same key. This is not permission to weaken H01–H03 or H05.
- **Evidence boundary**: architecture approved, not final product acceptance. T26, physical archive/lifecycle verification, real messaging/media/VoIP, H05 and all other applicable gates remain unchanged. No device action, merge or release authorized by this decision.

## Upstream alignment

The exact engine revision `c0d5bac823da23e23d0b749de947241fb5e67000` separates SQLite stores by logical device ID, uses local persistence locks and backend release tracking. These are not a distributed freshness oracle for the custom personal archive. See [SqliteDatabase](https://github.com/oxidezap/whatsapp-rust/blob/c0d5bac823da23e23d0b749de947241fb5e67000/storages/sqlite-storage/src/database.rs), [SqliteStore](https://github.com/oxidezap/whatsapp-rust/blob/c0d5bac823da23e23d0b749de947241fb5e67000/storages/sqlite-storage/src/sqlite_store.rs) and [PersistenceManager](https://github.com/oxidezap/whatsapp-rust/blob/c0d5bac823da23e23d0b749de947241fb5e67000/src/store/persistence_manager.rs). Retain per-device identity and local persistence; the H04 decision concerns only ZapFast's custom archive.
