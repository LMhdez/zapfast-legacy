# PRODUCT.md — ZapFast Legacy Full Product Specification

- **Repository**: `LMhdez/zapfast-legacy` (`docs/zfl-full-parity-spec`)
- **Baseline Commit**: `ad238cd6b9a44024d654a7adc95b40d39eeca7ac`
- **Owner Requirement**: `FULL_PRODUCT_PARITY`
- **Target Platform**: `iPad2,4`, `iOS 9.3.5`, `512 MB RAM`, UI Language: `English (per AGENTS.md; multi-language i18n explicitly tracked as exception/scope review)`
- **Canonical Inventory Snapshot**: `102` Product Requirements (`REQ-0001..REQ-0102`), `12` Approved Exceptions (`EXC-0001..EXC-0012`), `115` Defects (`DEF-0001..DEF-0115`), `41` Tasks, `58` Acceptance Tests, `14` ADRs.

## 1. Mission & Exact Reference Revisions

This specification defines complete functional, visual, security, and durability parity for **ZapFast Legacy** — a native personal-use WhatsApp client for iPad 4th Gen (`iPad2,4`, Apple A5 ARMv7, 512 MB RAM, iOS 9.3.5, English UI) preserving ZapFast Legacy's superior Keychain-bound personal encrypted archive and durability guarantees (`H01–H04`).

| Repository | Role | Audited Baseline Revision | Other Verified Revisions / Notes |
|---|---|---|---|
| `crmne/zapfast` | Authoritative UX / Feature Reference | `c50a0d511930b4b56630b4deaa77449f8dc46d4c` | Tag `v0.21.3` (`a6f0f624a4a82dbdc5b0b08e721794fbe943348a`); `main` HEAD (`bd13e95bf2586ae09f205e8a217648fa26f9e4c0`, +35 commits reviewed) |
| `oxidezap/whatsapp-rust` | Protocol / Signal / Transport Engine | `c0d5bac823da23e23d0b749de947241fb5e67000` (Legacy pin) | Desktop `0.21.3` uses `719f29498124acaede51c555c8f1c7a1c423fb3d` (237 commits older); upstream HEAD `f4eb3421a709ecdcd86012fb08173e6c4171143f` (+21 commits) |
| `IlyaBOT/ninegram` | Static Objective-C UIKit Donor | `336fe613098e4cba5f14de50a2d422b3ce1f8f5e` | 59 core donor files / 71 total tracked donor files |
| `LMhdez/zapfast-legacy` | Target Application | `ad238cd6b9a44024d654a7adc95b40d39eeca7ac` | `scripts/host-regression.py fast` baseline green; `255` repo files & `79` FFI exports audited |

## 2. Original Audit Consolidation & Semantic Deduplication Summary

- **Total Original Identifiers Mapped (100% zero-loss)**: `1141`
  - `A00–A11` corrective entries + physical smoke findings: `80` (`49` standalone low-level fixes + `31` semantically reconciled/reopened into `A12/A13` root causes)
  - `A12` proposed entries: `18`
  - `A13` findings (`A13-001..A13-128`): `128` (plus `1` clarified non-defect note `A13-207`)
  - `REF` documentary requirements (`REF-001..REF-338`): `338`
  - `CREF` code-derived requirements (`CREF-001..CREF-345`): `345`
  - Checkpoint criteria `A00-01..A09-06`: `92`
  - Upstream/G-series baselines (`G1.1`, `G1.2`, `G4.1`, `G2`, existing `ADRs`): `139`
  - `demo.rs` reference catalog: `261` tokens (`213` distinct `apply_flags` scenario arms + `36` alias tokens across `22` multi-flag arms = `249` unique flags — reconciled from preliminary `234` — + `12` CLI switches; `18` executed Desktop PNG screenshots, `0` executed Legacy UI tour behavioral tests)
- **Deduplication & Conflict Taxonomy Outcomes (`SPEC-004`)**: `47` unique `DUP-*` root-cause groups (`226` raw findings -> `115` canonical `DEF-*`, net reduction `111`), `102` requirement merge groups (`771` raw requirement entries -> `102` canonical `REQ-*`), `5` explicit splits, `5` superseded proposals, `5` documented conflict dispositions (`3` pending owner decision / proposed ADR, `2` approved technical resolutions).
- **Structural Inventory Coverage (`100%` enumeration, distinct from behavioral verification per `SPEC-006`)**: `158` Desktop `src/` modules, `35` post-`c50a0d5` Desktop commits, `79` Legacy FFI C ABI symbols, `255` Legacy files, and `71` Ninegram donor files.

## 3. Owner Requirement `FULL_PRODUCT_PARITY` & Approved Exceptions (`EXC-0001..EXC-0012`)

Under `FULL_PRODUCT_PARITY`, **no desktop capability may be dropped implicitly**. Only explicitly approved constraints/exclusions below are permitted; every other desktop workflow has full normative parity (`PARITY_REQUIRED` / `LEGACY_KEEP`).

| ID | Kind | Status | Title | Constraint |
|---|---|---|---|---|
| `EXC-0001` | `APPROVED_FALLBACK_F` | `APPROVED_G1_3` | Lottie animated sticker fallback (MED-14) | Must display explicit unsupported/static metadata placeholder without routing Lottie bytes into libwebp or faking animation; verify if lightweight C/Rust rasterizer is feasible later. |
| `EXC-0002` | `APPROVED_FALLBACK_F` | `APPROVED_G1_3` | Unsupported business/commerce/event/payment messages (EXTRA-08) | Display neutral readable placeholder without exposing protocol internals or fabricating commerce UI. |
| `EXC-0003` | `APPROVED_FALLBACK_F` | `APPROVED_G1_3` | Live-location newer-on-phone fallback (EXTRA-04) | Render static/last-known coordinate card and clear 'newer on phone' indicator; allow opening map URL externally. |
| `EXC-0004` | `APPROVED_FALLBACK_F` | `APPROVED_G1_3` | Unsupported image/video/audio formats fallback to original Document (MED-05, MED-07, MED-09) | Preserve original bytes/MIME/filename and dispatch/open via Document pipeline and UIDocumentInteractionController. |
| `EXC-0005` | `APPROVED_PLATFORM_EXCLUSION_X` | `APPROVED_G1_3` | Desktop-only tray, autostart, single-instance lock, Wayland/D-Bus/MPRIS, custom titlebar, GitHub self-updater (EXTRA-12) | Replace with native iOS lifecycle, UIPasteboard, AVAudioSession interruption/ducking, UINavigationBar, and manual IPA/TestFlight/SSH install verification. |
| `EXC-0006` | `APPROVED_OWNER_DECISION` | `APPROVED_ADR_0008` | H04 Option A: Single-device local archive writer only | Retain single local POSIX flock WriterLease + ProductionAnchor ZFLANC4; simultaneous OS snapshot rollback of DB+anchor remains stated trust boundary. |
| `EXC-0007` | `PLATFORM_CONSTRAINT_INVESTIGATE` | `OPEN_EVIDENCE_REQUIRED` | iOS 9.3.5 APNs & background execution limits (P7-02, A12-002) | Must NOT run unapproved background daemon or permanent relay (ADR-0007); must clearly document observed iOS 9.3.5 foreground/background reconnect behavior and local foreground alerts. |
| `EXC-0008` | `SCOPE_CLARIFICATION_AGENTS` | `OPEN_OWNER_CONFIRMATION` | English-only UI (AGENTS.md) vs Desktop 23-language PO localization (i18n.rs) | Deliver complete English UI strings matching Desktop source strings cleanly; keep i18n locale abstraction and RTL/Bidi text rendering (Arabic/Hebrew content) active, while deferring multi-language UI translation bundles unless owner explicitly requests them. |
| `EXC-0009` | `PLATFORM_CONSTRAINT_INVESTIGATE` | `OPEN_EVIDENCE_REQUIRED` | iPad2,4 A5 512 MB RAM & iOS 9.3.5 hardware/API bounds (D01, A5 physical) | Do not assume hardware impossibility without A5 measurements (per AGENTS.md & A12/CP05.2). Enforce bounded decode caches, offscreen animation pause, and UIKit iOS 9.3 APIs. |
| `EXC-0010` | `TARGET_ONLY_CAPABILITY` | `APPROVED_IN_LEGACY_AUDIT_REQUIRED` | Target-only Call Link creation & SSH Qualification Profile (CP14, D05) | Preserve call-link creation only if verified harmless/working in live T26; keep SSH qualification strictly excluded from normal release IPA via D05. |
| `EXC-0011` | `UPSTREAM_PROTOCOL_BOUNDARY` | `OPEN_OWNER_CONFIRMATION` | Protected/View-Once, Locked Chats, and Channels/Meta-AI boundaries (EXTRA-09, MSG-14) | Retain strict privacy exclusions; never weaken security guarantees for visual parity. |
| `EXC-0012` | `UNRESOLVED_VERSION_APPLICABILITY` | `OPEN_OWNER_CONFIRMATION` | Owner Desktop binary revision unconfirmed (v0.21.3 tag vs c50a0d5 vs bd13e95 HEAD) | Specify v0.21.3..bd13e95 union with explicit commit provenance so implementation covers all observed Desktop behaviors unless owner narrows. |

## 4. Domain-by-Domain Product Specification (`REQ-0001..REQ-0102`)

### Domain: `FOUNDATION_ABI` (7 Requirements, 6 Open/Tracked Defects)

| ID | Priority | Title | Disposition | Legacy Maturity | Visual Parity | Tasks | Tests |
|---|---|---|---|---|---|---|---|
| `REQ-0001` | `P0` | ARMv7 iOS 9.3.5 Native Binary & Toolchain Provenance | `R` | `CI_VALIDATED` | `NOT_APPLICABLE` | TASK-0001 | TEST-0001, TEST-0050 |
| `REQ-0002` | `P0` | Strict TLS Verification & Zero Unapproved Relay/Daemon | `R` | `CI_VALIDATED` | `NOT_APPLICABLE` | TASK-0001 | TEST-0002 |
| `REQ-0003` | `P0` | Thread-Safe Opaque FFI Token Registries | `R` | `CI_VALIDATED` | `NOT_APPLICABLE` | TASK-0001 | TEST-0003 |
| `REQ-0004` | `P1` | Modular Typed Cross-Layer ABI & Pure-Rust Core Reuse | `R+` | `NOT_PORTED` | `NOT_APPLICABLE` | TASK-0002 | TEST-0004 |
| `REQ-0005` | `P0` | 512 MB A5 Memory, Bounded Caches & Viewport Resource Discipline | `R` | `PARTIAL` | `PARTIAL` | TASK-0003, TASK-0041 | TEST-0005, TEST-0052 |
| `REQ-0006` | `P0` | URL Scheme, SSRF & Filename Sanitization Boundary | `R` | `PARTIAL` | `NOT_APPLICABLE` | TASK-0004 | TEST-0006 |
| `REQ-0007` | `P2` | Platform-Excluded Desktop Process/Shell Capabilities | `X` | `NOT_APPLICABLE_X` | `NOT_APPLICABLE` | TASK-0040 | TEST-0050 |

- **`REQ-0001` (ARMv7 iOS 9.3.5 Native Binary & Toolchain Provenance)**: Compile and link native Rust static library + UIKit ObjC binary for armv7-apple-ios9.0 (iOS 9.3.5) with verified LLVM/SDK digests, zero simulator/private-framework imports, and valid Mach-O CodeDirectory/DER entitlements. *(Mapped from 7 original IDs; Defects: DEF-0009, DEF-0075; ADRs: None)*
- **`REQ-0002` (Strict TLS Verification & Zero Unapproved Relay/Daemon)**: Enforce strict TLS certificate verification (compile-time error on danger-skip-tls-verify) and zero permanent external relay servers or unapproved background daemons. *(Mapped from 6 original IDs; Defects: None; ADRs: ADR-0001, ADR-0007)*
- **`REQ-0003` (Thread-Safe Opaque FFI Token Registries)**: Expose Rust Live and PersonalArchive instances exclusively through sequence-tagged opaque token registries (LIVE_REGISTRY 64 slots, ARCHIVE_REGISTRY 32 slots) with Mutex interior mutability and zero raw-pointer aliasing. *(Mapped from 3 original IDs; Defects: DEF-0007, DEF-0008, DEF-0010; ADRs: ADR-0001)*
- **`REQ-0004` (Modular Typed Cross-Layer ABI & Pure-Rust Core Reuse)**: Replace ad-hoc JSON strings and monolithic 14.8kL/7.1kL files with modular typed DTO contracts and directly reuse pure-Rust portable modules (markup, bidi, mentions, geo, sticker_meta, sticker_search, timestretch, video_rate, safety, transcript, target, privacy, app_lock). *(Mapped from 4 original IDs; Defects: DEF-0115; ADRs: ADR-0010, ADR-0011)*
- **`REQ-0005` (512 MB A5 Memory, Bounded Caches & Viewport Resource Discipline)**: Operate within iPad2,4 A5 512 MB RAM budget using bounded image/animation decode limits, offscreen GIF/sticker/video pause, zero full-file media buffers, and memory-warning eviction. *(Mapped from 9 original IDs; Defects: DEF-0038, DEF-0039, DEF-0040, DEF-0094, DEF-0097; ADRs: ADR-0001)*
- **`REQ-0006` (URL Scheme, SSRF & Filename Sanitization Boundary)**: Validate external URL schemes (http/https/mailto/tel/geo/whatsapp), reject private/loopback/link-local SSRF targets, and sanitize collision-safe filenames without symlink traversal. *(Mapped from 5 original IDs; Defects: DEF-0113; ADRs: ADR-0004)*
- **`REQ-0007` (Platform-Excluded Desktop Process/Shell Capabilities)**: Desktop tray/autostart/single-instance lock/Wayland clipboard/MPRIS/custom window titlebar/GitHub auto-updater are platform-excluded (X) and mapped to native iOS lifecycle, UIPasteboard, AVAudioSession, and manual IPA updates. *(Mapped from 24 original IDs; Defects: None; ADRs: ADR-0001, ADR-0007)*

### Domain: `AUTH_SESSION` (7 Requirements, 7 Open/Tracked Defects)

| ID | Priority | Title | Disposition | Legacy Maturity | Visual Parity | Tasks | Tests |
|---|---|---|---|---|---|---|---|
| `REQ-0008` | `P0` | QR Code Companion Linking & Crisp Vector Rendering | `R` | `WIRED` | `PARTIAL` | TASK-0005, TASK-0014 | TEST-0007 |
| `REQ-0009` | `P0` | Phone-Number Pairing Code Linking & Pre-Ready 515 Reconnect | `R` | `CI_VALIDATED` | `PARTIAL` | TASK-0005 | TEST-0007 |
| `REQ-0010` | `P0` | Isolated Signal & Session SQLite Storage | `R` | `CI_VALIDATED` | `NOT_APPLICABLE` | TASK-0005 | TEST-0008 |
| `REQ-0011` | `P1` | Happy Eyeballs Transport, Proxy Routing & Network Attribution | `R+` | `PARTIAL` | `PARTIAL` | TASK-0006 | TEST-0009 |
| `REQ-0012` | `P0` | Foreground Lifecycle, Generation-Guarded Reconnect & Clean Teardown | `R` | `PARTIAL` | `PARTIAL` | TASK-0007 | TEST-0010 |
| `REQ-0013` | `P1` | Explicit Unlink, Non-Destructive Session Quarantine & Start-Over | `R` | `CI_VALIDATED` | `PARTIAL` | TASK-0007 | TEST-0011 |
| `REQ-0014` | `P1` | Multi-Account Local Isolation & Switcher | `R+` | `NOT_PORTED` | `NOT_PORTED` | TASK-0008, TASK-0017 | TEST-0012 |

- **`REQ-0008` (QR Code Companion Linking & Crisp Vector Rendering)**: Link companion device via crisp vector-rendered QR code with server-aligned TTL renewal and error feedback. *(Mapped from 6 original IDs; Defects: DEF-0052; ADRs: ADR-0001)*
- **`REQ-0009` (Phone-Number Pairing Code Linking & Pre-Ready 515 Reconnect)**: Support 8-character phone-number pairing code linking, handle post-auth 515 restart reconnect seamlessly, and invalidate expired/withdrawn codes by epoch. *(Mapped from 5 original IDs; Defects: DEF-0003, DEF-0016; ADRs: ADR-0001)*
- **`REQ-0010` (Isolated Signal & Session SQLite Storage)**: Persist Noise/Signal session keys in dedicated per-account SQLite file isolated from personal message archive and diagnostic labs; verify single connection per device key. *(Mapped from 8 original IDs; Defects: DEF-0002, DEF-0060; ADRs: ADR-0004)*
- **`REQ-0011` (Happy Eyeballs Transport, Proxy Routing & Network Attribution)**: Connect via RFC 8305 Happy Eyeballs WebSocket dialer and enforce user-configured SOCKS5h/HTTP proxy (or env fallback) uniformly across signaling, media CDN, and link previews with truthful error attribution. *(Mapped from 5 original IDs; Defects: DEF-0061; ADRs: ADR-0010)*
- **`REQ-0012` (Foreground Lifecycle, Generation-Guarded Reconnect & Clean Teardown)**: Manage connect/disconnect/suspend/resume with monotonic ReconnectGenerationGuard, bounded backoff, clean worker join on background/stop, zero stale-generation action replay, and honest disconnected UI state. *(Mapped from 11 original IDs; Defects: DEF-0003, DEF-0059; ADRs: ADR-0007)*
- **`REQ-0013` (Explicit Unlink, Non-Destructive Session Quarantine & Start-Over)**: Support confirmed remote device unlink and non-destructive local session quarantine/start-over preserving existing archive unless explicitly wiped. *(Mapped from 5 original IDs; Defects: DEF-0002, DEF-0060; ADRs: ADR-0004)*
- **`REQ-0014` (Multi-Account Local Isolation & Switcher)**: Support linking multiple local WhatsApp accounts with completely isolated session DBs, archives, keys, media caches, settings, drafts, per-account mute bell, and switcher popover. *(Mapped from 11 original IDs; Defects: DEF-0052; ADRs: ADR-0004)*

### Domain: `ARCHIVE_DURABILITY` (8 Requirements, 9 Open/Tracked Defects)

| ID | Priority | Title | Disposition | Legacy Maturity | Visual Parity | Tasks | Tests |
|---|---|---|---|---|---|---|---|
| `REQ-0015` | `P0` | Keychain-Bound AEAD Encrypted Personal Archive (format=2) | `R` | `CI_VALIDATED` | `NOT_APPLICABLE` | TASK-0009 | TEST-0013 |
| `REQ-0016` | `P0` | Keychain Locked vs Missing Key Error Distinction | `R` | `CI_VALIDATED` | `PARTIAL` | TASK-0009 | TEST-0013 |
| `REQ-0017` | `P0` | Pre-Commit Single-Use Nonce Ledger & Epoch Safety | `R` | `CI_VALIDATED` | `NOT_APPLICABLE` | TASK-0009, TASK-0045 | TEST-0013, TEST-0055 |
| `REQ-0018` | `P0` | ProductionAnchor ZFLANC4 Commit-Chain & Read-Only Restore (mode=2) | `R` | `CI_VALIDATED` | `PARTIAL` | TASK-0009, TASK-0045 | TEST-0014, TEST-0055 |
| `REQ-0019` | `P0` | POSIX flock WriterLease & H04 Single-Device Writer | `R` | `CI_VALIDATED` | `NOT_APPLICABLE` | TASK-0009, TASK-0045 | TEST-0014, TEST-0056 |
| `REQ-0020` | `P0` | Streaming H03 RecoveryManifest ZFLREC4 & Truthful Rollback | `R` | `CI_VALIDATED` | `NOT_APPLICABLE` | TASK-0009, TASK-0045 | TEST-0015, TEST-0056 |
| `REQ-0021` | `P1` | Lossless Raw Protobuf/Payload Storage & Consolidated Aux Tables | `R+` | `PARTIAL` | `NOT_APPLICABLE` | TASK-0010 | TEST-0016 |
| `REQ-0096` | `P1` | Private Directory Protection, Legacy Migration & Device Store Compatibility | `R` | `PARTIAL` | `NOT_APPLICABLE` | TASK-0004, TASK-0009 | TEST-0016 |

- **`REQ-0015` (Keychain-Bound AEAD Encrypted Personal Archive (format=2))**: Encrypt local message archive per account using AES-256-GCM with HKDF-derived keys bound to iOS Keychain master secret and immutable SQLite identity header. *(Mapped from 8 original IDs; Defects: None; ADRs: ADR-0004)*
- **`REQ-0016` (Keychain Locked vs Missing Key Error Distinction)**: Distinguish transient Keychain locked/unavailable (retry without fallback) from missing key (fail closed, never degrade to plaintext or delete archive). *(Mapped from 4 original IDs; Defects: DEF-0095; ADRs: ADR-0004)*
- **`REQ-0017` (Pre-Commit Single-Use Nonce Ledger & Epoch Safety)**: Reserve unique 96-bit [epoch || counter] nonces in SQLite before encryption using 2-phase PENDING_COMMIT->CLEAN protocol so crash/failure permanently burns nonces. *(Mapped from 4 original IDs; Defects: DEF-0011; ADRs: ADR-0004, ADR-0005)*
- **`REQ-0018` (ProductionAnchor ZFLANC4 Commit-Chain & Read-Only Restore (mode=2))**: Maintain sibling ProductionAnchor (ZFLANC4) with O(1) incremental append and streaming 64-row chain verification; open uncertain/un-anchored archives strictly read-only (mode=2) and require fresh-key (mode=1) rotation for new writes. *(Mapped from 6 original IDs; Defects: DEF-0012, DEF-0014, DEF-0095; ADRs: ADR-0005)*
- **`REQ-0019` (POSIX flock WriterLease & H04 Single-Device Writer)**: Enforce single local archive writer via kernel flock(LOCK_EX|LOCK_NB) WriterLease releasing cleanly on SIGKILL; retain H04 Option A (single local writer, no remote oracle). *(Mapped from 3 original IDs; Defects: None; ADRs: ADR-0005, ADR-0008)*
- **`REQ-0020` (Streaming H03 RecoveryManifest ZFLREC4 & Truthful Rollback)**: Stage, verify, and promote archive backups via 64 KiB streaming SHA-256/HMAC RecoveryManifest (ZFLREC4), recoverable promotion.journal, and truthful rollback reporting. *(Mapped from 4 original IDs; Defects: DEF-0013, DEF-0015, DEF-0045; ADRs: ADR-0005)*
- **`REQ-0021` (Lossless Raw Protobuf/Payload Storage & Consolidated Aux Tables)**: Preserve raw protobuf/message fields inside encrypted archive rows for future backfill without field stripping, and store mutations/drafts/stickers/app-state in H01-covered SQLite tables instead of unauthenticated JSON/plists. *(Mapped from 10 original IDs; Defects: DEF-0092, DEF-0094; ADRs: ADR-0012)*
- **`REQ-0096` (Private Directory Protection, Legacy Migration & Device Store Compatibility)**: Enforce 0700 private directories without symlink traversal, migrate legacy storage layouts without overwrite, and maintain sqlite device store schema compatibility. *(Mapped from 4 original IDs; Defects: None; ADRs: ADR-0004)*

### Domain: `CHATS_NAVIGATION` (7 Requirements, 4 Open/Tracked Defects)

| ID | Priority | Title | Disposition | Legacy Maturity | Visual Parity | Tasks | Tests |
|---|---|---|---|---|---|---|---|
| `REQ-0022` | `P1` | Adaptive iPad Navigation Rail & Split View Layout | `R+` | `PARTIAL` | `FAIL` | TASK-0012, TASK-0017 | TEST-0017 |
| `REQ-0023` | `P1` | Chat List Rows, Draft/Tick/Typing Previews & Sorting | `R` | `PARTIAL` | `FAIL` | TASK-0017 | TEST-0018 |
| `REQ-0024` | `P1` | Chat List Filter Chips & Mutually Exclusive Views | `R+` | `NOT_PORTED` | `NOT_PORTED` | TASK-0017, TASK-0023 | TEST-0019 |
| `REQ-0025` | `P2` | Navigation History Back/Forward & Scroll Position Continuity | `R+` | `PARTIAL` | `FAIL` | TASK-0017 | TEST-0020 |
| `REQ-0026` | `P1` | Deep Links (wa.me, whatsapp://, invite) & Draft-Safe Prefill | `R+` | `NOT_PORTED` | `NOT_PORTED` | TASK-0024 | TEST-0021 |
| `REQ-0027` | `P1` | New Chat, New Contact & Direct Phone Number Lookup | `R` | `PARTIAL` | `FAIL` | TASK-0024 | TEST-0022 |
| `REQ-0094` | `P1` | Keep Chats Archived Preference & Authoritative App-State Sync | `R+` | `PARTIAL` | `FAIL` | TASK-0023 | TEST-0019 |

- **`REQ-0022` (Adaptive iPad Navigation Rail & Split View Layout)**: Provide persistent navigation destinations (Chats, Calls, Starred, Archived, Locked, Settings, Account switcher) with unread indicators and adaptive iPad UISplitViewController (3-pane wide / 1-pane narrow, portrait/landscape, collapsed avatar mode). *(Mapped from 11 original IDs; Defects: DEF-0050; ADRs: ADR-0003, ADR-0009)*
- **`REQ-0023` (Chat List Rows, Draft/Tick/Typing Previews & Sorting)**: Render 68pt chat rows with circular avatar (or deterministic color initials), verified title, draft badge in accent, delivery tick in preview, live typing/recording indicator, timestamp, unread pill badge, pin/mute/lock icons, sorted by pinned-then-timestamp (or draft priority). *(Mapped from 12 original IDs; Defects: DEF-0051, DEF-0056, DEF-0065; ADRs: ADR-0009)*
- **`REQ-0024` (Chat List Filter Chips & Mutually Exclusive Views)**: Filter chat list via mutually exclusive chips (All, Unread, Favorites, Groups, Archived, Locked, and up to 20 local colored Labels with unread counters) plus chat context menu (pin/mute/archive/lock/unread/delete). *(Mapped from 16 original IDs; Defects: DEF-0051, DEF-0082; ADRs: ADR-0009)*
- **`REQ-0025` (Navigation History Back/Forward & Scroll Position Continuity)**: Preserve per-chat scroll offset on send/switch, browser-like back/forward navigation stack across chats/calls/settings, and clean stack reset on account switch. *(Mapped from 4 original IDs; Defects: DEF-0050, DEF-0064; ADRs: ADR-0009)*
- **`REQ-0026` (Deep Links (wa.me, whatsapp://, invite) & Draft-Safe Prefill)**: Parse wa.me/, whatsapp://send, and chat.whatsapp.com/ links cleanly, prefill composer without auto-sending or overwriting existing drafts, gate behind App/Chat Lock, and refuse invalid links. *(Mapped from 8 original IDs; Defects: DEF-0066; ADRs: ADR-0011)*
- **`REQ-0027` (New Chat, New Contact & Direct Phone Number Lookup)**: Provide searchable New Chat modal (contacts + self-chat shortcut) and New Contact dialog with libphonenumber normalization, home-region adaptation, and optional save-to-phone. *(Mapped from 6 original IDs; Defects: None; ADRs: ADR-0009)*
- **`REQ-0094` (Keep Chats Archived Preference & Authoritative App-State Sync)**: Sync phone 'Keep chats archived' preference, single-flight archive/mute/pin/favorite mutations with backoff, and reconcile app-state snapshots cleanly without optimistic rollback leaks. *(Mapped from 9 original IDs; Defects: DEF-0051, DEF-0065; ADRs: ADR-0010)*

### Domain: `MESSAGING_CORE` (13 Requirements, 10 Open/Tracked Defects)

| ID | Priority | Title | Disposition | Legacy Maturity | Visual Parity | Tasks | Tests |
|---|---|---|---|---|---|---|---|
| `REQ-0028` | `P0` | Structured Message Bubble Layout & Visual Hierarchy | `R` | `PARTIAL` | `FAIL` | TASK-0013, TASK-0018 | TEST-0023 |
| `REQ-0029` | `P0` | Reliable Direct, Group & Self-Chat Text Send & Honest ACK | `R` | `WIRED` | `FAIL` | TASK-0018, TASK-0019 | TEST-0024 |
| `REQ-0030` | `P0` | Graphical Delivery & Read/Played Receipt Icons & Self-Chat Semantics | `R` | `PARTIAL` | `FAIL` | TASK-0013, TASK-0018 | TEST-0025 |
| `REQ-0031` | `P1` | Message Info Per-Recipient Receipts Sheet | `R+` | `NOT_PORTED` | `NOT_PORTED` | TASK-0018 | TEST-0025 |
| `REQ-0032` | `P1` | WhatsApp Text Markup, Clickable Spans & RTL/Bidi Layout | `R+` | `NOT_PORTED` | `NOT_PORTED` | TASK-0018 | TEST-0026 |
| `REQ-0033` | `P1` | Rich Composer: Multiline, Formatting, Paste Rules & Enter Toggle | `R` | `PARTIAL` | `FAIL` | TASK-0019 | TEST-0026 |
| `REQ-0034` | `P1` | Accent-Insensitive @Mention Completion, @all & Verified Resolution | `R` | `PARTIAL` | `FAIL` | TASK-0019 | TEST-0027 |
| `REQ-0035` | `P1` | Quoted Replies, Jump-to-Quoted & Private Reply in Groups | `R` | `PARTIAL` | `FAIL` | TASK-0019 | TEST-0028 |
| `REQ-0036` | `P1` | Message Editing with Original Preservation on Failure | `R` | `PARTIAL` | `FAIL` | TASK-0019 | TEST-0029 |
| `REQ-0037` | `P1` | Delete for Me, Revoke for Everyone & Multi-Delete Eligibility | `R` | `PARTIAL` | `FAIL` | TASK-0019 | TEST-0029 |
| `REQ-0038` | `P1` | Forward Picker, Review, Recipient Limits & View-Once Exclusion | `R` | `PARTIAL` | `FAIL` | TASK-0020 | TEST-0030 |
| `REQ-0039` | `P1` | Anchored Emoji Reaction Pills, Quick Bar, Click-Toggle & Reactor List | `R+` | `PARTIAL` | `FAIL` | TASK-0018, TASK-0020 | TEST-0031 |
| `REQ-0101` | `P1` | Early Event Replay, Actor-Ordered Reactions & Alias Rekeying | `R+` | `PARTIAL` | `NOT_APPLICABLE` | TASK-0018 | TEST-0031 |

- **`REQ-0028` (Structured Message Bubble Layout & Visual Hierarchy)**: Render distinct incoming/outgoing structured bubbles (72% max width in WhatsApp style, 65% in Messages style) with separated group sender header (28pt avatar + color name), reply quote block, rich content body, timestamp, status ticks outside body, and reaction pills—zero protocol/telemetry text concatenation. *(Mapped from 9 original IDs; Defects: DEF-0053; ADRs: ADR-0009)*
- **`REQ-0029` (Reliable Direct, Group & Self-Chat Text Send & Honest ACK)**: Send text messages with correlated pending->submitted->server-accepted->not-sent states, zero automatic resend on uncertain failures, and same-second monotonic ordering. *(Mapped from 10 original IDs; Defects: DEF-0093; ADRs: ADR-0009)*
- **`REQ-0030` (Graphical Delivery & Read/Played Receipt Icons & Self-Chat Semantics)**: Render clock (pending), single check (sent), double check (delivered), colored double check (read/played), and error icon in bubble footer; distinguish self-chat own-read from third-party read without faking ticks. *(Mapped from 11 original IDs; Defects: DEF-0053, DEF-0054, DEF-0065; ADRs: ADR-0009)*
- **`REQ-0031` (Message Info Per-Recipient Receipts Sheet)**: Show mini bubble preview and per-recipient Delivered/Read/Played timestamps in Message Info modal, preserving expected audience and partial-history notices. *(Mapped from 6 original IDs; Defects: DEF-0054; ADRs: ADR-0009)*
- **`REQ-0032` (WhatsApp Text Markup, Clickable Spans & RTL/Bidi Layout)**: Parse and render WhatsApp formatting (*bold*, _italic_, ~strike~, `mono`, ```block```, > quote, bullet/numbered lists), clickable URL/phone/email spans, mixed Arabic/Hebrew/Latin Bidi ordering, and single-line RTL ellipsis. *(Mapped from 11 original IDs; Defects: DEF-0104; ADRs: ADR-0011)*
- **`REQ-0033` (Rich Composer: Multiline, Formatting, Paste Rules & Enter Toggle)**: Provide rounded pill composer with multiline input, Cut/Copy/Select All/Paste (text-only paste option vs image paste), formatting toolbar/shortcuts, configurable Enter-sends vs newline, and typing indicator toggle. *(Mapped from 8 original IDs; Defects: DEF-0105; ADRs: ADR-0009)*
- **`REQ-0034` (Accent-Insensitive @Mention Completion, @all & Verified Resolution)**: Autocomplete @mentions (accent/case-insensitive), restrict @all/@everyone to authorized group admins, resolve wire PN/LID mentions to human contact names (never raw @lid/@digits), and avoid re-notifying on edit/forward. *(Mapped from 6 original IDs; Defects: DEF-0057, DEF-0105; ADRs: ADR-0011)*
- **`REQ-0035` (Quoted Replies, Jump-to-Quoted & Private Reply in Groups)**: Render quoted reply strip with accent bar, resolved sender name, and summary (neutral fallback if missing/protected); support tap-to-scroll-and-highlight original message, double-tap/menu reply, and Reply Privately from group to 1:1 chat. *(Mapped from 6 original IDs; Defects: DEF-0053, DEF-0057, DEF-0103; ADRs: ADR-0009)*
- **`REQ-0036` (Message Editing with Original Preservation on Failure)**: Edit own eligible messages with inline composer banner, server ACK confirmation, discrete 'Edited' badge, and guaranteed restoration of original text if edit fails. *(Mapped from 6 original IDs; Defects: DEF-0017; ADRs: ADR-0009)*
- **`REQ-0037` (Delete for Me, Revoke for Everyone & Multi-Delete Eligibility)**: Support Delete for Me and confirmed Delete for Everyone (only offered when all selected items are eligible), tombstone sync, and neutral deleted-message placeholder without trailing protocol flags or clickable stale media. *(Mapped from 8 original IDs; Defects: DEF-0017, DEF-0096; ADRs: ADR-0009)*
- **`REQ-0038` (Forward Picker, Review, Recipient Limits & View-Once Exclusion)**: Forward single or multi-selected eligible messages through searchable multi-recipient picker with review footer, recipient limits, no partial send on destination invalidation, and strict exclusion of view-once/locked/unsupported cards. *(Mapped from 8 original IDs; Defects: DEF-0018, DEF-0091, DEF-0111; ADRs: ADR-0009)*
- **`REQ-0039` (Anchored Emoji Reaction Pills, Quick Bar, Click-Toggle & Reactor List)**: Render anchored reaction pills below bubble with emoji+count, 6-emoji quick bar + full emoji picker, tap-existing-pill to toggle own reaction (#1318), reactor popover list, and per-actor ordering barrier on remove. *(Mapped from 9 original IDs; Defects: DEF-0053, DEF-0055; ADRs: ADR-0009)*
- **`REQ-0101` (Early Event Replay, Actor-Ordered Reactions & Alias Rekeying)**: Buffer and replay out-of-order reactions/receipts/edits by canonical sender+message ID with monotonic age pruning, per-actor ordering barrier, and PN/LID rekeying. *(Mapped from 10 original IDs; Defects: DEF-0055; ADRs: ADR-0010)*

### Domain: `HISTORY_SEARCH_DRAFTS` (9 Requirements, 4 Open/Tracked Defects)

| ID | Priority | Title | Disposition | Legacy Maturity | Visual Parity | Tasks | Tests |
|---|---|---|---|---|---|---|---|
| `REQ-0040` | `P0` | Initial Bulk History Sync & Diagnostics | `R` | `PARTIAL` | `FAIL` | TASK-0021 | TEST-0032 |
| `REQ-0041` | `P0` | Archive Keyset Pagination & Explicit On-Demand Phone History | `R` | `PARTIAL` | `FAIL` | TASK-0021 | TEST-0032 |
| `REQ-0042` | `P1` | Per-Account/Per-Chat Durable Drafts, Undo/Redo & Refused Recovery | `R+` | `PARTIAL` | `FAIL` | TASK-0022 | TEST-0033 |
| `REQ-0043` | `P1` | Multi-Message Selection Mode & Formatted Transcript Copy | `R+` | `NOT_PORTED` | `NOT_PORTED` | TASK-0020 | TEST-0034 |
| `REQ-0044` | `P1` | Global & In-Chat Search with Calendar Day Filter | `R+` | `PARTIAL` | `FAIL` | TASK-0022 | TEST-0035 |
| `REQ-0045` | `P1` | Starred Messages Collection & Sync Recovery | `R+` | `PARTIAL` | `FAIL` | TASK-0023 | TEST-0036 |
| `REQ-0046` | `P1` | Pinned Messages Banner, 3-Pin Cap, Synced Restore & Expiry | `R+` | `NOT_PORTED` | `NOT_PORTED` | TASK-0023 | TEST-0036 |
| `REQ-0047` | `P1` | Unread Divider, Unread Mention Jump, Floating Date & Scroll-to-Bottom | `R+` | `NOT_PORTED` | `NOT_PORTED` | TASK-0018, TASK-0022 | TEST-0023 |
| `REQ-0102` | `P1` | Controlled Older-History Prefetch Queue & Poll History Backoff | `R+` | `PARTIAL` | `NOT_APPLICABLE` | TASK-0021 | TEST-0032 |

- **`REQ-0040` (Initial Bulk History Sync & Diagnostics)**: Ingest initial WhatsApp history chunks without dropping queues, classify messages accurately (skip album/motion/HD children, emit Unsupported only for visible unknown non-empty payloads), and report truthful sync progress. *(Mapped from 11 original IDs; Defects: DEF-0062; ADRs: ADR-0004)*
- **`REQ-0041` (Archive Keyset Pagination & Explicit On-Demand Phone History)**: Page local archive backward smoothly on scroll with stable anchor; request older history from online phone with per-chat bounded prefetch/backoff, non-empty/first-message fallback, and truthful empty/unavailable status (never silent answered=true). *(Mapped from 13 original IDs; Defects: DEF-0038, DEF-0062; ADRs: ADR-0004)*
- **`REQ-0042` (Per-Account/Per-Chat Durable Drafts, Undo/Redo & Refused Recovery)**: Persist text drafts per account+chat in encrypted archive (locked-chat protected), isolate undo/redo per chat, preserve draft when discarding staged attachments (#1279), and restore refused sends without clobbering newer typed text. *(Mapped from 7 original IDs; Defects: DEF-0063, DEF-0082; ADRs: ADR-0012)*
- **`REQ-0043` (Multi-Message Selection Mode & Formatted Transcript Copy)**: Support multi-message selection (toggle, range Shift-click/drag, auto-scroll, delete/forward/star eligibility, preserve selection mode on last deselect) and copy formatted WhatsApp transcripts preserving graphemes, quotes, markers, and reactions. *(Mapped from 18 original IDs; Defects: DEF-0091; ADRs: ADR-0011)*
- **`REQ-0044` (Global & In-Chat Search with Calendar Day Filter)**: Search saved non-locked messages globally (sidebar) and per-chat (docked/overlay search pane) with calendar date filter, highlighted snippets, pagination without silent truncation, and jump-to-message. *(Mapped from 4 original IDs; Defects: DEF-0073; ADRs: ADR-0009)*
- **`REQ-0045` (Starred Messages Collection & Sync Recovery)**: Star/unstar messages with discrete footer star icon, recover stars from synced history, list newest-first in Starred view (excluding locked chats), and jump to source message. *(Mapped from 8 original IDs; Defects: DEF-0073; ADRs: ADR-0009)*
- **`REQ-0046` (Pinned Messages Banner, 3-Pin Cap, Synced Restore & Expiry)**: Pin up to 3 messages per chat (reject 4th without silent overwrite), show cycling pin banner with jump-to-message, restore synced pins (#1284), emit pin event notices, and clear expired/deleted pins. *(Mapped from 11 original IDs; Defects: DEF-0064; ADRs: ADR-0009)*
- **`REQ-0047` (Unread Divider, Unread Mention Jump, Floating Date & Scroll-to-Bottom)**: Render unread divider above first unread message, floating sticky date pill on scroll, unread mention badge/jump (even in muted groups), and jump-to-bottom button. *(Mapped from 3 original IDs; Defects: DEF-0064; ADRs: ADR-0009)*
- **`REQ-0102` (Controlled Older-History Prefetch Queue & Poll History Backoff)**: Prioritize focused/pinned/recent unarchived chats for bounded background older-history & poll-vote history requests with active phone-job serialization and exponential backoff. *(Mapped from 8 original IDs; Defects: DEF-0062; ADRs: ADR-0010)*

### Domain: `GROUPS_CONTACTS` (7 Requirements, 6 Open/Tracked Defects)

| ID | Priority | Title | Disposition | Legacy Maturity | Visual Parity | Tasks | Tests |
|---|---|---|---|---|---|---|---|
| `REQ-0048` | `P0` | Address-Book Contact Directory & Consistent Name Precedence | `R` | `PARTIAL` | `FAIL` | TASK-0024 | TEST-0037 |
| `REQ-0049` | `P1` | Profile Pictures (Contacts, Groups, Self) & Bounded Avatar Cache | `R` | `PARTIAL` | `FAIL` | TASK-0024 | TEST-0037 |
| `REQ-0050` | `P1` | Contact & Group Info Panel, Shared Tabs & Common Groups | `R+` | `NOT_PORTED` | `NOT_PORTED` | TASK-0025 | TEST-0038 |
| `REQ-0051` | `P1` | 2-Step Group Creation & Group Admin/Invite Link Controls | `R+` | `PARTIAL` | `FAIL` | TASK-0025 | TEST-0038 |
| `REQ-0052` | `P1` | Disappearing Messages Timer Sync & Event Notices | `R` | `PARTIAL` | `FAIL` | TASK-0025 | TEST-0039 |
| `REQ-0053` | `P2` | Received Broadcast Routing & Non-Sendable Channel/Status Boundaries | `R+` | `PARTIAL` | `FAIL` | TASK-0025 | TEST-0039 |
| `REQ-0093` | `P2` | Channel Metadata, Newsletter Pictures & Bot Reply Formatting | `R+` | `NOT_PORTED` | `NOT_PORTED` | TASK-0025 | TEST-0039 |

- **`REQ-0048` (Address-Book Contact Directory & Consistent Name Precedence)**: Maintain verified PN/LID contact directory (merging aliases safely), enforce address-book name precedence over push name across chats/mentions/replies/notifications, and never leak raw @lid/hex IDs. *(Mapped from 15 original IDs; Defects: DEF-0057; ADRs: ADR-0009)*
- **`REQ-0049` (Profile Pictures (Contacts, Groups, Self) & Bounded Avatar Cache)**: Fetch, cache, and invalidate authorized profile pictures (preview & full) for contacts, groups, and self with stale-while-revalidate and fallback to deterministic colored initials. *(Mapped from 5 original IDs; Defects: DEF-0058; ADRs: ADR-0009)*
- **`REQ-0050` (Contact & Group Info Panel, Shared Tabs & Common Groups)**: Provide docked/pushed Info panel showing avatar, editable name/subject/description/photo, mute/lock/timer/block/clear/delete/export actions, shared Media/Docs/Links tabs, and groups in common. *(Mapped from 11 original IDs; Defects: DEF-0083; ADRs: ADR-0009)*
- **`REQ-0051` (2-Step Group Creation & Group Admin/Invite Link Controls)**: Implement 2-step New Group flow (member picker + subject/photo), group member add/remove/promote/demote with authority checks, locked-info & announce-only toggles, leave group, and invite link preview/copy/reset/join. *(Mapped from 25 original IDs; Defects: DEF-0083, DEF-0085; ADRs: ADR-0009)*
- **`REQ-0052` (Disappearing Messages Timer Sync & Event Notices)**: Configure chat disappearing timers (Off/24h/7d/90d) with real server sync, pending/saving state, truthful readback (never optimistic local-only success), and system notices in transcript. *(Mapped from 10 original IDs; Defects: DEF-0084; ADRs: ADR-0009)*
- **`REQ-0053` (Received Broadcast Routing & Non-Sendable Channel/Status Boundaries)**: Store incoming broadcast messages in sender chat and retain original list for receipt routing; preserve non-sendable channel/meta-ai/status classification boundaries. *(Mapped from 6 original IDs; Defects: DEF-0107; ADRs: ADR-0004)*
- **`REQ-0093` (Channel Metadata, Newsletter Pictures & Bot Reply Formatting)**: Handle newsletter/channel preview/full pictures separately from user avatars and format AI/bot rich replies (fenced code, tables, formulas, image alt) cleanly or as explicit Unsupported. *(Mapped from 6 original IDs; Defects: DEF-0058, DEF-0083; ADRs: ADR-0009)*

### Domain: `MEDIA_IMAGES_VIDEO_DOCS` (8 Requirements, 9 Open/Tracked Defects)

| ID | Priority | Title | Disposition | Legacy Maturity | Visual Parity | Tasks | Tests |
|---|---|---|---|---|---|---|---|
| `REQ-0054` | `P0` | Bounded File-Backed Media Transport (>32 MiB) & Cancel/Progress | `R` | `CI_VALIDATED` | `PARTIAL` | TASK-0026 | TEST-0040 |
| `REQ-0055` | `P1` | Image Format Matrix, Compatible JPEG Conversion & HEIC/RAW Fallback | `R` | `CI_VALIDATED` | `PARTIAL` | TASK-0026 | TEST-0041 |
| `REQ-0056` | `P1` | Protocol & Loose Media Album Grouping & Pause Splitting | `R+` | `NOT_PORTED` | `NOT_PORTED` | TASK-0027 | TEST-0042 |
| `REQ-0057` | `P1` | Inline Attachment Staging Strip, View-Once Photo & Non-Destructive Image Editor | `R+` | `PARTIAL` | `FAIL` | TASK-0027 | TEST-0042 |
| `REQ-0058` | `P1` | Full-Window Media Viewer with Filmstrip, Zoom & Group Sender Header | `R` | `NOT_PORTED` | `NOT_PORTED` | TASK-0027 | TEST-0043 |
| `REQ-0059` | `P1` | In-Place Video & Round PTV Playback with Speed/Seek/Poster | `R` | `PARTIAL` | `FAIL` | TASK-0028 | TEST-0043 |
| `REQ-0060` | `P1` | Documents Card, 2-Line Name Wrap, Page Count & Open-In Ownership | `R` | `PARTIAL` | `FAIL` | TASK-0028 | TEST-0044 |
| `REQ-0061` | `P1` | Per-Category Media Cache Budget, Safe Eviction & Delete Cleanup | `R` | `PARTIAL` | `FAIL` | TASK-0026, TASK-0035 | TEST-0040 |

- **`REQ-0054` (Bounded File-Backed Media Transport (>32 MiB) & Cancel/Progress)**: Stream media uploads/downloads via file descriptors with length-aware deadlines, checked disk reserve, real progress/ETA, cancellation, hash/length verification, and expired-media phone re-upload request—no arbitrary 32 MiB product cap. *(Mapped from 18 original IDs; Defects: DEF-0019, DEF-0020, DEF-0093, DEF-0097; ADRs: ADR-0001)*
- **`REQ-0055` (Image Format Matrix, Compatible JPEG Conversion & HEIC/RAW Fallback)**: Preserve JPEG original bytes/dimensions; convert PNG/WebP/BMP/TIFF to compatible JPEG; route HEIC/HEIF/RAW to Document fallback preserving original bytes. *(Mapped from 10 original IDs; Defects: None; ADRs: ADR-0001)*
- **`REQ-0056` (Protocol & Loose Media Album Grouping & Pause Splitting)**: Group protocol-parented albums and consecutive loose photos/videos (<=10 items, same sender/day/caption/quote, split on sender pause #1292) into multi-tile grids with per-item reply/react/forward/delete and Save All. *(Mapped from 6 original IDs; Defects: DEF-0102; ADRs: ADR-0009)*
- **`REQ-0057` (Inline Attachment Staging Strip, View-Once Photo & Non-Destructive Image Editor)**: Provide inline 56pt attachment staging strip (add/remove/reorder, caption+quote on first, single-photo view-once toggle) and full-window non-destructive 8-handle crop + 90-deg rotate editor. *(Mapped from 12 original IDs; Defects: DEF-0063, DEF-0087, DEF-0108; ADRs: ADR-0009)*
- **`REQ-0058` (Full-Window Media Viewer with Filmstrip, Zoom & Group Sender Header)**: Provide full-screen photo/video viewer with zoom/pan/1:1/fit, bottom album thumbnail filmstrip, group sender display name (#1038), motion-photo toggle, video controls, and save/copy/share. *(Mapped from 9 original IDs; Defects: DEF-0087; ADRs: ADR-0009)*
- **`REQ-0059` (In-Place Video & Round PTV Playback with Speed/Seek/Poster)**: Render MP4 video & circular PTV video notes with genuine poster, duration, inline silent/unmuted play, seek, speed toggle, and expanded playback; fallback MOV/WebM/MKV/AVI to Document. *(Mapped from 13 original IDs; Defects: DEF-0086; ADRs: ADR-0009)*
- **`REQ-0060` (Documents Card, 2-Line Name Wrap, Page Count & Open-In Ownership)**: Preserve original document bytes/MIME/filename, render structured document card with 2-line filename wrap (#1308), size/page-count metadata, Save As, and UIDocumentInteractionController Open-In with strict controller ownership cleanup. *(Mapped from 9 original IDs; Defects: DEF-0088; ADRs: ADR-0009)*
- **`REQ-0061` (Per-Category Media Cache Budget, Safe Eviction & Delete Cleanup)**: Track storage totals by category (images/videos/stickers/other), enforce cache eviction and delete/revoke file cleanup without deleting shared or user-exported files, and recover missing cache files without restart. *(Mapped from 8 original IDs; Defects: DEF-0089; ADRs: ADR-0004)*

### Domain: `VOICE_AUDIO_STICKERS_GIFS` (9 Requirements, 6 Open/Tracked Defects)

| ID | Priority | Title | Disposition | Legacy Maturity | Visual Parity | Tasks | Tests |
|---|---|---|---|---|---|---|---|
| `REQ-0062` | `P1` | Ordinary Audio Playback & Document Fallback | `R` | `PARTIAL` | `FAIL` | TASK-0028 | TEST-0045 |
| `REQ-0063` | `P0` | PTT Voice Recording (300s Cap), Ogg/Opus 48kHz & Measured 64-Bar Waveform | `R` | `PARTIAL` | `FAIL` | TASK-0028 | TEST-0045 |
| `REQ-0064` | `P1` | WSOLA Pitch-Preserving Speed (1x/1.5x/2x) & Cross-Chat Voice Bar | `R+` | `NOT_PORTED` | `NOT_PORTED` | TASK-0028 | TEST-0045 |
| `REQ-0065` | `P1` | Unified 3-Tab Emoji, GIF & Sticker Picker with CLDR Search | `R+` | `NOT_PORTED` | `NOT_PORTED` | TASK-0029 | TEST-0046 |
| `REQ-0066` | `P1` | Sticker Shelves, Bidirectional Favorite Sync & Recent Removal | `R` | `PARTIAL` | `FAIL` | TASK-0029 | TEST-0046 |
| `REQ-0067` | `P1` | Autonomous Sticker Import (.wastickers/Signal/Photos), Sticker Maker & Viewer | `R` | `PARTIAL` | `FAIL` | TASK-0029 | TEST-0046 |
| `REQ-0068` | `P1` | Animated WebP Playback & Explicit Lottie Fallback (MED-14) | `F` | `PARTIAL` | `FAIL` | TASK-0029 | TEST-0046 |
| `REQ-0095` | `P2` | GIPHY API Key Configuration & Controlled GIF Media Fetch | `R+` | `NOT_PORTED` | `NOT_PORTED` | TASK-0029 | TEST-0046 |
| `REQ-0099` | `P1` | Sticker Import Pipeline (.wastickers, Signal Packs, Animated APNG/GIF->WebP) | `R+` | `PARTIAL` | `FAIL` | TASK-0029 | TEST-0046 |

- **`REQ-0062` (Ordinary Audio Playback & Document Fallback)**: Play MP3/M4A/AAC/AMR/OGG audio messages with duration/metadata; route WAV/FLAC/AIFF/WMA to original Document pipeline. *(Mapped from 6 original IDs; Defects: DEF-0109; ADRs: ADR-0009)*
- **`REQ-0063` (PTT Voice Recording (300s Cap), Ogg/Opus 48kHz & Measured 64-Bar Waveform)**: Record PTT voice messages up to 300s with explicit send/cancel/discard, encode mono 48kHz Ogg/Opus, cap decode at 3600s against decompression bombs, and compute/render genuine 64-bar PCM16 waveforms. *(Mapped from 13 original IDs; Defects: DEF-0097, DEF-0109; ADRs: ADR-0001)*
- **`REQ-0064` (WSOLA Pitch-Preserving Speed (1x/1.5x/2x) & Cross-Chat Voice Bar)**: Support pitch-preserving WSOLA 1x/1.5x/2x playback speed, per-chat/global voice speed preference, AVAudioSession interruption/ducking, and persistent 44pt mini voice bar across chat switches. *(Mapped from 6 original IDs; Defects: DEF-0086; ADRs: ADR-0011)*
- **`REQ-0065` (Unified 3-Tab Emoji, GIF & Sticker Picker with CLDR Search)**: Provide unified composer picker (Emoji categories + recent + CLDR keyword search #1044; GIFs trending/search/pagination + offscreen pause + GIPHY key error state; Stickers 5 shelves) plus full Reaction emoji picker. *(Mapped from 9 original IDs; Defects: DEF-0069; ADRs: ADR-0009)*
- **`REQ-0066` (Sticker Shelves, Bidirectional Favorite Sync & Recent Removal)**: Implement Recent (synced + phone recent removal), Favorites (bidirectional FAVORITE_STICKER sync), Received (deduplicated excluding locked/recent/favorites), Local/Imported Packs, and Add shelves. *(Mapped from 13 original IDs; Defects: DEF-0067; ADRs: ADR-0012)*
- **`REQ-0067` (Autonomous Sticker Import (.wastickers/Signal/Photos), Sticker Maker & Viewer)**: Replace helper-dependent document picker with autonomous app-owned inbox + Photo Library + .wastickers/Signal import, Sticker Maker (crop, transparency, WebP EXIF emoji/pack metadata), pack share/delete, and enlarged sticker viewer with pack/publisher (#1319). *(Mapped from 11 original IDs; Defects: DEF-0068, DEF-0069; ADRs: ADR-0014)*
- **`REQ-0068` (Animated WebP Playback & Explicit Lottie Fallback (MED-14))**: Decode and animate WebP stickers with bounded memory and offscreen pause; render explicit fallback placeholder for Lottie (.was) stickers without misrouting to libwebp. *(Mapped from 7 original IDs; Defects: DEF-0021, DEF-0022; ADRs: ADR-0001)*
- **`REQ-0095` (GIPHY API Key Configuration & Controlled GIF Media Fetch)**: Allow optional user-configured GIPHY API key in Settings (or build-time fallback), fetch trending/search GIF pages with explicit bad-key errors and offscreen animation pause. *(Mapped from 4 original IDs; Defects: DEF-0069; ADRs: ADR-0009)*
- **`REQ-0099` (Sticker Import Pipeline (.wastickers, Signal Packs, Animated APNG/GIF->WebP))**: Import .wastickers ZIPs and Signal encrypted sticker packs with zip-bomb/inflated-byte caps, convert static/APNG/GIF images to <=512px WebP with 100KiB ladder and EXIF metadata. *(Mapped from 20 original IDs; Defects: DEF-0067, DEF-0068; ADRs: ADR-0014)*

### Domain: `RICH_CONTENT` (7 Requirements, 5 Open/Tracked Defects)

| ID | Priority | Title | Disposition | Legacy Maturity | Visual Parity | Tasks | Tests |
|---|---|---|---|---|---|---|---|
| `REQ-0069` | `P1` | Debounced Link Previews with Server Privacy Check & SSRF Guard | `R+` | `PARTIAL` | `FAIL` | TASK-0030 | TEST-0047 |
| `REQ-0070` | `P2` | Motion Photos Paired Still+Video Playback | `R+` | `PARTIAL` | `FAIL` | TASK-0030 | TEST-0047 |
| `REQ-0071` | `P1` | Static Locations, Local Coordinate Parser & Live-Location Fallback | `F` | `PARTIAL` | `FAIL` | TASK-0030 | TEST-0047 |
| `REQ-0072` | `P2` | Shared Contact Cards (vCard / Contact Array) | `R+` | `PARTIAL` | `FAIL` | TASK-0030 | TEST-0047 |
| `REQ-0073` | `P1` | Polls Creation, Ballot Voting, Withdrawal & Voter Results Sheet | `R+` | `PARTIAL` | `FAIL` | TASK-0030 | TEST-0047 |
| `REQ-0074` | `P1` | Interactive Business Cards, Grouped Lists, Carousels & Unsupported Markers | `F` | `PARTIAL` | `FAIL` | TASK-0030 | TEST-0047 |
| `REQ-0100` | `P1` | Link Preview Privacy Setting Recovery & Regular Snapshot Sync | `R+` | `NOT_PORTED` | `NOT_PORTED` | TASK-0030 | TEST-0047 |

- **`REQ-0069` (Debounced Link Previews with Server Privacy Check & SSRF Guard)**: Fetch first-URL preview only when server privacy setting permits, debounce composer edits, support cancel/dismiss, block local/private-IP SSRF, and render structured thumbnail+title+domain card. *(Mapped from 11 original IDs; Defects: DEF-0110; ADRs: ADR-0009)*
- **`REQ-0070` (Motion Photos Paired Still+Video Playback)**: Render incoming motion photo badge, download paired video clip on demand, toggle inline/viewer playback cleanly, and preserve still fallback on failure. *(Mapped from 5 original IDs; Defects: DEF-0086; ADRs: ADR-0009)*
- **`REQ-0071` (Static Locations, Local Coordinate Parser & Live-Location Fallback)**: Parse Google/Apple/OSM URLs, geo: URIs, and coordinates locally (no map fetch/short-link guess), preview before send, render incoming location cards with open-map action, and display 'newer on phone' fallback for live locations. *(Mapped from 9 original IDs; Defects: DEF-0111; ADRs: ADR-0011)*
- **`REQ-0072` (Shared Contact Cards (vCard / Contact Array))**: Parse bounded vCard / contact-array messages safely, render structured contact card with save/message actions, and support sending contact cards. *(Mapped from 3 original IDs; Defects: DEF-0111; ADRs: ADR-0009)*
- **`REQ-0073` (Polls Creation, Ballot Voting, Withdrawal & Voter Results Sheet)**: Create polls (question, options, single/multi choice), vote/withdraw cleanly (fixing empty-hash delimiter bug), render interactive ballot card + results sheet with voter names/times & incomplete-history notice. *(Mapped from 17 original IDs; Defects: DEF-0078, DEF-0079; ADRs: ADR-0009)*
- **`REQ-0074` (Interactive Business Cards, Grouped Lists, Carousels & Unsupported Markers)**: Render structured interactive cards (image/body/footer/buttons), support quick replies (preserving option ID + quote), grouped list dialog, local copy-code, horizontal carousels, and explicit neutral Unsupported markers for commerce/orders/payments/events. *(Mapped from 30 original IDs; Defects: DEF-0092, DEF-0111; ADRs: ADR-0009)*
- **`REQ-0100` (Link Preview Privacy Setting Recovery & Regular Snapshot Sync)**: Default link previews to disabled until Regular app-state snapshot confirms server privacy preference; ignore stale generations and storage failures safely. *(Mapped from 4 original IDs; Defects: DEF-0110; ADRs: ADR-0010)*

### Domain: `CALLS_VOIP` (4 Requirements, 20 Open/Tracked Defects)

| ID | Priority | Title | Disposition | Legacy Maturity | Visual Parity | Tasks | Tests |
|---|---|---|---|---|---|---|---|
| `REQ-0075` | `P0` | 1:1 Voice & Video Call Signaling, FSM & Audio/Video Media Pipeline | `R+` | `CI_VALIDATED` | `FAIL` | TASK-0031 | TEST-0048 |
| `REQ-0076` | `P1` | Safe Camera Capture, Switch Rollback, Orientation & Adaptive Bitrate | `R+` | `PARTIAL` | `FAIL` | TASK-0031 | TEST-0048 |
| `REQ-0077` | `P1` | Group Call Join, Participant Tiles, Device Picker & Minimized Call Strip | `R+` | `PARTIAL` | `FAIL` | TASK-0032 | TEST-0048 |
| `REQ-0078` | `P1` | Dedicated Calls Tab, In-Chat Call Bubbles & Call Links | `R+` | `PARTIAL` | `FAIL` | TASK-0032 | TEST-0048 |

- **`REQ-0075` (1:1 Voice & Video Call Signaling, FSM & Audio/Video Media Pipeline)**: Support 1:1 incoming/outgoing voice & video calls via canonical ZFLVoipState FSM, generation-guarded commands, Opus 16kHz + PLC + AVAudioSessionModeVoiceChat, and VideoToolbox H.264 Baseline 3.1 + 4-slot ZFLVoipDecoderPool. *(Mapped from 28 original IDs; Defects: DEF-0023, DEF-0024, DEF-0025, DEF-0026, DEF-0028, DEF-0029, DEF-0030, DEF-0031, DEF-0032, DEF-0033, DEF-0034, DEF-0035, DEF-0036, DEF-0037, DEF-0049, DEF-0098, DEF-0099, DEF-0100; ADRs: ADR-0001)*
- **`REQ-0076` (Safe Camera Capture, Switch Rollback, Orientation & Adaptive Bitrate)**: Coordinate camera & VTCompressionSession startup/rollback, preserve working camera input on failed switch, enforce top fps within A5 H.264 capability, and adapt bitrate across 480p/540p/720p tiers (replacing fixed 352x288). *(Mapped from 10 original IDs; Defects: DEF-0099; ADRs: ADR-0011)*
- **`REQ-0077` (Group Call Join, Participant Tiles, Device Picker & Minimized Call Strip)**: Render full call surface (ringing, 1:1 with self-PiP, group participant tiles with speaking/mute/hand-raise, mic/speaker/camera picker) and minimized persistent bottom call strip when navigating away. *(Mapped from 12 original IDs; Defects: DEF-0027, DEF-0101; ADRs: ADR-0009)*
- **`REQ-0078` (Dedicated Calls Tab, In-Chat Call Bubbles & Call Links)**: Provide dedicated Calls tab (All/Missed filter, start/join call link) + structured in-chat call-log bubbles with unified persisted store; preserve target-only Call Link creation subject to T26 qualification. *(Mapped from 11 original IDs; Defects: DEF-0101; ADRs: ADR-0009)*

### Domain: `PRIVACY_LOCK_NOTIFICATIONS` (4 Requirements, 4 Open/Tracked Defects)

| ID | Priority | Title | Disposition | Legacy Maturity | Visual Parity | Tasks | Tests |
|---|---|---|---|---|---|---|---|
| `REQ-0079` | `P1` | 7 Server Privacy Categories & Blocked Contacts Manager | `R+` | `NOT_PORTED` | `NOT_PORTED` | TASK-0033 | TEST-0049 |
| `REQ-0080` | `P1` | Local Chat Lock Folder & Locked Content Redaction | `R+` | `PARTIAL` | `FAIL` | TASK-0033 | TEST-0049 |
| `REQ-0081` | `P1` | Local App Lock Screen, Auto-Lock & Destructive Forgot-Password Flow | `R+` | `NOT_PORTED` | `NOT_PORTED` | TASK-0033 | TEST-0049 |
| `REQ-0082` | `P1` | Privacy-Safe Local Notifications, Redaction & iOS 9.3.5 Boundary | `R` | `PARTIAL` | `PARTIAL` | TASK-0034 | TEST-0049 |

- **`REQ-0079` (7 Server Privacy Categories & Blocked Contacts Manager)**: Fetch, display, and update all 7 WhatsApp server privacy settings (Last Seen, Online, Profile Photo, About, Group Add, Read Receipts, Call Add) with pending/readback states, plus dedicated Blocked Contacts list & block/unblock sync. *(Mapped from 8 original IDs; Defects: DEF-0080; ADRs: ADR-0011)*
- **`REQ-0080` (Local Chat Lock Folder & Locked Content Redaction)**: Protect locked chats behind salted PBKDF2 local code, re-lock on folder leave, and strictly exclude locked chats from global search, exports, starred list, received sticker shelves, and notification previews. *(Mapped from 10 original IDs; Defects: DEF-0081; ADRs: ADR-0004)*
- **`REQ-0081` (Local App Lock Screen, Auto-Lock & Destructive Forgot-Password Flow)**: Implement independent App Lock (salted slow verifier, manual/start/idle auto-lock, exponential wrong-password delay, stop playback & discard voice recording on lock, hide all UI & notifications, confirmed unlink-only forgot-password). *(Mapped from 13 original IDs; Defects: DEF-0106; ADRs: ADR-0011)*
- **`REQ-0082` (Privacy-Safe Local Notifications, Redaction & iOS 9.3.5 Boundary)**: Deliver foreground/local alerts honoring per-account/per-chat mute, 10-minute repeat throttle (mention override), strict content redaction when enabled or locked, click-to-message jump, and honest iOS 9.3.5 background/APNs boundary. *(Mapped from 14 original IDs; Defects: DEF-0059, DEF-0114; ADRs: ADR-0007)*

### Domain: `SETTINGS_THEMES_I18N` (6 Requirements, 4 Open/Tracked Defects)

| ID | Priority | Title | Disposition | Legacy Maturity | Visual Parity | Tasks | Tests |
|---|---|---|---|---|---|---|---|
| `REQ-0083` | `P1` | Searchable 8-Section Settings & Durable Settings Migration | `R+` | `NOT_PORTED` | `NOT_PORTED` | TASK-0035 | TEST-0050 |
| `REQ-0084` | `P1` | 21-Role Semantic Palette, Built-In Presets, Custom Themes & Wallpaper | `R+` | `PARTIAL` | `FAIL` | TASK-0012, TASK-0035 | TEST-0050 |
| `REQ-0085` | `P1` | Account Profile (Photo, Display Name, About) & Linked Devices List | `R+` | `PARTIAL` | `FAIL` | TASK-0035 | TEST-0050 |
| `REQ-0086` | `P1` | Safe Streaming Chat Export (UTF-8 Text + Optional Media Archive) | `R+` | `PARTIAL` | `FAIL` | TASK-0036 | TEST-0051 |
| `REQ-0087` | `P2` | English UI Mandate, Locale Time/Date Formatting & Bundled Fonts/Icons | `R` | `PARTIAL` | `FAIL` | TASK-0012, TASK-0035 | TEST-0050 |
| `REQ-0098` | `P1` | Files, Cache, Download Folder & Log Management in Settings | `R+` | `PARTIAL` | `FAIL` | TASK-0035 | TEST-0050 |

- **`REQ-0083` (Searchable 8-Section Settings & Durable Settings Migration)**: Provide searchable Settings across 8 clean sections (Appearance, Chats, Notifications, Privacy, System, Account, Files, About) persisted in versioned JSON with obsolete-field migration—separating user settings from technical diagnostics. *(Mapped from 6 original IDs; Defects: DEF-0056, DEF-0071; ADRs: ADR-0009)*
- **`REQ-0084` (21-Role Semantic Palette, Built-In Presets, Custom Themes & Wallpaper)**: Support Default Dark/Light, Messages Dark/Light, curated presets, custom JSON theme palettes with invalid-file fallback, WCAG AA contrast, and solid/doodle-SVG/custom-image chat wallpaper. *(Mapped from 13 original IDs; Defects: DEF-0050; ADRs: ADR-0009)*
- **`REQ-0085` (Account Profile (Photo, Display Name, About) & Linked Devices List)**: Display and edit own profile picture, display name, and About text with server ACK/partial-pending states, non-overlapping responsive layout (#1307), and real linked devices list. *(Mapped from 4 original IDs; Defects: DEF-0056, DEF-0070; ADRs: ADR-0009)*
- **`REQ-0086` (Safe Streaming Chat Export (UTF-8 Text + Optional Media Archive))**: Export eligible unlocked chat history cleanly via cancellable streaming job to UTF-8 text (UTC timestamps, senders, captions) + optional downloaded media ZIP with plaintext warning and view-once/locked exclusion. *(Mapped from 12 original IDs; Defects: DEF-0072; ADRs: ADR-0009)*
- **`REQ-0087` (English UI Mandate, Locale Time/Date Formatting & Bundled Fonts/Icons)**: Provide complete, consistent English UI strings (zero raw protocol/debug tokens) with locale-aware 12/24h time & date formatting, bundled Inter/Lucide/Noto assets (zero GPL sounds), and explicit scope disposition for multi-language PO bundles. *(Mapped from 6 original IDs; Defects: DEF-0112; ADRs: ADR-0003)*
- **`REQ-0098` (Files, Cache, Download Folder & Log Management in Settings)**: Display per-category storage stats in Settings > Files, select/validate download destination, clear bounded media cache safely, and access redacted diagnostic logs. *(Mapped from 5 original IDs; Defects: DEF-0071, DEF-0089; ADRs: ADR-0009)*

### Domain: `ACCESSIBILITY_ERGONOMICS` (2 Requirements, 1 Open/Tracked Defects)

| ID | Priority | Title | Disposition | Legacy Maturity | Visual Parity | Tasks | Tests |
|---|---|---|---|---|---|---|---|
| `REQ-0088` | `P1` | VoiceOver Labels, Stable Element IDs, Announcements & Focus Return | `R+` | `NOT_PORTED` | `NOT_PORTED` | TASK-0037 | TEST-0053 |
| `REQ-0089` | `P2` | iPad Hardware Keyboard Shortcuts & Responsive Orientation | `R+` | `NOT_PORTED` | `NOT_PORTED` | TASK-0037 | TEST-0053 |

- **`REQ-0088` (VoiceOver Labels, Stable Element IDs, Announcements & Focus Return)**: Expose accurate UIAccessibility labels/values/traits on every bubble/album/control (redacted when locked), preserve VoiceOver focus on message arrival/deletion/modal close, and announce status changes without stealing focus. *(Mapped from 19 original IDs; Defects: DEF-0090; ADRs: ADR-0003)*
- **`REQ-0089` (iPad Hardware Keyboard Shortcuts & Responsive Orientation)**: Implement UIKeyCommand shortcuts (Cmd+F/Shift+F/K/N/Shift+L/Shift+A/1-9/Up/Down/Esc/?) with Shortcuts overlay and fluid portrait/landscape iPad ergonomics. *(Mapped from 4 original IDs; Defects: DEF-0090, DEF-0111; ADRs: ADR-0009)*

### Domain: `PACKAGING_QUALIFICATION` (4 Requirements, 18 Open/Tracked Defects)

| ID | Priority | Title | Disposition | Legacy Maturity | Visual Parity | Tasks | Tests |
|---|---|---|---|---|---|---|---|
| `REQ-0090` | `P0` | Dual-IPA Build Separation (Normal vs SSH), SBOM & License Clearance | `R` | `CI_VALIDATED` | `NOT_APPLICABLE` | TASK-0040 | TEST-0050 |
| `REQ-0091` | `P1` | Redacted User Log Export & Synthetic Offline Tour Harness | `R+` | `PARTIAL` | `PARTIAL` | TASK-0041 | TEST-0054 |
| `REQ-0092` | `P0` | Authorized Physical iPad2,4 A5 Visual, Functional & Live Acceptance (T26) | `R` | `BLOCKED` | `BLOCKED` | TASK-0042, TASK-0043, TASK-0044 | TEST-0057, TEST-0058 |
| `REQ-0097` | `P0` | Signed Release Provenance, Backup & Rollback Verification | `R` | `CI_VALIDATED` | `NOT_APPLICABLE` | TASK-0040, TASK-0042 | TEST-0050 |

- **`REQ-0090` (Dual-IPA Build Separation (Normal vs SSH), SBOM & License Clearance)**: Produce separate signed Normal and SSH qualification ARMv7 IPAs from exact candidate SHA with zero diagnostic keys/entry points in Normal IPA, complete SPDX 2.3 SBOM, and GPL-free verified third-party notices. *(Mapped from 7 original IDs; Defects: DEF-0001, DEF-0004, DEF-0005, DEF-0009, DEF-0041, DEF-0046, DEF-0048, DEF-0056, DEF-0074, DEF-0075; ADRs: ADR-0006)*
- **`REQ-0091` (Redacted User Log Export & Synthetic Offline Tour Harness)**: Provide PII-free redacted diagnostic log export and deterministic synthetic offline UI tour/fixture harness covering all 249 apply_flags (261 total w/ 12 CLI switches; reconciled from preliminary 234 estimate) Desktop states for visual & interaction regression. *(Mapped from 23 original IDs; Defects: DEF-0006, DEF-0044, DEF-0047, DEF-0048, DEF-0076, DEF-0113; ADRs: ADR-0002)*
- **`REQ-0092` (Authorized Physical iPad2,4 A5 Visual, Functional & Live Acceptance (T26))**: Execute authorized physical iPad2,4 (iOS 9.3.5, A5 512MB) functional, visual screenshot-diff, RSS/CPU/FPS, and live WhatsApp interoperability qualification on exact final candidate. *(Mapped from 4 original IDs; Defects: DEF-0005, DEF-0006, DEF-0040, DEF-0041, DEF-0043, DEF-0077; ADRs: ADR-0002, ADR-0006)*
- **`REQ-0097` (Signed Release Provenance, Backup & Rollback Verification)**: Verify signed release artifact SHA-256 digests, retain pre-upgrade backup and fail-closed rollback on startup/install failure, and track manual IPA/SSH distribution provenance. *(Mapped from 5 original IDs; Defects: DEF-0042; ADRs: ADR-0006)*

## 5. Unresolved Applicability & Owner Decisions

| ID | Question | Impact | Disposition |
|---|---|---|---|
| `OQ-01` | Exact ZapFast Desktop commit/binary version operated by owner (tag v0.21.3 a6f0f62 vs A13 baseline c50a0d5 vs HEAD bd13e95). | Affects whether post-v0.21.3 and post-c50a0d5 enhancements (e.g., synced pin restore #1284, loose album pause split #1292, CLDR emoji search #1044) are baseline parity vs post-0.21.3 upstream improvements. | Include v0.21.3..bd13e95 explicitly with version applicability tags; await owner confirmation. |
| `OQ-02` | Interface language policy: AGENTS.md specifies 'English UI' while ZapFast Desktop includes 23+ PO translations (i18n.rs) and localized search. | Whether non-English UI translations remain deferred/excluded (X/D) or become R+. | Preserve AGENTS.md English-first UI requirement for immediate parity while documenting i18n catalog & locale-aware date/time/RTL bidi explicitly as conditional/deferred localization. |
| `OQ-03` | Physical iPad2,4 (A5, 512 MB RAM, iOS 9.3.5) runtime measurements (VoIP AV/CPU/FPS/RSS, scrolling latency, decode budgets, APNs/background limits). | Offline CI cannot measure real A5 hardware budgets or live WhatsApp server interoperability. | Remains PHYSICAL_ACCEPTANCE_BLOCKED pending T26 authorized device testing. |
| `OQ-04` | Conditional multi-device writer coordination (H04 / P8-FINAL-04) vs potential future optional sync. | ADR-0008 already approved Option A (single local writer). | Preserved as approved Option A unless owner explicitly reopens. |
| `OQ-05` | whatsapp-rust pin upgrade (c0d5bac -> f4eb3421 HEAD) for PDO full-history sync on demand (#2192) & offline pull pacing (#2194). | AGENTS.md forbids silent pin upgrades. | Recorded as a PROPOSED architectural option (ADR-0013), not approved. |
