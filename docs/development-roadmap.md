# ZapFast Legacy — development roadmap (P0–P8)

Updated: 2026-12-02
Status: proposed implementation roadmap; conditional engineering GO. No production release approval.
Target: iPad 2, Apple A5 / ARMv7, 512 MB RAM, iOS 9.3.5.

## Baseline and scope

Personal-use project, with one intended user. Prefer a small reliable client and incremental improvements based on actual use; no commercial feature parity, multi-tenancy, cloud backend or enterprise release process required.

Independent native linked-device WhatsApp client. The Raspberry Pi is an SSH administration and validation host, never a protocol bridge. Preserve the existing Wazzup application, account data and database. Do not copy existing sessions. Use the pinned Oxidezap mobile-core engine and original transport/storage adapters, a narrow Rust C ABI, Objective-C/UIKit, native media APIs where compatible. Reuse portable ZapFast code only after source/API/license review; no wholesale desktop stack port.

P0.12 physical evidence: [CI 46837075869](https://github.com/LMhdez/zapfast-legacy/actions/runs/46837075869), artifact 15583033649, executable 97,105,056 bytes (92.61 MiB), SHA-256 `0b1f065d03f282052a230620fa599f6d7bef141094c665c25f3c6c045fa24bbc`. On actual iPad, offline regressions passed, phone-code pairing authenticated and shut down with exit 0, and a second process authenticated from the persisted session without pairing and shut down with exit 0. See [qualification record](architecture-qualification.md) and [ADR-0001](adr/0001-native-architecture-feasibility.md). Binary size is not RSS. No end-to-end live messages, crash durability or UI acceptance yet.

## Roadmap

| Phase | Deliverable | State | Exit criteria |
|---|---|---|---|
| P0 | Native foundation and live authentication | Validated within tested scope | P0.7–P0.12 physical PASS; remaining gates carried forward |
| P1 | End-to-end messaging and reliability | Proposed; next priority | Controlled send/receive, server acknowledgement and delivery/read receipt correlation, valid Signal session reopen, reconnect and crash recovery without message loss/duplication |
| P2 | Resource budgets and optimization | Pending | Reproducible physical baseline and comparison, release-profile build, bounded queues/caches, no jetsam or regressions on agreed workload |
| P3 | Stable native Rust/Objective-C boundary | Pending | Narrow versioned C ABI, opaque handles, explicit ownership/cancellation/errors, correct 32-bit layouts, main-thread UI dispatch, leak/UAF checks |
| P4 | Native UIKit UI | Pending | English-first chat list, conversation, composer, message status, navigation and smooth reuse/scrolling on A5; modern WhatsApp-inspired behavior without requiring modern OS APIs |
| P5 | History and sync | Pending | Incremental sync with bounded batches, idempotent imports, schema migrations and durable deduplication; no access to existing app database without separate review |
| P6 | Multimedia | Pending | Image, audio, video, stickers and documents; thumbnails, metadata, real voice waveform when available, duration, download/upload integrity, bounded decoding, cache eviction and graceful fallback |
| P7 | Lifecycle and notifications | Pending | Foreground reconnect, suspend/resume and network transitions; evaluate push/background separately within iOS 9 limits; no unsupported continuous-background promise |
| P8 | Packaging, security and release | Pending | Independent IPA/bundle ID, strict deployment target/import audit, licenses/SBOM, build provenance, secrets protection, upgrade/rollback and physical acceptance |

This order expresses priorities, not a rigid waterfall: start baseline measurements and license inventory alongside P1; do not defer security to P8. P4–P7 may require further ADRs. No phase is approved for deployment merely by a passing CI.

## Development method

Apply pragmatic TDD per [ADR-0002](adr/0002-pragmatic-test-driven-development.md): RED → GREEN → REFACTOR → physical QUALIFY where hardware-sensitive. Use the existing Rust test harness, upstream fixtures, GitHub Actions and SSH canaries; avoid redundant frameworks and blanket coverage targets. Documentation and exploratory/UI work may use reproducible acceptance checks instead of artificial failing tests. Batch low-risk physical checks when practical; preserve strict security and meaningful regression tests. No additional permanent infrastructure.

## P1 work packages and acceptance

| ID | Proposed task | Required evidence |
|---|---|---|
| P1.1 (PASS) | Offline synthetic message exchange using pinned upstream protocol APIs | Two isolated identities; fresh session establishment, encryption/decryption, tamper rejection and no plaintext or secret logging |
| P1.2 (clean restart PASS; message-store integration pending) | Durable session and message storage | Serialize genuine session state; reopen in a separate process, verify next-message decrypt and counter handling; transactional schema and idempotent message IDs |
| P1.3 | Controlled live exchange | Explicitly authorized account and peer; send one unique synthetic message each way; verify receive content locally and correlate server/delivery/read acknowledgements separately; no auto replies or history import |
| P1.4 | Connectivity recovery | Controlled link interruption of test client only, bounded backoff, reauthentication without new pairing; subsequent unique messages succeed |
| P1.5 | Crash/restart | Fault injection only in isolated fixture/process; distinguish graceful shutdown from abrupt death; verify pending records and counters, no silent duplicate sends or lost accepted inbound messages |
| P1.6 | Resource and cleanup baseline | Record idle/active RSS, peak RSS if available, CPU time, wall-clock latency, disk bytes, process termination and any jetsam/crash reports; compare repeat runs; unlink test device and clean only verified scratch data |

Dependencies: P1.1/P1.2 first; no additional real-account test automatically authorized by P0.12. Prefer dedicated authorized test accounts; personal account requires fresh explicit approval and recognition of unofficial-client restrictions. If unavailable, keep live gate blocked and continue offline work. Separate message-send permission and consent of any other participant. No bulk messaging or arbitrary contact enumeration.

## Resource qualification (P2)

Use the physical 512 MB device, not CI runner estimates. Capture idle, connect, controlled messaging, scrolling, history and media workload separately. Report RSS in KiB/MiB, CPU sampling interval, elapsed time, executable/database/cache size, OS memory pressure and crash evidence. Measure cold/warm runs under matched conditions. Set numerical budgets after baseline measurements; do not invent benchmarks. Compare optimized builds to qualified diagnostic baseline, one change at a time; repeat all prior regressions. Consider target-scoped release optimization/LTO/strip, bounded pools, allocation reuse and streaming only after measurement. The unsupported Mio pipe-waker cfg and ARM32 ring platform changes need maintainable target-scoped patches and review before shipping.

## Gate reconciliation and change control

Use G1–G7 in the current [qualification record](architecture-qualification.md) as the canonical numbering; older ADR gate labels are historical. G1/G2 passed for tested candidate; G3 core smoke passed within its scope, broader stress/FFI pending; G4 partial (durability and key storage); G5 partial (real auth/resume pass; live messaging/history/reconnect pending); G6/G7 open. P0 GO is limited to engineering and validation, not a full-product acceptance or an authorization to use personal account again.

Every physical executable candidate: immutable source/lock references, successful non-skipped build job, checksums and signed Mach-O inspection, physical execution and sanitized evidence. Ordinary documentation or host-only changes do not require a device deployment. Keep security checks on, separate test fixtures and synthetic keys from release binaries, no QR/code/session secrets in logs or Git, no unreviewed changes to production account or device. Update roadmap, qualification record and ADRs with actual results and blockers. Use a separate bundle identity and isolated storage; plan recovery and unlink/cleanup. Unsupported iOS 9 and unofficial service interoperability remain material risks.

## Next action

Prepare P1.3 as a bounded real-service messaging candidate; live execution requires explicit authorization. P1.2 clean restart is physically validated; application message-store integration and crash recovery remain open.

## P1 candidate — 2026-12-02

Implemented offline candidate, not yet qualified. Workflow commit 1966a90ce64d23bbef607e9859f7a96b196f217f, [CI 46840391304](https://github.com/LMhdez/zapfast-legacy/actions/runs/46840391304), runner commit 9b0c9548989edf40862bc987230071da7a4ed21e. Reuses selected MIT upstream session_divergence contracts at the pinned Oxidezap revision: independently generated identities, fresh prekey session and 20 bidirectional messages, 10 MAC failures with byte-identical receiver state, 10 out-of-order deliveries, and duplicate-message classification (not log-level behavior). In-memory test peer trust is fixture-only. The synchronous fixture driver rejects unexpected suspension. P1.2 initial test serializes genuine session records using the upstream store codec, writes distinct SQLite scopes, closes/reopens database, reloads records with a new incarnation, then exchanges two additional messages. Synthetic identities remain in memory; this is not fresh-process storage acceptance, production adapter identity integration, message database or crash recovery. No new dependencies, no actual account interaction. Runner mode p1 checks exact workflow commit, real successful build, archive digest, executable hash/ABI and all P0/P1 markers. CI in progress when recorded; physical result pending. Existing runner supports one-command validation from Pi; no new permanent infrastructure. P1.3 remains pending.

## Physical P1.1 and initial P1.2 acceptance — 2026-12-02 08:29 WET

Operator-supplied SSH transcript: CI 46840391304 success (gate 143319221692, rust-armv7 143319276399); artifact 15585345413, API archive SHA-256 dccbb827b59871835f6eb4174ab9e3c33eec8d1425d91ccc3b27dbb311d5a78d; executable 97459152 bytes, SHA-256 eee72b0521132025304e8ad0d4f369f7f99ec078ca8c6c4a5f9a39e77cc46238. Device transfer verified and executed as mobile on iPad 2/iOS 9.3.5. P11 IDENTITIES PASS; fresh session bidirectional 20/20; tamper state unchanged 10/10; out of order 10/10; duplicate classification PASS. P12 SQLITE genuine session records reopen PASS and post-reopen bidirectional 2/2. All previous offline regression markers passed; device_exit=0. P1.1 PASS for specified offline contracts; P1.2 partial PASS for serialized genuine session records in SQLite and same-process reload, not durable identity restoration or full process restart/crash acceptance. No live account interaction; no real messages, receipt semantics, message-store integration or performance measurements. P1.3 not yet authorized or tested. Next: separate-process recovery of synthetic identities and sessions; retain minimal test infrastructure.

## P1.2 independent-process restart candidate — 2026-12-02

Implemented, not yet validated. Workflow commit 25e39a9c7fa3ebf89d83c08f8b90cab5c86d8717, [CI 46842135274](https://github.com/LMhdez/zapfast-legacy/actions/runs/46842135274), runner commit fb48fff11321ea0907a23975f8e6889dc61cec41. Mode p12-restart executes all P0/P1 offline regressions, then separate prepare/recover processes in one isolated scratch directory. Prepare establishes synthetic peers, persists their local device identities/registration IDs, remote public identity rows and genuine Signal session records in two SQLite scopes, and saves an already consumed synthetic ciphertext. Recover loads persisted identities and records with a new incarnation, does not generate replacement identities or establish prekey sessions, requires duplicate classification of the old ciphertext, checks the sender counter increases if the ratchet key is unchanged, and exchanges two fresh ordinary Signal messages. Runner checks distinct PIDs, zero exits and exact markers, cleans known synthetic files on success; retains diagnostics on incomplete execution. Fixture identity trust is not production trust policy; persistence is via the actual SQLite backend plus synthetic in-memory protocol stores, not full production adapter qualification. No live account interaction, no network service, no new dependencies. Clean restart only, not abrupt crash, transaction fault injection, full application message-store deduplication or production key protection. CI in progress; physical acceptance pending. Focused acceptance checks implemented together with diagnostic code; no separate observed RED run claimed.

## Physical P1.2 independent-process acceptance — 2026-12-02 08:45 WET

PASS for the synthetic identity and genuine Signal session clean-restart contract. Operator-supplied SSH transcript; [CI 46842135274](https://github.com/LMhdez/zapfast-legacy/actions/runs/46842135274) success, workflow 25e39a9c7fa3ebf89d83c08f8b90cab5c86d8717, runner fb48fff11321ea0907a23975f8e6889dc61cec41. Artifact 15583584541, archive API SHA-256 3b010ee33606e298c31e082fcaf0551ba0969fe9975034391d403000c7594511; verified executable 97698880 bytes, SHA-256 aecc92dd8f5f24493a9dbffe6f1788faddf46161eeeaaa843ba2d235149366e7. Device byte verification, all P0/P1.1 and same-process SQLite regression markers passed, device_exit=0. Prepare PID 3739 exited 0; recover PID 3745 restored persisted identities and sessions without replacement identity generation or prekey establishment, classified consumed ciphertext as duplicate, completed two ordinary Signal messages with conditional same-ratchet counter check, persisted updated records and exited 0. Final runner PASS: P1.2 separate-process identity and Signal session recovery. Known synthetic scratch files removed by successful runner path. No live WhatsApp account activity. This establishes clean process restart with actual SQLite storage and in-memory protocol fixtures, not production trust policy, production adapter integration, transactional application message storage, full crash durability, at-rest protection or live message exchange. P1.3 preparation is next; separate authorization for any personal-account use and sends. P1.5 remains open. No production go decision.
