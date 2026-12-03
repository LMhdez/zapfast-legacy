# ADR 0005 — Archive durability and non-destructive recovery

Status: PROPOSED — revised for personal single-device use, 2026-12-03. No live archive activation yet.
> **Scope correction — 2026-12-03, user direction:** ZapFast Legacy is a personal single-user client on one iPad, not a production service. The extensive production gates below are historical proposals, not release requirements. Keep the existing identity/Keychain, encrypted SQLite, bounded pages and one writer. No permanent external anchor service, anti-rollback infrastructure, multi-device coordination or automated journal repair. A backup restored to an uncertain nonce state is opened read-only; continued writing requires a fresh key/archive (no automatic migration or replacement). Ordinary SQLite transaction recovery for the existing database remains to be tested; preserve ambiguous files and avoid automatic destructive repair. Prioritize usable messaging/history and media with one integrated test build rather than separate physical builds per internal change. Retain tests that are useful and already implemented; do not make laboratory anchor freshness a runtime requirement. User accepts a personal-use scope, not an exemption from basic data integrity.

## Immediate implementation

- CI 47094453241 compiled but 12/16 tests passed, four structural false negatives. The SQLite table-valued pragma argument 1 was interpreted as a table name; use direct PRAGMA integrity_check(1) and the correct result column (af95b4d6537184cd86848ac2f1d9d6345853a704). Confirm against pinned CI.
- 6f1a89eaa7a08211fc095e68ef98168d1db30240 encapsulates reserve-before-encrypt in write_once, with private reserve and insert and a single-use FnOnce callback. Failed writes burn reservations; envelope nonce must match. No new schema or dependency.
- 191ef2108ae2e23569cf14d717380675f669a470 updates existing synthetic writer call; 7fb0c891f97b67dd7ace148d6251eef4e5992cf4 adds collision, seal failure, mismatched envelope, insert failure and reopen tests. Host CI 47098365509 pending; integrated ARM build still uses the previously qualified pin, so live call-site compilation remains unverified.
- Next useful milestone: authenticated, account-scoped local message archive with bounded UI history and a single combined ARMv7 qualification. Do not equate synthetic tests with actual WhatsApp history persistence. No link/account action in this change.


## Context

P6.9B physically accepted CI37 synthetic provision and read-only resume on iPad2,4 iOS 9.3.5. Exact installed SHA256 f3a9c34b2f2fe576afea6994894114f0b2941aee2006b4c9a8e40af3e528b6a7. Retained isolated 32-byte archive identity and 32768-byte database, separate diagnostic Keychain item. Do not modify or migrate them in this phase.

The existing nonce ledger reserves before encryption and prevents duplicate reservation, update and deletion through SQL constraints/triggers. It does not enforce that a single reservation cannot appear in multiple message envelopes. A restored/truncated DB and ledger can retain a valid identity and resurrect nonce availability. AEAD authentication of individual rows also cannot prove completeness. The Keychain master alone is not a freshness oracle.

## Alternatives

1. SQL uniqueness and integrity_check only: inexpensive, insufficient for authenticated completeness, rollback and lost ledger entries.
2. MAC of latest closed DB snapshot with a trusted independent latest anchor: bounded, simple laboratory proof; expensive if applied to every production commit, sensitive to byte-level storage changes. Does not detect rollback of the anchor itself.
3. Authenticated logical commit/nonce chain with independently anchored generation and epoch: candidate for production after crash-consistency design and measurement. More implementation complexity; do not adopt without tests.
4. New encryption key/epoch after any uncertain restore, preserving original ciphertext and old read keys: conservative recovery candidate, not an automatic migration. Does not by itself prove message completeness.

## Proposed decision

P6.9C1 is a host-only test of option 2 and copy-only recovery. No new runtime dependency or device ABI. Reuse pinned Diesel/SQLite and RustCrypto provider. Bounded synthetic DB <=1 MiB, closed/quiescent private directory, no sidecars for verification. A separate checkpoint key derives by HKDF-SHA256(master, salt=archive-id, info="zapfast-legacy/archive/v2/checkpoint-auth"). Canonical MAC input: ASCII "zfl/archive/checkpoint/v1" + NUL, 32-byte ID, u16be account length and account bytes, u64be nonzero generation, u64be DB length, exact DB bytes. The latest anchor (generation, tag) MUST come from independently trusted state, never from untrusted DB metadata or recomputed on resume. Verification authenticates bytes before SQLite parsing, then validates existing identity, entire exact schema against reference DDL, integrity_check(1), single identity, ledger sequence and counts, valid envelope layout, existence of nonce reservation and uniqueness of nonce use among surviving rows. Burned reservations without messages are allowed. The test writer alone issues synthetic anchors. All verification paths read-only; snapshot byte comparison before/after. The test is bounded, not a production commitment algorithm, row AEAD validation, or proof against adversarial concurrent file mutation.

A host subprocess exits without destructors inside an uncommitted transaction after forcing a small SQLite cache and dirty-page spill. Require actual journal magic, nontrivial journal length and changed DB bytes. Refuse original with sidecar. Copy only the closed interrupted synthetic DB and journal to a separate private lab. Let exact pinned SQLite perform rollback on the copy, then require restored byte identity with the prior snapshot, latest anchor, structural checks and expected row/reservation counts. Original DB and journal must remain byte-identical. No promotion, repair or deletion of original. Test exit is abrupt process termination, not a simulated power cut or proof of fsync durability. Test fixture envelopes are intentionally synthetic structural bytes; original P6.8 row AEAD tests remain separate.

## Required production gates (not implemented)

- External anchor persistence, freshness, key epoch and single-writer exclusion must be qualified. Keychain item availability and ThisDeviceOnly are not proof of monotonicity or rollback resistance. Joint rollback of DB and anchor defeats this lab mechanism; a test explicitly demonstrates that limitation.
- Define crash-consistent reservation/anchor ordering. Before encryption, durably reserve and bind a new nonce to exactly one operation, advance the independently trusted state, and require successful acknowledgement. A failed or uncertain reservation burns the candidate; never resume encryption under an ambiguously committed reservation. A mismatch after crash blocks writes; do not regenerate an anchor from the observed DB. Fresh key epoch for any recovery requiring uncertain old nonce state; never delete existing data or silently generate a replacement master.
- Add a new schema/operation contract (not a silent v1/v2 migration): enforce durable single-use reservations even after row deletion, fresh nonce for edits, explicit state transitions and exclusive writer. A unique index on currently present ciphertexts alone is insufficient.
- For real hot journals, freeze the writer, validate complete source inventory and metadata, make a private consistent copy, validate journal format/limits and reject unsupported multi-DB/WAL states; run recovery only on copy, verify identity, trusted anchor, exact schema, ledger and all required AEAD invariants; no automatic promotion. If recovered bytes or logical commitment cannot match trusted state, block. Backup and restore policy must retain old key epochs and account binding; no deletion by diagnostic cleanup.
- Test actual independent process interruption on target, disk-full/I/O failures, locked Keychain, journal/DB corruption, stale/advanced/missing anchor, concurrent writer and rollback/restore; assess CPU/RAM/I/O. Do not claim power-loss durability from SQLite settings alone. Evaluate DELETE + synchronous EXTRA (directory sync after journal unlink) on actual iOS filesystem.
- Live event persistence remains disabled until qualified writer, error semantics, paging, protected-message exclusion and explicit account canary.

## Evidence

- P6.9A/B: ADR 0004 and development-roadmap.md.
- Exact sources: native/archive/schema-v1.sql, nonce-ledger-v1.sql, identity-v2.sql, zfl_archive_db.rs and zfl_archive_identity.rs.
- P6.9C1 structural adapter 467d4207ba92c01d98d10c836df5cd554d46174c; checkpoint tests 734ae427ac2a25d1f4670f0cdfd8ccccb6b6363b; interrupted-writer copy recovery test 90edafb1a36e86cf5258b15b3da0a3c094d2616f. Host CI pending at publication. Existing CI37 native source pins unchanged.
- SQLite locking and hot journal rollback: https://www.sqlite.org/lockingv3.html
- SQLite integrity and durability settings: https://www.sqlite.org/pragma.html
- NIST SP 800-38D GCM/IV uniqueness: https://csrc.nist.gov/pubs/sp/800/38/d/final


## Final-phase backlog (deferred, not rejected) — 2026-12-03

The owner explicitly requests that advanced work previously excluded from the immediate personal-use scope be retained for the final phase, after messaging, history, media and performance are usable. The following items are **DEFERRED**, not cancelled, and do not block the personal-use milestone:

- FINAL-01: Independent durable checkpoint/anchor persistence, monotonic generation, authenticated logical commitments and resistance to coordinated rollback, with a stated trust boundary.
- FINAL-02: Advanced crash-consistent nonce/anchor ordering, key epochs and controlled restore/migration; preserve existing single-use nonce safety now.
- FINAL-03: Advanced non-destructive recovery pipeline: journal/corruption analysis, isolated recovery, verified restore and explicit promotion/rollback; basic SQLite transactions and backups remain immediate requirements.
- FINAL-04: Multi-device coordination and writer exclusion beyond the current single-device design, only if useful to the owner.
- FINAL-05: Extended fault-injection and physical qualification (power-loss, storage/I/O failures, locked Keychain, concurrent access, rollback), plus resource measurements and optional operational tooling.

Revisit in the final stabilization/hardening phase. Reuse existing laboratory evidence rather than repeat it. No commitment to enterprise infrastructure; choose the smallest implementation justified by personal use. This section supersedes wording that could imply permanent removal of these proposals. All implementation and acceptance states remain unchanged.
