# ADR 0004 — Authenticated archive lifecycle

Status: PROPOSED — P6.9A, 2026-12-03. No production activation.

## Context and problem

P6.8 and P6.8-R qualified encrypted synthetic persistence and four logical cleanup scenarios on iPad2,4 iOS 9.3.5. CI35 remains the accepted installed binary. The existing FixtureArchive::reopen checks file type but calls the shared connect method which establishes a normal read/write/create Diesel connection and sets journal mode. Synthetic recovery explicitly deletes keys/files. Neither is appropriate as a production resume operation.

The pinned engine oxidezap/whatsapp-rust c0d5bac823da23e23d0b749de947241fb5e67000 resolves Diesel 2.4.0, libsqlite3-sys 0.40.0, existing RustCrypto HKDF/HMAC/AEAD, and subtle 2.6.1. No second database engine or cryptographic implementation is warranted.

## Alternatives and criteria

1. Reuse fixture create/reopen/recover directly: lowest initial code change, unacceptable data-loss and implicit recreation risk.
2. Adopt separate SQLite wrapper or encrypted database library: extra ARMv7 dependencies, cross-compile and migration burden; not justified.
3. Reuse existing Diesel archive and qualified crypto, add explicit lifecycle and authenticated identity before any write: preferred for continuity, auditability, bounded memory and fail-closed behavior.

## Proposed decision

Separate new provisioning from resume. New production archive requires explicit authorization, distinct service/account from diagnostics, OS CSPRNG ID/master, private directory, keychain identity and account binding, crash-aware creation order; do not overwrite or migrate an existing archive. Resume must never generate a replacement key, create a missing database, run DDL, delete, or change journal mode before authenticating the header. A missing key, locked Keychain, mismatched account, corrupt identity or sidecar becomes a blocked state preserving files. Do not copy fixture cleanup into production. An old v1 diagnostic file is not a production archive.

P6.9A lab uses the existing Diesel adapter, a new single-row identity record (format 2), and a separate derived HMAC-SHA256 key:
HKDF-SHA256(master, salt=archive-id, info="zapfast-legacy/archive/v2/identity-auth").
Canonical MAC input = ASCII domain "zfl/archive/identity/v2" + NUL + u32be(2) + 32-byte archive ID + u16be(account byte length) + stable canonical account bytes (1..256). Store only ID/tag; never plaintext account. Use existing RustCrypto provider, Zeroizing for the derived key, and subtle constant-time comparison. External ID, key and authenticated account must be independently resolved by native caller later; this stage accepts synthetic values only. Header verification is not authorization to write.

The read-only probe is restricted to fixed lab leaf ZFLArchiveIdentityLabV1/archive.sqlite. It percent-encodes URI path bytes and uses mode=ro&cache=private, query_only, trusted_schema OFF, bounded identity result and private metadata checks. Missing DB is never created. Any other directory entry (including journal/WAL/SHM) blocks the lab probe; do not delete sidecars. Identity DDL is used only in explicit synthetic creation, inside a transaction with the INSERT; no migration is implemented. Current fixture write/paging/cleanup semantics and current build pins are untouched.

## Production gates

- P6.9A: host tests for exact existing Diesel/RustCrypto, known independent HMAC vector, wrong key/account/ID/tag, absent DB, unexpected journal, wrong schema, duplicate header, symlink/hardlink/mode, SQL mutation guard and byte-identical failure evidence. No actual iOS Keychain or account interaction.
- P6.9B: design and qualify native keychain provisioning/resume and durable authenticated external identity; no automatic recovery on ambiguous state. Validate path ownership by app UID and every required component; exclusive process/connection ownership; control of race between probe and writer open. Distinguish key missing, locked and backend failure without logging identifiers.
- P6.9C: authenticate/validate schema and ledger, define recovery for hot journal, rollback/restore and key rotation; verify nonce reservation durability before encryption. A restored/truncated ledger is unsafe with the old key; header authentication alone cannot detect rollback or deleted rows. No automatic reuse after uncertain restore. Decide whether DELETE + synchronous EXTRA is appropriate after platform testing.
- P6.9D: synthetic end-to-end writer, bounded queue/single owner and bounded paging. No event forwarding changes until storage error semantics defined; preserve upstream protocol and receipt semantics; do not resend uncertain submissions.
- P6.9E: explicit opt-in account-scoped archive, authenticated canonical self identity from trusted engine snapshot (not phone input), dedup by stable route/message ID; only persist eligible authenticated events. Reject view-once, disappearing/uncertain timer states and unsupported protected payloads; clarify edit/revoke handling and retention policy before activation. Synthetic scale and failure tests then explicit isolated account canary. No production history import in P6.9A.

## Consequences and limitations

Identity probe checks metadata and inode snapshots, not hostile root or all TOCTOU races. It does not authenticate schema, message completeness, freshness, sequence order, nonce ledger completeness or rollback. Triggers are accidental-mutation guards, not defenses against a privileged database editor. Row allocation is bounded; total schema parsing resource use is not yet qualified. Conservative sidecar refusal means real journal recovery remains unimplemented. No data migration, backup/restore, live writer, Keychain integration, new IPA, ARMv7 test, power loss or scale claim at this stage.

## Evidence and sources

- Existing qualified source and checkpoints: docs/p68-qualification.md and development-roadmap.md.
- Diesel 2.4.0 exact raw connection source, accessed with Firecrawl: https://docs.rs/crate/diesel/2.4.0/source/src/sqlite/connection/raw.rs — SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE | SQLITE_OPEN_URI.
- SQLite URI semantics: https://www.sqlite.org/uri.html — mode=ro/rw/rwc and URI parsing.
- Context7 library /diesel-rs/diesel: immediate_transaction API; https://github.com/diesel-rs/diesel/blob/main/diesel/src/sqlite/connection/mod.rs. Exact pinned compilation remains the authority for compatibility.
- SQLite atomic commit and PRAGMA durability: https://www.sqlite.org/atomiccommit.html and https://www.sqlite.org/pragma.html. FULL and EXTRA differ in directory sync for DELETE journaling; platform qualification required.


## P6.9B — isolated native bridge increment (2026-12-03)

P6.9A baseline head 46e51f985278924f77c91df845b5ff98df9a0605: push CI 47072007950 and PR CI 47072201688 completed success against exact upstream. Six identity tests accepted on Linux. Production decision remains PROPOSED.

P6.9B1: commit 7fe8d6200d81d89a9382ee1764e38011e64631af adds explicit new lab database creation (private empty directory, exclusive create, identity DDL and INSERT transaction, bounded 1 MiB database and fixed path). It reuses FixtureArchive::create; failure may retain a partially provisioned lab, never attempts destructive rollback. Commit 194488297d0ec86d760843773f8e10242824478b adds the synchronous zfl_archive_identity_lab ABI, fixed synthetic account synthetic-owner-1, mode 0 new provision, mode 1 read-only resume; no export of key/plaintext/handle, no arbitrary account or cleanup mode. Two additional Rust tests check no recreation, wrong ID/key, invalid operation, unknown entries and unchanged bytes. Workflow aeaa7b6e0b106947124e40c95c987b2597ab6990 supplies identity schema to the existing storage adapter.

Native bridge 3a0e2ace09c4e8597422d39baebf479552f9979b uses only the one-shot diagnostic modes identity-lab-create and identity-lab-resume, no live-client/startup activation. Fixed Application Support/ZFLArchiveIdentityQualificationV1 (0700), external archive-id (32 bytes, 0600, single-link app-owned file), child ZFLArchiveIdentityLabV1/archive.sqlite. Fixed Keychain service com.lmhdez.zapfast-legacy.diagnostics.identity.v2, exact Preview access group, non-synchronizable and WhenUnlockedThisDeviceOnly via previously qualified helpers. New provisioning requires absence of the root, flushes directories and identity before key acquisition, reads back the exact Keychain item, then calls the lab creation ABI. Resume checks private ownership/modes and exact entries, reads the external ID, calls only SecItemCopyMatching through existing helper, never generates/adds/deletes a key and calls only read-only ABI. A deliberately different in-memory key must be rejected (-4) on the same retained synthetic archive; all temporary key buffers are wiped. Missing key, keychain failure, unsafe metadata, unknown entries, journal or failed authentication preserve evidence; no cleanup mode and no automatic retry. Prior P6.8 fixtures must be absent, session empty, live client inactive. No real account data.

ARM workflow 5e02576ed123470f502b25866b6599da18b58c91 pins the exact native/identity source 3a0e2ace09c4e8597422d39baebf479552f9979b, copies identity schema and module, and requires the new ABI symbol in the signed preview. The compiler/upstream/SDK and previous native ABI pins are preserved. Host CI and new ARM build pending at this checkpoint. This is not a production writer or completed P6.9B acceptance. Physical tests will require a separately qualified new IPA, preservation of all previous accepted synthetic evidence, explicit provision followed by independent resume, and a non-destructive failure/cleanup policy. The lab remains bounded, uses a fixed synthetic owner, and does not implement full path-race protection, durable account binding, hot-journal repair, rollback detection, real message integration or power-loss guarantees. CI35 remains the last physically qualified installed build.
