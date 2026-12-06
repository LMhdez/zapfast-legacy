# ARCHITECTURE.md — System Architecture, Engineering Dispositions & Superiority Evaluation

## 1. Architectural Overview

ZapFast Legacy preserves a 3-layer native separation tailored for **512 MB A5 ARMv7 / iOS 9.3.5**:

1. **Presentation & Platform Layer (`native/ui/` — Objective-C UIKit / CoreText / CoreGraphics / AVFoundation / VideoToolbox / AudioUnit)**:
   - Replaces Ninegram's minimal `NGMessageCell` / `NGChatInputBar` / 4-tab `UITabBarController` with a structured 21-role themed `UISplitViewController` + `ZFLNavigationRailView` + modular bubble card hierarchy.
   - Pre-renders SVG/Lucide assets and uses CoreAnimation tint layers (`DISP-12`) in place of Desktop's WGSL GLSL shader (`src/ui/glass.rs`) to protect PowerVR SGX543MP2 frame times.
2. **Narrow Typed Cross-Layer ABI (`native/abi/` — C99 + opaque handles `LIVE_REGISTRY` / `ARCHIVE_REGISTRY`)**:
   - Retains `H01–H03` thread-safe opaque handle registries (`REQ-0003`) while breaking `zfl_live.rs` and `ZFLLiveBackend.m` into modular domain controllers + versioned typed DTOs (`DISP-02`, `TASK-0002`).
   - Strictly avoids heap byte-buffer returns for media >1 MiB; uses file-descriptor / path streaming transfers (`REQ-0054`).
3. **Pure-Rust Protocol & Archive Core (`zfl_core` + `whatsapp-rust c0d5bac` + Personal Encrypted SQLite Archive)**:
   - Retains Legacy's `whatsapp-rust` pin `c0d5bac` (**237 commits newer** than Desktop `v0.21.3` pin `719f294`), consolidated single encrypted SQLite store + `raw_payload` protobuf column (`TASK-0010`), POSIX `flock` writer lease, `ZFLANC4` production anchor, and `ZFLREC4` streaming recovery manifest (`H01–H04`, `ADR-0008`).

## 2. Protocol Engine Capability Comparison (`ENGINE-CAPABILITY-MATRIX.json`)

- **Legacy pin**: `c0d5bac823da23e23d0b749de947241fb5e67000`
- **Desktop 0.21.3 pin**: `719f29498124acaede51c555c8f1c7a1c423fb3d`
- **Upstream `whatsapp-rust` HEAD**: `f4eb3421a709ecdcd86012fb08173e6c4171143f`

| ID | Area | Commit | Available In | Absent In Desktop Pin | Legacy Wired | Title | Recommended Action |
|---|---|---|---|---|---|---|---|
| `ENG-001` | Memory/Cache | `acdd6dc6 (#1936)` | c0d5bac, f4eb3421 | `True` | `False` | Configurable Signal cache capacity for constrained hosts | EXTEND / wire capacity tuning in zfl_live.rs |
| `ENG-002` | Footprint/Time | `36056900 (#1926)` | c0d5bac, f4eb3421 | `True` | `True` | Remove chrono dependency; use compact Unix timestamps | PRESERVE_LEGACY |
| `ENG-003` | Media/Retry | `e4322e8f (#2135)` | c0d5bac, f4eb3421 | `True` | `False` | Expose MediaRetryNotification.messageSecret & support reupload downloads | EXTEND / wire through FFI |
| `ENG-004` | Media/Upload | `4e3d19c4 (#1922), 7210fb3d (#2016), c550dddc (#2014)` | c0d5bac, f4eb3421 | `True` | `PARTIAL` | Native streaming sidecar, async streaming memory, CDN-reuse caption helper | ADOPT_UPSTREAM / wire CDN reuse |
| `ENG-005` | Security/Crypto | `fee3933a (#2106)` | c0d5bac, f4eb3421 | `True` | `True` | Zeroize key material, guard empty slice views, bound shutdown sends | PRESERVE_LEGACY |
| `ENG-006` | Signal/Durability | `e5584d54 (#2128)` | c0d5bac, f4eb3421 | `True` | `True` | Separate Signal flush snapshots from storage writes | PRESERVE_LEGACY |
| `ENG-007` | VoIP | `53a7e99e (#2067), 0b5e92fa (#2162), 4f233642 (#2161)` | c0d5bac, f4eb3421 | `True` | `PARTIAL` | MLow low-rate audio decode, shared video frame timestamps & signaling orientation | EXTEND / align ZFLLiveBackend orientation |
| `ENG-008` | Identity/Groups | `60bfe79f (#1925), 6f5d8674 (#2114)` | c0d5bac, f4eb3421 | `True` | `PARTIAL` | LID peer_recipient_pn & prevent mass ban on group participant change | EXTEND / expose peer_recipient_pn |
| `ENG-009` | AppState/Labels | `90fd737c (#2155), fe8a00a8 (#2168)` | c0d5bac, f4eb3421 | `True` | `False` | Recoverable chat labels & memberships + connection-bound label writes | INVESTIGATE (retain local-only labels per REF-207) |
| `ENG-010` | Runtime/Binary | `287e5344 (#2122), d602a699 (#2121), 6e89a564 (#2119)` | c0d5bac, f4eb3421 | `True` | `True` | Decoupled protobuf API (zero Buffa runtime), zero anyhow in runtime | PRESERVE_LEGACY |
| `ENG-011` | PDO/HistorySync | `eef32ab6 (#2192)` | f4eb3421 | `True` | `False` | Request full history sync on demand via PDO | INVESTIGATE (ADR-0013) |
| `ENG-012` | Receive/Pacing | `efad30bc (#2194)` | f4eb3421 | `True` | `False` | Pace offline pulls on transport ACK completion | INVESTIGATE (ADR-0013) |
| `ENG-013` | SQLite Perf | `559e7679 (#2187), a797e389 (#2186)` | f4eb3421 | `True` | `False` | Pack pending journal lookup keys & avoid repreparing Signal lookups | INVESTIGATE (ADR-0013) |

## 3. Four-Way Subsystem Comparison (`UPSTREAM-COMPARISON.json`)

| Subsystem | Desktop (`0.21.3`/`c50a0d5`) | Legacy (`ad238cd`) | Ninegram (`336fe61`) | Native iOS 9 Target | Assessment |
|---|---|---|---|---|---|
| **Protocol Engine (whatsapp-rust)** | 719f294 (older) | c0d5bac (+237 commits) | None (mock) | N/A | Legacy pins a meaningfully newer, leaner engine (zero chrono, zero anyhow, Signal cache cap, MediaRetryNotification, MLow VoIP), but zfl_live.rs fails to expose many of its features. |
| **Transport & Proxy** | transport.rs Happy Eyeballs + proxy.rs SOCKS5/HTTP | Unconfigured TokioWebSocketTransportFactory; plan-only proxy | None | NSURLSession / NWConnection (iOS 12+ unavailable on 9.3.5) | Desktop transport.rs + proxy.rs is strictly superior to Legacy's plan-only SetProxySafe. |
| **FFI & Memory Safety** | Single-process Rust (no C ABI) | 79 C ABI exports via LIVE_REGISTRY/ARCHIVE_REGISTRY + ZFLVoipMediaBridge; 14.8kL monolithic zfl_live.rs | ObjC NGMessagingBackend protocol | Objective-C / C99 ABI | Legacy's opaque token registries & ZFLVoipMediaBridge are critical iOS safety wins, but 71 ad-hoc JSON FFI functions in one 14.8kL file cause schema drift. |
| **Encrypted Archive & Recovery** | SQLCipher per account + standard backup | H01 ProductionAnchor ZFLANC4 + H02 flock WriterLease + H03 ZFLREC4 streaming recovery + Keychain AEAD format=2; aux JSONs bypass H01 | In-memory mock | SQLite3 + Keychain SecItem | Legacy H01-H03 cryptographic durability is strictly superior to Desktop for single-device crash/tamper safety, except Legacy leaked aux stores (drafts/stickers/calls/settings) into unauthenticated JSON/plists. |
| **Domain Logic (Markup, Bidi, Geo, Mentions, Rate, WSOLA, Safety)** | Pure-Rust tested modules (markup.rs, bidi.rs, geo.rs, mentions.rs, video_rate.rs, timestretch.rs, safety.rs, transcript.rs, target.rs, sticker_meta.rs, sticker_search.rs, app_lock.rs) | Mostly absent or reimplemented poorly in ObjC string concatenation | None | NSDataDetector / CoreText / UITextView | Desktop's pure-Rust portable modules have zero egui dependency and MIT license; directly reusable inside Legacy Rust core! |
| **Message & Conversation UI** | egui structured bubbles, 21-role palettes, ticks, reactions, albums, markup, composer pills, 3-tab picker | Ninegram 90L single-UILabel NGMessageCell + ZFLDisplayText concatenation + 79L UITextField NGChatInputBar | Minimal Telegram-style MVP (90L cell, 79L input bar) | Custom UIKit UITableView/UICollectionView cells + CoreText/UITextView + UIVisualEffectView | Ninegram + ZFLDisplayText is structurally inadequate for FULL_PRODUCT_PARITY and must be replaced with typed structured UIKit components. |
| **Media Codecs & AV** | mp4/opus/image/resvg/nokhwa/cpal/egui textures | Static libwebp 1.6.0 + opus 1.6.1 + opusfile + AudioQueue + VideoToolbox H.264 + AVFoundation | None | ImageIO, AVFoundation, AudioQueue, VideoToolbox | Legacy's hardware VideoToolbox + AudioQueue + static libwebp/opus stack is well-suited for A5 512MB, needing fixes for camera rollback, bitrate adaptation, WSOLA, and viewport pause. |
| **Stickers Import & Maker** | sticker_import.rs (.wastickers/Signal/APNG/GIF), sticker_maker.rs, sticker_meta.rs | UIDocumentPickerViewController (fails w/ helper app on iOS 9.3.5), read-only sticker_adapter.rs | None | ALAssetsLibrary/Photos + App Sandbox Inbox + UIImage cropper | Replace helper-dependent picker with autonomous iOS 9 inbox/Photo Library + Desktop's pure-Rust sticker_meta/maker/import pipeline. |

## 4. Critical Engineering Dispositions (`ARCHITECTURAL-DISPOSITIONS.json`)

| ID | Subsystem | Primary Disposition | Secondary | Key Rationale | Verification Gates |
|---|---|---|---|---|---|
| `DISP-01` | **H01-H04 Encrypted Archive & POSIX flock Lease** | `LEGACY_SUPERIOR` | `PRESERVE_LEGACY` | ProductionAnchor ZFLANC4 O(1) commit chain, flock WriterLease, H03 ZFLREC4 streaming recovery, and H04 Option A provide stronger single-device crash/tamper integrity than Desktop SQLCipher alone. | TEST-0013, TEST-0014, TEST-0015, TEST-0055, TEST-0056 |
| `DISP-02` | **Auxiliary Stores (Drafts, Stickers, AppState, Call Log, Settings)** | `REFACTOR` | `HYBRID` | Legacy auxiliary JSON/plist files bypass H01-H03 durability and risk silent data loss/desync (A13-076). Consolidate into encrypted archive SQLite tables + versioned settings JSON. | TEST-0016, TEST-0033, TEST-0050 |
| `DISP-03` | **FFI Token Registries (LIVE_REGISTRY / ARCHIVE_REGISTRY) & ZFLVoipMediaBridge** | `LEGACY_SUPERIOR` | `PRESERVE_LEGACY` | Eliminates raw pointer aliasing across ObjC/Rust threads and CoreAudio RT thread crashes. | TEST-0003, TEST-0048 |
| `DISP-04` | **Monolithic zfl_live.rs (14.8kL) & ZFLLiveBackend.m (7.1kL) FFI Boundary** | `REFACTOR` | `ADOPT_UPSTREAM` | Monolithic files and ad-hoc JSON strings caused interactive_buttons/poll/archive schema drift. Split into focused domain modules with typed C/JSON DTOs. | TEST-0004 |
| `DISP-05` | **whatsapp-rust Engine Pin (c0d5bac)** | `EXTEND` | `PRESERVE_LEGACY, INVESTIGATE` | Legacy already pins 237-commit newer c0d5bac with Signal cache cap, MediaRetryNotification, MLow VoIP, zero chrono/anyhow. Wire those already-present capabilities first; evaluate f4eb3421 PDO sync separately via ADR-0013. | TEST-0002, TEST-0032, TEST-0040 |
| `DISP-06` | **Pure-Rust Desktop Core Logic (markup, bidi, mentions, geo, sticker_meta, sticker_search, timestretch, video_rate, safety, transcript, target, privacy, app_lock)** | `ADOPT_UPSTREAM` | `ADAPT_UPSTREAM` | Zero egui dependencies, MIT-licensed, heavily unit-tested in Desktop. Adopting directly in Rust avoids ObjC reimplementation bugs and guarantees identical parsing/behavior. | TEST-0004, TEST-0026, TEST-0027, TEST-0034, TEST-0045, TEST-0047 |
| `DISP-07` | **Transport & Proxy (Happy Eyeballs + SOCKS5/HTTP)** | `ADOPT_UPSTREAM` | `ADAPT_UPSTREAM` | Desktop transport.rs + proxy.rs fixes Legacy's fake SetProxySafe and adds RFC 8305 IPv4/IPv6 dialing. | TEST-0009 |
| `DISP-08` | **Ninegram NGMessageCell (90L), NGChatInputBar (79L) & ZFLDisplayText Concatenation** | `REPLACE` | `None` | Single UILabel + ZFLDisplayText structurally cannot deliver structured bubbles, ticks outside body, anchored reactions, albums, rich cards, or rich composer. | TEST-0017, TEST-0023, TEST-0052, TEST-0057 |
| `DISP-09` | **Desktop UI Framework (egui / eframe / fastframe / Wayland / tray / updater)** | `REJECT_UPSTREAM` | `ADAPT_UPSTREAM` | egui/eframe/OpenGL desktop stack & desktop tray/autostart/updater are unsuitable for iOS 9.3.5 512MB; adapt visual design tokens & UX semantics to native UIKit. | TEST-0017, TEST-0057 |
| `DISP-10` | **ARMv7 Media & VoIP Hardware Pipeline (VideoToolbox, AudioQueue, libwebp 1.6.0, opus 1.6.1)** | `HYBRID` | `PRESERVE_LEGACY, ADAPT_UPSTREAM` | Keep Legacy hardware VideoToolbox/AudioQueue + static libwebp/opus; integrate Desktop video_rate.rs adaptive tiers, camera rollback/fps fix, and WSOLA timestretch.rs. | TEST-0048, TEST-0052 |
| `DISP-11` | **Desktop GPL-2.0 Pidgin Sound Files (receive.wav, alert.wav)** | `REJECT_UPSTREAM` | `None` | Pidgin sounds in crmne/zapfast are GPL-2.0, incompatible with MIT/non-GPL iOS app distribution. | TEST-0050 |
| `DISP-12` | **Desktop Demo Feature & Legacy ZFLArchiveDemoBackend** | `HYBRID` | `EXTEND` | Keep 72-row ZFLArchiveDemoBackend anchor canary in SSH build (D05/D11) and extend with synthetic UIKit fixture harness covering Desktop's 234 demo states for visual regression. | TEST-0054, TEST-0057 |

### `DISP-01` — H01-H04 Encrypted Archive & POSIX flock Lease (`LEGACY_SUPERIOR`)
- **Rationale**: ProductionAnchor ZFLANC4 O(1) commit chain, flock WriterLease, H03 ZFLREC4 streaming recovery, and H04 Option A provide stronger single-device crash/tamper integrity than Desktop SQLCipher alone.
- **Tradeoffs**: Slightly higher write I/O (173-byte append); must benchmark on A5 flash.
- **Risks**: Aux stores bypassing H01 (mitigated by DISP-02).
- **Alternatives**: P; l; a; i; n;  ; S; Q; L; C; i; p; h; e; r;  ; (; r; e; j; e; c; t; e; d; :;  ; l; a; c; k; s;  ; i; n; t; e; r; i; o; r;  ; d; e; l; e; t; i; o; n;  ; d; e; t; e; c; t; i; o; n;  ; &;  ; c; r; a; s; h; -; w; i; n; d; o; w;  ; n; o; n; c; e;  ; b; u; r; n; ); .

### `DISP-02` — Auxiliary Stores (Drafts, Stickers, AppState, Call Log, Settings) (`REFACTOR`)
- **Rationale**: Legacy auxiliary JSON/plist files bypass H01-H03 durability and risk silent data loss/desync (A13-076). Consolidate into encrypted archive SQLite tables + versioned settings JSON.
- **Tradeoffs**: Requires clean schema migration.
- **Risks**: Migration regression on existing lab DBs.
- **Alternatives**: L; e; a; v; e;  ; s; e; p; a; r; a; t; e;  ; J; S; O; N;  ; f; i; l; e; s;  ; (; r; e; j; e; c; t; e; d; :;  ; v; i; o; l; a; t; e; s;  ; d; u; r; a; b; i; l; i; t; y;  ; p; a; r; i; t; y; ); .

### `DISP-03` — FFI Token Registries (LIVE_REGISTRY / ARCHIVE_REGISTRY) & ZFLVoipMediaBridge (`LEGACY_SUPERIOR`)
- **Rationale**: Eliminates raw pointer aliasing across ObjC/Rust threads and CoreAudio RT thread crashes.
- **Tradeoffs**: Small mutex borrow overhead.
- **Risks**: Registry slot exhaustion if handles leaked (covered by TEST-0003).
- **Alternatives**: R; a; w;  ; p; o; i; n; t; e; r;  ; F; F; I;  ; (; r; e; j; e; c; t; e; d; :;  ; c; a; u; s; e; d;  ; 3; 9;  ; U; B;  ; a; l; i; a; s; i; n; g;  ; s; i; t; e; s; ); .

### `DISP-04` — Monolithic zfl_live.rs (14.8kL) & ZFLLiveBackend.m (7.1kL) FFI Boundary (`REFACTOR`)
- **Rationale**: Monolithic files and ad-hoc JSON strings caused interactive_buttons/poll/archive schema drift. Split into focused domain modules with typed C/JSON DTOs.
- **Tradeoffs**: Upfront modularization effort (TASK-0002).
- **Risks**: Temporary refactor churn; mitigated by cumulative host suite.
- **Alternatives**: K; e; e; p;  ; a; d; d; i; n; g;  ; t; o;  ; 1; 4; .; 8; k; L;  ; f; i; l; e;  ; (; r; e; j; e; c; t; e; d; :;  ; u; n; m; a; i; n; t; a; i; n; a; b; l; e; ); .

### `DISP-05` — whatsapp-rust Engine Pin (c0d5bac) (`EXTEND`)
- **Rationale**: Legacy already pins 237-commit newer c0d5bac with Signal cache cap, MediaRetryNotification, MLow VoIP, zero chrono/anyhow. Wire those already-present capabilities first; evaluate f4eb3421 PDO sync separately via ADR-0013.
- **Tradeoffs**: Defers PDO full-sync optimization until authorized.
- **Risks**: Unwired features remain dead until exposed.
- **Alternatives**: D; o; w; n; g; r; a; d; e;  ; t; o;  ; 7; 1; 9; f; 2; 9; 4;  ; (; p; r; o; h; i; b; i; t; e; d; ); ;;  ; s; i; l; e; n; t;  ; u; p; g; r; a; d; e;  ; t; o;  ; f; 4; e; b; 3; 4; 2; 1;  ; (; p; r; o; h; i; b; i; t; e; d;  ; b; y;  ; A; G; E; N; T; S; .; m; d; ); .

### `DISP-06` — Pure-Rust Desktop Core Logic (markup, bidi, mentions, geo, sticker_meta, sticker_search, timestretch, video_rate, safety, transcript, target, privacy, app_lock) (`ADOPT_UPSTREAM`)
- **Rationale**: Zero egui dependencies, MIT-licensed, heavily unit-tested in Desktop. Adopting directly in Rust avoids ObjC reimplementation bugs and guarantees identical parsing/behavior.
- **Tradeoffs**: Exposing clean C ABI DTOs from Rust to UIKit.
- **Risks**: Binary size increase on ARMv7 (measure in T24/T25).
- **Alternatives**: R; e; i; m; p; l; e; m; e; n; t;  ; p; a; r; s; e; r; s;  ; i; n;  ; O; b; j; C;  ; (; r; e; j; e; c; t; e; d; :;  ; e; r; r; o; r; -; p; r; o; n; e;  ; d; i; v; e; r; g; e; n; c; e; ); .

### `DISP-07` — Transport & Proxy (Happy Eyeballs + SOCKS5/HTTP) (`ADOPT_UPSTREAM`)
- **Rationale**: Desktop transport.rs + proxy.rs fixes Legacy's fake SetProxySafe and adds RFC 8305 IPv4/IPv6 dialing.
- **Tradeoffs**: None.
- **Risks**: Proxy DNS leak if socks5h mishandled (test explicitly).
- **Alternatives**: K; e; e; p;  ; T; o; k; i; o; W; e; b; S; o; c; k; e; t; T; r; a; n; s; p; o; r; t; F; a; c; t; o; r; y;  ; w; i; t; h; o; u; t;  ; p; r; o; x; y;  ; (; r; e; j; e; c; t; e; d; :;  ; A; 1; 3; -; 0; 0; 1; /; A; 1; 3; -; 0; 4; 7; ); .

### `DISP-08` — Ninegram NGMessageCell (90L), NGChatInputBar (79L) & ZFLDisplayText Concatenation (`REPLACE`)
- **Rationale**: Single UILabel + ZFLDisplayText structurally cannot deliver structured bubbles, ticks outside body, anchored reactions, albums, rich cards, or rich composer.
- **Tradeoffs**: Major UIKit view work (TASK-0011..0013, 0017..0020).
- **Risks**: Table scroll performance on A5 (mitigated by layout caching & offscreen pause).
- **Alternatives**: K; e; e; p;  ; p; a; t; c; h; i; n; g;  ; N; G; M; e; s; s; a; g; e; C; e; l; l;  ; (; r; e; j; e; c; t; e; d; :;  ; r; o; o; t;  ; c; a; u; s; e;  ; o; f;  ; A; 1; 2; /; A; 1; 3;  ; U; I;  ; f; a; i; l; u; r; e; s; ); .

### `DISP-09` — Desktop UI Framework (egui / eframe / fastframe / Wayland / tray / updater) (`REJECT_UPSTREAM`)
- **Rationale**: egui/eframe/OpenGL desktop stack & desktop tray/autostart/updater are unsuitable for iOS 9.3.5 512MB; adapt visual design tokens & UX semantics to native UIKit.
- **Tradeoffs**: UIKit layer must maintain visual parity separately.
- **Risks**: Visual drift (mitigated by VISUAL-ACCEPTANCE.json & screenshot diffs).
- **Alternatives**: P; o; r; t;  ; e; g; u; i;  ; t; o;  ; i; O; S;  ; 9;  ; (; r; e; j; e; c; t; e; d;  ; b; y;  ; A; D; R; -; 0; 0; 0; 1; /; 0; 0; 0; 3; ); .

### `DISP-10` — ARMv7 Media & VoIP Hardware Pipeline (VideoToolbox, AudioQueue, libwebp 1.6.0, opus 1.6.1) (`HYBRID`)
- **Rationale**: Keep Legacy hardware VideoToolbox/AudioQueue + static libwebp/opus; integrate Desktop video_rate.rs adaptive tiers, camera rollback/fps fix, and WSOLA timestretch.rs.
- **Tradeoffs**: Hardware codec edge cases on iOS 9.3.5 require T26 verification.
- **Risks**: A5 thermal/CPU limits under 720p (start 480p/540p adaptive).
- **Alternatives**: S; o; f; t; w; a; r; e;  ; H; .; 2; 6; 4;  ; o; n;  ; A; 5;  ; (; r; e; j; e; c; t; e; d; :;  ; C; P; U;  ; p; r; o; h; i; b; i; t; i; v; e; ); .

### `DISP-11` — Desktop GPL-2.0 Pidgin Sound Files (receive.wav, alert.wav) (`REJECT_UPSTREAM`)
- **Rationale**: Pidgin sounds in crmne/zapfast are GPL-2.0, incompatible with MIT/non-GPL iOS app distribution.
- **Tradeoffs**: Use iOS system alert sounds or CC0/MIT audio assets.
- **Risks**: None.
- **Alternatives**: I; n; c; l; u; d; e;  ; G; P; L;  ; w; a; v; s;  ; (; r; e; j; e; c; t; e; d; :;  ; l; i; c; e; n; s; e;  ; c; o; n; t; a; m; i; n; a; t; i; o; n; ); .

### `DISP-12` — Desktop Demo Feature & Legacy ZFLArchiveDemoBackend (`HYBRID`)
- **Rationale**: Keep 72-row ZFLArchiveDemoBackend anchor canary in SSH build (D05/D11) and extend with synthetic UIKit fixture harness covering Desktop's 234 demo states for visual regression.
- **Tradeoffs**: Excluded from Normal release IPA via D05.
- **Risks**: Demo data leaking into Normal IPA (guarded by TEST-0050).
- **Alternatives**: R; e; m; o; v; e;  ; d; e; m; o;  ; c; a; n; a; r; y;  ; (; r; e; j; e; c; t; e; d;  ; b; y;  ; D; 1; 1; ); .

## 5. Demonstrated Superiority vs Unvalidated Hypotheses (`SUPERIORITY-EVIDENCE.json`)

### 5.1 Demonstrated Architectural & Security Superiorities

- **`SUP-01` (HOST_AND_CI_VERIFIED; PHYSICAL_POWER_LOSS_PENDING_H05)**: **Legacy H01-H03 cryptographic anchor (ZFLANC4), POSIX flock WriterLease, and streaming ZFLREC4 recovery surpass Desktop SQLCipher in crash/tamper safety.** — Verified in native/archive/zfl_archive_identity.rs & 25 identity host tests + H05 fault suite (EVD-0002, EVD-0003).
- **`SUP-02` (HOST_AND_CI_VERIFIED; DEVICE_AV_CALLBACKS_PENDING_T26)**: **Legacy LIVE_REGISTRY/ARCHIVE_REGISTRY & ZFLVoipMediaBridge eliminate FFI & CoreAudio RT pointer-aliasing races.** — Verified in native/abi/zfl_live.rs, native/ui/ZFLLiveBackend.m, and multi-threaded stress + C99 tests (EVD-0003).
- **`SUP-03` (SOURCE_VERIFIED; FFI_WIRING_PARTIAL)**: **Legacy pinned whatsapp-rust (c0d5bac) is 237 commits newer than Desktop 0.21.3 pin (719f294), removing chrono/anyhow and adding Signal cache cap, MediaRetryNotification, and MLow VoIP.** — Direct git commit comparison between 719f294 and c0d5bac in oxidezap/whatsapp-rust (EVD-0009).
- **`SUP-04` (SOURCE_VERIFIED_IN_DESKTOP; TARGET_PORT_PENDING)**: **Desktop pure-Rust modules (markup, bidi, mentions, geo, sticker_meta, sticker_search, timestretch, video_rate, safety, transcript, target, privacy, app_lock) provide tested, zero-UI-dep logic superior to Legacy ObjC shims.** — Direct source inspection of crmne/zapfast @ c50a0d5 (EVD-0007).

### 5.2 Unvalidated Hypotheses (Do Not Claim Until Measured on Physical Hardware)

- **`HYP-01` (UNMEASURED_ON_A5)**: **VideoToolbox H.264 + 4-slot ZFLVoipDecoderPool + adaptive 480p/540p/720p fits comfortably within iPad2,4 A5 512MB RAM & thermal envelope during live calls.** — Required check: `TEST-0048, TEST-0052`
- **`HYP-02` (UNMEASURED_ON_A5)**: **Offscreen decoder pause + bounded image LRU keeps structured UIKit chat scrolling at smooth frame rates on A5 without OOM.** — Required check: `TEST-0005, TEST-0052`
- **`HYP-03` (UNVALIDATED_PENDING_ADR_0013)**: **Upgrading whatsapp-rust from c0d5bac to f4eb3421+ yields measurable SQLite/pull-pacing gains on ARMv7 without introducing iOS 9 toolchain breakage.** — Required check: `ADR-0013 evaluation`
- **`HYP-04` (DESIGN_HYPOTHESIS_PENDING_IMPLEMENTATION)**: **Autonomous iOS 9 inbox + Photo Library sticker import achieves 100% reliability where UIDocumentPickerViewController helper app failed.** — Required check: `TEST-0046`

## 6. Architectural Decision Records (`ADR-0001..ADR-0014`)

| ADR ID | Status | Title | Source |
|---|---|---|---|
| `ADR-0001` | `APPROVED` | Native architecture feasibility (UIKit + Rust C ABI + whatsapp-rust + ARMv7 iOS 9.3.5) | `docs/adr/0001-native-architecture-feasibility.md` |
| `ADR-0002` | `APPROVED` | Pragmatic test-driven development (RED/GREEN/REFACTOR/QUALIFY, cumulative host+CI) | `docs/adr/0002-pragmatic-test-driven-development.md` |
| `ADR-0003` | `APPROVED` | Reuse-first application UI (Ninegram donor evaluated; ZapFast semantics; no unlicensed Wazzup) | `docs/adr/0003-reuse-first-application-ui.md` |
| `ADR-0004` | `APPROVED` | Authenticated archive lifecycle (separate session DB, Keychain AEAD format=2, read-only mode=2) | `docs/adr/0004-authenticated-archive-lifecycle.md` |
| `ADR-0005` | `APPROVED` | Archive durability and recovery (H01 ProductionAnchor, H02 Epoch/flock, H03 Streaming recovery) | `docs/adr/0005-archive-durability-and-recovery.md` |
| `ADR-0006` | `APPROVED` | SSH-only live qualification (Pi Zero 2 W admin only, isolated ZFL_SSH_QUALIFICATION profile) | `docs/adr/0006-ssh-only-live-qualification.md` |
| `ADR-0007` | `APPROVED` | Background notifications and transport (no permanent relay/daemon; honest iOS 9 foreground lifecycle) | `docs/adr/0007-background-notifications-and-transport.md` |
| `ADR-0008` | `APPROVED` | Multi-device coordination H04 Option A (single local writer; no remote freshness oracle) | `docs/adr/0008-multi-device-coordination-h04.md` |
| `ADR-0009` | `PROPOSED` | Replace Ninegram single-UILabel NGMessageCell & 79-line NGChatInputBar with structured typed UIKit views | `A12/CP05.2 + A13 UI audit: ZFLDisplayText concatenation cannot satisfy structured bubbles, ticks, quotes, reactions, albums, or rich cards.` |
| `ADR-0010` | `PROPOSED` | Modularize monolithic zfl_live.rs (14,830L) & ZFLLiveBackend.m (7,138L) and adopt typed C/JSON schemas matching crmne/zapfast | `A13/CP06-CP07 + Reverse Legacy audit: eliminates schema drift (interactive_buttons, polls, archive stripping) and enables pure-Rust core reuse (markup, geo, sticker_meta, timestretch, video_rate, app_lock).` |
| `ADR-0011` | `PROPOSED` | Reuse pure-Rust portable modules directly from crmne/zapfast (MIT) in Legacy Rust core | `crmne/zapfast pure-Rust modules (markup, bidi, mentions, geo, sticker_meta, sticker_search, app_lock verifier, timestretch, video_rate, safety, transcript, target, privacy mapping) have zero egui/desktop deps and MIT license.` |
| `ADR-0012` | `PROPOSED` | Consolidate Legacy auxiliary flat-file stores (.json/.plist) into authenticated SQLite/AEAD archive tables or verified H01-protected tables | `A13-076: sticker collections, drafts, app-state sets, call history, and settings currently bypass H01-H03 archive durability.` |
| `ADR-0013` | `PROPOSED` | Evaluate controlled whatsapp-rust pin bump (c0d5bac -> f4eb3421+) ONLY via separate authorized ADR after parity core stabilizes | `whatsapp-rust HEAD adds PDO full-history sync on demand (#2192), offline pull pacing (#2194), and SQLite perf (#2186/#2187); must NOT be silently upgraded.` |
| `ADR-0014` | `PROPOSED` | Replace UIDocumentPickerViewController-only sticker import with autonomous app-owned inbox + iOS 9 Photo Library + local maker cropper | `ZFL-A12-010: helper file-provider extensions reliably fail on iOS 9.3.5; autonomous import + cropper eliminates helper dependency.` |
