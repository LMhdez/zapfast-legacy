# Architecture qualification (P0) — engineering GO / production not approved

**Current status (2026-12-02):** P0.7–P0.12 physically validated within tested scope, including real authentication and clean session resume. P1.5 isolated crash recovery, P2.2 Thin LTO offline qualification and P3.1 native C ABI lifecycle now physically passed within their respective scopes. Staged native engineering approved; release gates remain open. See [development roadmap](development-roadmap.md) and [ADR-0001](adr/0001-native-architecture-feasibility.md). Earlier checkpoint statuses are historical.

Scope: independent native linked-device WhatsApp client for Apple A5 / ARMv7 / iOS 9.3.5. No Raspberry Pi protocol service, browser client, original app hooks or external bridge. Synthetic qualification first; live tests only with explicit authorization and isolated state. No credentials in published evidence. Unofficial protocol access is subject to server changes, account restrictions and terms. iOS 9 is unsupported by Apple and cannot be made generally secure by porting one application.

## Evidence at 2026-12-01

* [P0.1](https://github.com/LMhdez/zapfast-legacy/actions/runs/46702248258): rustc 1.100.0 (0ef1bc386059596dada8fb65b50425aab2ea637a, LLVM 23.1.5) generated Mach-O ARMv7 CPU type 12, subtype 9 with custom Cortex-A9 target; core and std built. Compiler raised min iOS 9 to 10. The probe did not execute.
* [P0.2](https://github.com/LMhdez/zapfast-legacy/actions/runs/46703993938): actual Oxidezap c0d5bac823da23e23d0b749de947241fb5e67000, locked mobile-core, built unchanged with wacore, Signal, Noise, appstate, binary, protobuf. rlib, not a fully linked executable; iOS 10 only.
* [P0.3](https://github.com/LMhdez/zapfast-legacy/actions/runs/46713914693): compile synthetic exported C ABI canary invoking upstream HKDF, curve key generation, runtime and loopback TCP; native SDK control using UIKit, AVFoundation, SQLite and Security; strict SDK link diagnostic. Completed with strict-link failure; native Objective-C control built Mach-O ARMv7 PIE. Rust static library compiled successfully. The only reported missing SDK symbols in this canary were _clock_gettime and _fclonefileat, both from Rust std. Not for deployment while Rust uses iOS 10.
* [P0.4](https://github.com/LMhdez/zapfast-legacy/actions/runs/46714491731): source-level compiler deployment floor and historical clock API backport for ARMv7 iOS, rebuilding Rust and std. Actual load commands must be iOS 9.0. Not a metadata rewrite; no result yet.
* [P0.3b](https://github.com/LMhdez/zapfast-legacy/actions/runs/46715061867): std-only source-level backport of both missing APIs, preserving upstream fallback fcopyfile and historical clock operations. Diagnostic iOS 10 codegen; do not deploy.
* [P0.5 first run](https://github.com/LMhdez/zapfast-legacy/actions/runs/46714732489): both adapter builds reached C dependencies but failed because our find command selected a clang directory. Not an incompatibility finding. Workflow fixed in 4560f0f9263f9f57492ad581c2caf47f461cd80c to use the exact executable and require a Mach-O C control. Still diagnostic iOS 10.

## Proposed architecture and decisions

| Layer | Reuse / approach | Acceptance criterion |
|---|---|---|
| ABI, compiler, OS | custom ARMv7 Cortex-A9 target; Rust 1.100 backport; pinned Theos cctools and iOS 9 SDK | real armv7 iOS <= 9.3.5 load commands throughout reachable code; no unresolved or unsupported device imports; signed native executable launches |
| Protocol | Oxidezap MIT, mobile-core; linked-device Web flow, not mobile primary registration | actual pairing with dedicated authorized test account, Noise certificate verification, bidirectional messages, disconnect and resume; no weakening of verification |
| Runtime | upstream TokioRuntime current-thread with bounded blocking pool if verified, otherwise use upstream Runtime trait with legacy-compatible executor | atomic operations, timers, cancellation, thread lifecycle, backpressure and no hangs on actual A5 |
| Transport | upstream tokio-transport/rustls/ring and ureq first; alternative vetted WebSocket/TLS adapter via supported iOS APIs or portable TLS library | TLS certificate/hostname verification, trusted roots, rejection of wrong host/untrusted cert, real authenticated WebSocket, bounded HTTP media streaming, reconnect |
| Persistence | upstream SQLite store with bundled current SQLite; ZapFast archive/model reuse after version and licensing review; Keychain/file protection or audited encrypted DB | transactional migrations, restart and crash recovery, no lost/duplicated records, storage encryption/key management, no secrets in logs; system SQLite alone is not evidence that modern schema works |
| FFI | narrow C ABI opaque handles, explicit ownership, bounded byte buffers, error/status, worker callbacks to UIKit main thread | real armv7 Objective-C caller, layout/float/64-bit/ownership tests, no cross-boundary unwind or use-after-free |
| UI / media | UIKit table reuse and native AVFoundation/ImageIO; candidate upstream sticker metadata and bounded media algorithms; legacy code only after source/licensing audit | synthetic conversation scroll, thumbnail bounds, Opus/WebP/MP4/voice preview decode and video/audio playback, correct reuse/cleanup |
| Lifecycle and privacy | iOS 9 foreground client and reconnect on resume; no assertion of continuous background or push support | actual suspend/resume and network change behavior; separate decision for notifications/background limitations |
| Resources | real iPad measurements; budgets as engineering targets, not benchmarks | compare same synthetic workload with installed baseline; no jetsam/crashes/leaks; memory, CPU, first render, scroll, sync and media measured; bounded caches and queues |

## Gate order

G1: code generation and pinned dependency graph — partial pass (iOS 10).
G2: source backport, SDK symbol audit, real signed iOS 9 test executable — not passed.
G3: physical A5 smoke tests of time, threads, atomicity, random source, RFC 5869 HKDF, loopback and FFI — not passed.
G4: actual SQLite backend persistence/recovery plus authenticated TLS and transport; invalid peer rejection — not passed.
G5: synthetic end-to-end protocol and authorized linked-device account acceptance, send/receive, history, restart/reconnect — not passed.
G6: minimal UI + media/lifecycle/resource canaries; no production app — not passed.
G7: dependency and license inventory, reproducible build provenance, security limitations and rollback — not passed.

Only approve implementation after G1–G7. Test on a dedicated sandbox and authorized test account, not the existing chat database. No device or production account modifications from CI. No upload of credentials, conversation data or private source. Published canaries are not production software.

## Source evidence

* Rust historical target: https://github.com/rust-lang/rust/blob/1.73.0/compiler/rustc_target/src/spec/armv7_apple_ios.rs
* Modern ARMv7s target: https://github.com/rust-lang/rust/blob/1.100.0/compiler/rustc_target/src/spec/targets/armv7s_apple_ios.rs
* Apple OS floor: https://github.com/rust-lang/rust/blob/1.100.0/compiler/rustc_target/src/spec/base/apple/mod.rs
* Historical time source: https://github.com/rust-lang/rust/blob/1.73.0/library/std/src/sys/unix/time.rs
* Modern time source: https://github.com/rust-lang/rust/blob/1.100.0/library/std/src/sys/pal/unix/time.rs
* Oxidezap interfaces: https://github.com/oxidezap/whatsapp-rust/blob/c0d5bac823da23e23d0b749de947241fb5e67000/src/client/builder.rs
* ZapFast 0.21.3: https://github.com/crmne/zapfast/blob/3b1cb3c96c3a10d67c5be6d223284f5dfb307831/Cargo.toml — its pinned Oxidezap revision 719f29498124acaede51c555c8f1c7a1c423fb3d differs from P0.2. Do not assume API compatibility. sticker_meta.rs is a strong candidate (serde/serde_json; tests also use unicode-segmentation). model.rs still refers to i18n, settings, markup, UI and fastframe-adjacent app types, so it requires extraction/adaptation. backend uses fastframe Shell, archive uses SQLCipher, UI rendering uses egui, so no direct portability claim.
* Apple networking/lifecycle: https://developer.apple.com/documentation/technotes/tn3151-choosing-the-right-networking-api

Status: PROPOSED / qualification in progress. No production go/no-go yet.

## P0.9 / P0.10 checkpoint — 2026-12-01

* [P0.8 CI](https://github.com/LMhdez/zapfast-legacy/actions/runs/46753367000): success, with physical TLS validation reported in the project checkpoint. This is not a real WhatsApp server session.
* [P0.9 first CI](https://github.com/LMhdez/zapfast-legacy/actions/runs/46761798232): failed in the synthetic WSS canary with two E0277 errors converting boxed Send + Sync transport errors. Compiler, host sysroot, ARMv7 target and SDK setup passed. No qualified executable resulted.
* [P0.9 correction](https://github.com/LMhdez/zapfast-legacy/commit/33711988989b8ab63bbcb89d481e9ee1f545dda2): the three result types in the TLS/WSS diagnostic retain Send + Sync. No change to production transport or certificate validation. [Replacement CI](https://github.com/LMhdez/zapfast-legacy/actions/runs/46762858712) was queued at the first observation. Device execution is required after CI success and artifact verification. The p09 device runner pins that run and commit and requires the three WSS cycle markers, aggregate marker, TLS marker and successful exit. Its new artifact digest is checked against GitHub metadata, not yet independently pinned.
* P0.10 synthetic persistence fragment exists at qualification/p010-persistence.rs; not compiled or executed. It checks two isolated scopes and opaque session records across a database reopen, not actual Signal session recovery, crash durability or at-rest protection.

P0 completion remains blocked pending physical WSS/abrupt disconnect tests, persistence and restart/crash tests, Noise/Signal protocol checks, authorized real pairing and message round-trip, FFI/UI/media/lifecycle/resource canaries and provenance/licensing review (G1–G7). Keep the existing app and account data untouched. No production go decision.

## Physical P0.9 acceptance — 2026-12-01 23:02 WET

PASS on iPad 2 / iOS 9.3.5 as mobile, operator-supplied SSH transcript. CI 46762858712 success; artifact 15548623721 (API metadata SHA-256 e37ab96adf51b745ed65f7eb055e27c1467a9e4e1b48131f361a0c626a5657f0); executable 95494352 bytes, SHA-256 bc25b715503fca20a5415fb9d1162d1efe3fca96162cba060b7b7af224d5f74e. TLS 1.3 AES-256-GCM-SHA384, rejection of wrong hostname and unknown CA, three WSS cycles including abrupt socket drop and newly created transport, 64/64 wake stress, SQLite migrations, client construction and clean runtime shutdown; device exit 0. No external WhatsApp session, automatic application-level reconnect or production account interaction demonstrated. Binary size is on disk, not measured RAM usage.

P0.10 integrated in workflow commit d0ebef34062fbbf6ac745f37d4884a7d06f4a78c using pinned fixture 5af43a5faab3cf25c38baab3599ef7e258855fd9. Tests run inside unique scratch directory, before existing client construction. Compilation and physical acceptance pending; clean reopen only, no crash/restart durability, actual Signal sessions or encryption at rest yet. G4 remains partial. No production go decision.

## Physical P0.10 acceptance — 2026-12-01 23:12 WET

PASS on iPad 2 / iOS 9.3.5 as mobile, operator-supplied SSH transcript. CI 46765906963 success; artifact 15550843226 (API metadata SHA-256 8d87b5d7cbeec7ebdc29a32915b78ef0ac86ab735a55ae4b2ee0d7aacd200622); executable 95826176 bytes, SHA-256 9d079435ce1faa187f7cf3fe1282d6ea456ebb5cc0ebb028f7b8f9b3ef4e1537. DB01–DB04: separate generated identities, per-device scope isolation for opaque sessions and identity records, close/reopen and state preservation; all P0.7–P0.9 regression markers passed; device exit 0. This does not prove process restart/crash durability, at-rest protection or storage of valid Signal session records.

## P0.11 candidate

Workflow commit 64ee5ea6e5f2e22a4dd8bfa0a5b6d3a68d6f91ed; [CI 46767586266](https://github.com/LMhdez/zapfast-legacy/actions/runs/46767586266). Extracts selected ordinary callable functions from pinned Oxidezap c0d5bac823da23e23d0b749de947241fb5e67000 tests: wacore/tests/noise_handshake_test.rs (recorded Go handshake transcript through certificate decryption), wacore/noise/tests/cert_chain_verify.rs (four strict rejection/policy cases), wacore/libsignal/tests/historical_storage.rs (synthetic historical signatures and v3/v4 pairwise session resumption, exact wire ciphertext and replies). Additional negative case mutates ciphertext and requires decryption rejection. No bypass or test-util feature, no added dependency, no external server. Generated diagnostic source archived with CI. Existing P0.10 regression retained. No compile or physical result yet; positive live certificate acceptance, actual linked-device authentication, new session establishment, durable valid session persistence and full application reconnect remain open. No production go decision.

## Physical P0.11 acceptance — 2026-12-01 23:22 WET

PASS on iPad 2 / iOS 9.3.5 as mobile, operator-supplied SSH transcript. CI 46767586266 success; artifact 15549739178 (API metadata SHA-256 f8a41c880f8fcde39722df9f05624b57ae9ad28ed3eb9917d9dc8dff61d52953); executable 95926960 bytes, SHA-256 992eba374a013e5f02d5a8b299cfff71329fc4781e20c96eb464c0deff8d32da. Noise reference transcript, four strict certificate rejection checks, historical Signal v3/v4 pairwise ciphertext/replies, signatures and tamper rejection passed; all earlier regressions passed, exit 0. No fresh Signal session or real network authentication demonstrated.

## P0.12 live candidate

Workflow commit db0546e90d361971cc2b8551616aa309adf5bca8, [CI 46769455011](https://github.com/LMhdez/zapfast-legacy/actions/runs/46769455011). Explicit opt-in separate live entrypoint; default is offline P0.11 regression. Real upstream Bot with default transport/HTTP adapters, strict Noise certificates and skip_history_sync. Dedicated authorized test account only; scan QR locally; no auto replies or message content logging. Runner commit 5ea6d2cc2c65f65f38e166df8a20e6ad1bc2eeb6 verifies pinned run/commit, archive and executable, runs offline regression first, then two fresh processes with shared private test DB (pair and resume, no QR allowed during resume). Local qrencode consumes QR via stdin, not command line; raw payload not printed. Private terminal required, no tee or recording. Retain private directory for controlled unlink and cleanup; no existing session access. No compile or live result yet. Real send/receive, authenticated session restart durability under crash, application reconnect, history/media and resource gates remain open. No production go decision.

## Physical P0.12 first live attempt — 2026-12-02 06:44 WET

PARTIAL PASS, operator-supplied SSH transcript. CI 46769455011 success; artifact 15551463272 (API metadata SHA-256 2d1e6ae2adbb7fc5fa21226c4c2bb24159d9f32d519a92560cc5db46f798e09f); executable 97081952 bytes, SHA-256 448cd9802e624d143532251fe233af0d33c110abbbd665e0e16d4172a0052fe2. Offline regression passed. Live upstream QR events were received repeatedly under strict Noise policy, demonstrating connectivity to the WhatsApp pairing service; authenticated Connected event not observed. P012 AUTH FAIL, P012 SHUTDOWN PASS, exit 45; resume not attempted. The probe conflates timeout and negative callback; whether a QR was scanned or rejected by the phone is not established by this transcript. No successful pairing, message exchange, or session resume claimed. QR payloads are confidential and are intentionally excluded from this record. Do not reuse the previous diagnostic database after QR material was shared; check linked devices on the dedicated phone and unlink any corresponding test session. Next attempt requires a fresh scratch directory and private QR scan. No production go decision.

## P0.12 QR presentation correction — 2026-12-02

Operator reports terminal QR is not reliably readable. Runner commit 897d49c9925c625e6af00a84d3d33d30ffaf6445 changes only presentation: QR PNG generated in memory via qrencode, tokenized page on Pi loopback 127.0.0.1:8765, accessible from workstation using SSH local forwarding, auto-refresh and no-store headers, no raw QR or terminal QR output, server closed at end. Same qualified candidate and pinned archive digest; new private scratch directory per run. No new firmware, engine build or LAN listener. Browser flow not yet physically validated. Pairing/resume remain pending.

## Physical P0.12 phone-code acceptance — 2026-12-02 08:11 WET

PASS for live linked-device authentication and clean process restart. Operator-supplied SSH transcript and report of linked device visible in the official phone app. Workflow commit 207f77b655385f4be216bb1ea17855bf015e0485; runner commit 61c320c629eb9dc732498b788e2a586f696245ce; [CI 46837075869](https://github.com/LMhdez/zapfast-legacy/actions/runs/46837075869) success; artifact 15583033649 (API metadata SHA-256 2642c669fd5306ab7d82dc27b3f56b245d6914e2babe46d517a0cad2a1c7f115); executable 97105056 bytes, SHA-256 0b1f065d03f282052a230620fa599f6d7bef141094c665c25f3c6c045fa24bbc. All offline regressions passed on iPad 2, iOS 9.3.5, as mobile. Phone-code pairing returned AUTHENTICATED, SHUTDOWN PASS, PAIR PASS, exit 0. Second fresh process returned AUTHENTICATED, SHUTDOWN PASS, RESUME PASS, exit 0, without another pairing. No certificate bypass. Operator opted to use their personal account rather than the intended dedicated account; no account identifiers, pairing codes, session credentials or private paths retained in this record. Session unlink and isolated database cleanup remain operator tasks; no further personal-account live tests automatically authorized. No production go decision.

**Feasibility decision:** GO for continued native client engineering and offline qualification; not production approval. Core compatibility, real linked-device authentication and clean session resume are demonstrated. G4 remains partial (crash durability and valid session storage), G5 partial (real send/receive, reconnect after network interruption), G6/G7 open (UI/FFI, media, lifecycle/resource budget, provenance/licenses and release/rollback). Existing app and its database remain outside test scope. Do not equate this successful diagnostic with a shipping application.

## Current gate register and transition to P1 — 2026-12-02

| Gate | Current state | Remaining evidence |
|---|---|---|
| G1 | PASS for tested candidate | Repeat target/lock/import checks on each build |
| G2 | PASS for tested candidate | Maintain compiler backport, signing and provenance |
| G3 | Bounded core smoke PASS | Wider stress, cancellation and production ABI ownership tests |
| G4 | Partial — synthetic clean restart and SIGKILL durable counter lease recovery PASS | Production adapter/message ledger integration, transaction and power-loss faults, secret protection |
| G5 | Partial — live authentication, clean restart, self-chat send/receive and controlled automatic reconnect PASS | Ordinary-peer exchange and receipts, history, abrupt and prolonged network interruptions pending |
| G6 | Open | UIKit/FFI, media, lifecycle and resource budgets |
| G7 | Open | SBOM/license audit, maintained patch set, security and rollback/release evidence |

P1.1 offline Signal contracts and P1.2 synthetic independent-process clean restart passed; P1.3 bounded live self-chat send/receive passed across two separate probes. P1.4 controlled transport close and automatic reconnect passed; P1.5 isolated SIGKILL recovery passed; P1.6 initial offline baseline collected, wider measurements pending. P2 controlled optimization comparison next. See [roadmap](development-roadmap.md). This register supersedes earlier dated gate snapshots; G1–G7 here are canonical, not the historical alternate ADR numbering. No account activity, app installation or further physical test performed in this documentation change.

## Checkpoint 2026-12-02 — P1.1 through P1.3

See [development roadmap](development-roadmap.md) for physical transcripts summarized with exact artifact provenance. P1.1 fresh Signal message exchange/tamper/out-of-order/duplicate contracts passed (CI 46840391304). P1.2 actual SQLite and synthetic protocol fixture restored identities and genuine sessions in a separate process and continued exchange (CI 46842135274). P1.3 real self-chat outbound send and correlated server ACK passed with phone display confirmed (CI 46844758232); receive-only fresh process using the same linked state authenticated and decrypted one exact challenge, zero observed decryption failures, clean shutdown (CI 46847693326). These are separate runs with isolated diagnostic state, not a simultaneous send/receive load or production application acceptance. G4/G5 remain partial; G6/G7 open. No arbitrary-peer, delivery/read, crash, automatic reconnect or performance acceptance. Existing diagnostic session remains operator-managed; unlink/cleanup not verified. Engineering GO unchanged, no release approval.

## Checkpoint 2026-12-02 — P1.4

Physical run [46849929983](https://github.com/LMhdez/zapfast-legacy/actions/runs/46849929983) passed all offline regression markers and the bounded live reconnect contract. Same client process received a self-chat challenge, closed its actual WebSocket transport, observed disconnect, authenticated over a distinct transport in 1653 ms, received a second challenge, and shut down cleanly (exit 0). Both challenges decoded; zero observed per-enc failures. Single controlled normal closure, not abrupt TCP loss or prolonged outage. G5 remains partial; G4 crash durability and production storage remain open. No new pairing or intentional outbound chat message. See roadmap for provenance and remaining gates. No production release approval.

## Checkpoint 2026-12-02 — P1.5 / P1.6

Physical CI 46855164365: SIGKILL status 137 after five additional synthetic receives, durable sender lease ceiling 64 and last wire counter 5. Original runner failed in optional disk measurement, not recovery. Corrected host runner resumed same retained fixture, verified exact candidate bytes, restored identities/sessions in distinct process, rejected duplicate ciphertext, resumed same ratchet at counter 64, exchanged two messages and exited 0. P1.5 PASS within isolated committed-write crash scenario. Initial physical offline RSS/CPU/storage samples consolidated across both transcripts in the roadmap; maximum observed RSS 12759040 bytes, recovery wall time including SSH 1.098 s. P1.6 partial; representative and repeatable resource qualification and cleanup pending. G4 remains partial, no transaction/power-loss, production storage or key protection qualification. No production go; P2 next.

## Checkpoint 2026-12-02 — P2.2 / P3.1

Physical Thin LTO CI 46874448580 and P3.1 ABI CI 46900856480 passed all prior offline regression markers. P3.1 signed ARMv7 executable 31215840 bytes, artifact 15615464607, SHA-256 1d8aad332667baf0d95e6ee4b29061b97b5a2d210d59cbe2377a545107efed9f. Actual Objective-C calls qualified fixed-width ABI layout, null/invalid input, backpressure, cooperative cancellation, three init/stop/destroy cycles, existing database refusal and main-thread event polling. G3/G6 gain scoped offline ABI evidence only; production runtime, real UIKit run-loop, resource/leak tests and live operations through ABI remain open. No live account interaction. Use ADR-0003 reuse-first direction: qualify existing native shell before expanding ABI; preferred Ninegram donor still provisional. No production go.

## Checkpoint 2026-12-02 — P6.1 integrated offline application acceptance

The installed P6.1 candidate passed the physical Lab and Preview launch contracts after the operator used the existing UIKitTools 1.1.12 on their passcode-free test device. SpringBoard error 3 was decoded on-device as `device locked` (CI 46932978615); subsequent normal launches via verified CI 46932577680 both returned 0 and produced fresh matching process/report evidence. Lab offline report PASS, sampled RSS 10842112/14315520/14290944 bytes, elapsed 1.093902 s. Preview active=true, presentation_contract=true, connected=0, submitted=0. G6 gains scoped native UIKit offline acceptance only; visual acceptance deferred by operator, application live traffic, representative resources, lifecycle and media transfer/playback remain unqualified. G4/G5 partial and G7 open. P4.4 delivery reconciliation source d40ba3106adc52faa932efb1052dc9abde810153 and workflow cad30a68398ad05ca5e3b2b9bb6933b466e6d6ad published; CI/physical results not yet observed. See [roadmap](development-roadmap.md) for precise provenance and operational requirements. Operator requires explicit display-off teardown after any foreground SSH test because automatic screen sleep does not occur on this device. Display-off after the last test has not been verified; compatible teardown mechanism still needs qualification. No screenshot/VNC service or persistent configuration requested. No production go.
