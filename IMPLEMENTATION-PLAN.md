# IMPLEMENTATION-PLAN.md — Phased Roadmap, Defect Remediation & Qualification Strategy

- **Total Canonical Tasks**: `41` (strict acyclic dependency DAG)
- **Total Tracked Defects**: `113` (`P0`: `0`, `P1`: `87`, `P2`: `23`, `P3`: `3`)
- **Total Verification Suites**: `58` (`TEST-0001..TEST-0058`)

## 1. Engineering Execution Principles (`AGENTS.md` + `FULL_PRODUCT_PARITY`)

1. **Spec Before Code**: This branch establishes canonical ground truth without touching `native/`, `qualification/`, or `.github/`.
2. **Preserve Proven Safeguards**: Do not weaken `H01–H04`, Keychain AEAD `format=2`, `ZFLANC4`, `ZFLREC4`, POSIX `flock`, opaque registries, dual-IPA separation (`D05`), or pinned `whatsapp-rust c0d5bac`.
3. **Modularize Before Feature Flood (`TASK-0002`)**: Split `zfl_live.rs` and `ZFLLiveBackend.m` into clean typed DTO modules first so visual and transport parity work remains testable on host CI.
4. **Zero Fake Acceptance**: Separate **Implemented**, **Automated Host CI Qualified** (`python3 scripts/host-regression.py fast/global`), and **Physical iPad2,4 + Live WhatsApp Accepted (`T26`)**.

## 2. Phased Backlog Roadmap (`BACKLOG.json`)

### `A11Y_ERGONOMICS`

| Task ID | Domain | Title | Depends On | REQs | DEFs | Verification Tests |
|---|---|---|---|---|---|---|
| `TASK-0037` | `ACCESSIBILITY_ERGONOMICS` | Implement VoiceOver Accessibility Tree, Focus Restoration & iPad UIKeyCommand Shortcuts | TASK-0017, TASK-0018 | 2 REQs | 2 DEFs | TEST-0030, TEST-0047, TEST-0053 |

### `ARCHITECTURE_MODULARIZATION`

| Task ID | Domain | Title | Depends On | REQs | DEFs | Verification Tests |
|---|---|---|---|---|---|---|
| `TASK-0002` | `FOUNDATION_ABI` | Modularize zfl_live.rs / ZFLLiveBackend.m & Adopt Typed Cross-Layer DTOs + Pure-Rust Core Reuse | TASK-0001 | 1 REQs | 1 DEFs | TEST-0004 |

### `ARCHIVE_PERSISTENCE`

| Task ID | Domain | Title | Depends On | REQs | DEFs | Verification Tests |
|---|---|---|---|---|---|---|
| `TASK-0009` | `ARCHIVE_DURABILITY` | Preserve Keychain AEAD Archive, Nonce Ledger & H01-H04 Durability Core | TASK-0001 | 7 REQs | 7 DEFs | TEST-0013, TEST-0014, TEST-0015, TEST-0016, TEST-0055, TEST-0056 |
| `TASK-0010` | `ARCHIVE_DURABILITY` | Store Lossless Raw Protobuf Payloads & Consolidate Aux Stores into H01-Protected Tables | TASK-0002, TASK-0009 | 1 REQs | 2 DEFs | TEST-0005, TEST-0016, TEST-0047 |

### `AUTH_SESSION`

| Task ID | Domain | Title | Depends On | REQs | DEFs | Verification Tests |
|---|---|---|---|---|---|---|
| `TASK-0005` | `AUTH_SESSION` | Preserve Isolated Signal/Session SQLite & Harden QR/Pairing-Code Flow | TASK-0001 | 3 REQs | 4 DEFs | TEST-0007, TEST-0008, TEST-0010, TEST-0011 |
| `TASK-0006` | `AUTH_SESSION` | Implement Happy Eyeballs Transport & Real SOCKS5/HTTP Proxy Enforcement | TASK-0002, TASK-0005 | 1 REQs | 1 DEFs | TEST-0009 |
| `TASK-0007` | `AUTH_SESSION` | Fix Background/Foreground Lifecycle, Generation-Guarded Reconnect & Non-Destructive Unlink | TASK-0002, TASK-0005 | 2 REQs | 3 DEFs | TEST-0007, TEST-0008, TEST-0010, TEST-0011 |
| `TASK-0008` | `AUTH_SESSION` | Implement Multi-Account Local Isolation, Keychain Namespacing & Switcher | TASK-0005, TASK-0009 | 1 REQs | 1 DEFs | TEST-0007, TEST-0012 |

### `CONTACTS_PARITY`

| Task ID | Domain | Title | Depends On | REQs | DEFs | Verification Tests |
|---|---|---|---|---|---|---|
| `TASK-0024` | `GROUPS_CONTACTS` | Implement Verified Contact Directory, Profile Picture Pipeline, Deep Links & New Chat/Contact | TASK-0010, TASK-0017 | 4 REQs | 3 DEFs | TEST-0021, TEST-0022, TEST-0027, TEST-0037 |

### `CORE_FOUNDATION`

| Task ID | Domain | Title | Depends On | REQs | DEFs | Verification Tests |
|---|---|---|---|---|---|---|
| `TASK-0001` | `FOUNDATION_ABI` | Preserve ARMv7 iOS 9.3.5 Foundation, TLS, Static Codecs & Opaque FFI Registries | None | 3 REQs | 4 DEFs | TEST-0001, TEST-0002, TEST-0003, TEST-0050 |
| `TASK-0003` | `FOUNDATION_ABI` | Enforce 512 MB A5 Memory Budget, Bounded Caches & Viewport Animation Pause | TASK-0002 | 1 REQs | 4 DEFs | TEST-0005, TEST-0016, TEST-0040, TEST-0045, TEST-0052 |
| `TASK-0004` | `FOUNDATION_ABI` | Unify URL Scheme, SSRF, Path Traversal & Legacy Dir Migration Guard | TASK-0002 | 2 REQs | 1 DEFs | TEST-0006, TEST-0016, TEST-0054 |

### `FINAL_HARDENING`

| Task ID | Domain | Title | Depends On | REQs | DEFs | Verification Tests |
|---|---|---|---|---|---|---|
| `TASK-0045` | `ARCHIVE_DURABILITY` | Execute Final-Hardening H01-H05 Extended Fault-Injection & Physical Verification | TASK-0009, TASK-0044 | 4 REQs | 0 DEFs | TEST-0013, TEST-0014, TEST-0015, TEST-0055, TEST-0056 |

### `GROUPS_PARITY`

| Task ID | Domain | Title | Depends On | REQs | DEFs | Verification Tests |
|---|---|---|---|---|---|---|
| `TASK-0025` | `GROUPS_CONTACTS` | Build Contact/Group Info Panel, 2-Step Group Creation, Admin/Invite Links, Timers & Broadcasts | TASK-0024, TASK-0012 | 5 REQs | 5 DEFs | TEST-0019, TEST-0033, TEST-0038, TEST-0039 |

### `HISTORY_PARITY`

| Task ID | Domain | Title | Depends On | REQs | DEFs | Verification Tests |
|---|---|---|---|---|---|---|
| `TASK-0021` | `HISTORY_SEARCH_DRAFTS` | Fix Initial History Sync Queueing, On-Demand Phone History & Controlled Prefetch/Backoff | TASK-0002, TASK-0010 | 3 REQs | 2 DEFs | TEST-0005, TEST-0032 |
| `TASK-0022` | `HISTORY_SEARCH_DRAFTS` | Implement Durable Per-Chat Drafts/Undo, In-Chat Search Pane w/ Calendar & Unread/Date Indicators | TASK-0010, TASK-0019 | 3 REQs | 3 DEFs | TEST-0020, TEST-0023, TEST-0033, TEST-0035, TEST-0036, TEST-0042 |
| `TASK-0023` | `HISTORY_SEARCH_DRAFTS` | Implement Starred Messages, 3-Pin Message Banner/Sync, Local Labels (20) & Authoritative App-State | TASK-0010, TASK-0017 | 4 REQs | 4 DEFs | TEST-0018, TEST-0019, TEST-0020, TEST-0023, TEST-0025, TEST-0035, TEST-0036 |

### `MEDIA_PARITY`

| Task ID | Domain | Title | Depends On | REQs | DEFs | Verification Tests |
|---|---|---|---|---|---|---|
| `TASK-0026` | `MEDIA_IMAGES_VIDEO_DOCS` | Preserve Streaming Media Transport (>32MiB), Image Conversion, Cache Stats & Expired Re-Upload | TASK-0002, TASK-0010 | 3 REQs | 5 DEFs | TEST-0005, TEST-0024, TEST-0040, TEST-0041, TEST-0045, TEST-0050 |
| `TASK-0027` | `MEDIA_IMAGES_VIDEO_DOCS` | Build Album Grids (Protocol+Loose), Inline Staging Strip, Image Crop/Rotate Editor & Media Viewer | TASK-0013, TASK-0026 | 3 REQs | 4 DEFs | TEST-0033, TEST-0042, TEST-0043 |
| `TASK-0028` | `MEDIA_IMAGES_VIDEO_DOCS` | Implement In-Place Video/PTV Player, 2-Line Document Card, PTT 300s/Waveform & WSOLA Voice Bar | TASK-0013, TASK-0026 | 5 REQs | 4 DEFs | TEST-0005, TEST-0040, TEST-0043, TEST-0044, TEST-0045, TEST-0047 |

### `MESSAGING_PARITY`

| Task ID | Domain | Title | Depends On | REQs | DEFs | Verification Tests |
|---|---|---|---|---|---|---|
| `TASK-0018` | `MESSAGING_CORE` | Wire Structured Text Send, Markup/Bidi Renderer, Self-Chat Ticks, Message Info & Reactions | TASK-0002, TASK-0013 | 8 REQs | 8 DEFs | TEST-0019, TEST-0020, TEST-0023, TEST-0024, TEST-0025, TEST-0026, TEST-0028, TEST-0031, TEST-0036, TEST-0040 |
| `TASK-0019` | `MESSAGING_CORE` | Build Rich Multiline Composer (@Mentions, :Emoji:, Quote/Edit Banner, Formatting, Enter Toggle) | TASK-0013, TASK-0018 | 6 REQs | 5 DEFs | TEST-0024, TEST-0026, TEST-0027, TEST-0028, TEST-0029, TEST-0037 |
| `TASK-0020` | `MESSAGING_CORE` | Implement Multi-Message Selection Mode, Formatted Transcript Copy & Multi-Recipient Forward | TASK-0018, TASK-0019 | 3 REQs | 4 DEFs | TEST-0030, TEST-0031, TEST-0034, TEST-0047, TEST-0053 |

### `PACKAGING_QUALIFICATION`

| Task ID | Domain | Title | Depends On | REQs | DEFs | Verification Tests |
|---|---|---|---|---|---|---|
| `TASK-0040` | `PACKAGING_QUALIFICATION` | Maintain Dual-IPA Packaging (D05), Mach-O/CodeDirectory Audit, Verified SBOM & GPL-Free Assets | TASK-0001, TASK-0035 | 3 REQs | 8 DEFs | TEST-0001, TEST-0002, TEST-0050 |
| `TASK-0041` | `PACKAGING_QUALIFICATION` | Extend Synthetic Offline Tour (249 apply_flags / 261 Total Scenarios), Redacted Log Export & Host/Visual Diff Harness | TASK-0003, TASK-0037 | 2 REQs | 7 DEFs | TEST-0001, TEST-0005, TEST-0006, TEST-0052, TEST-0054 |

### `PHYSICAL_ACCEPTANCE`

| Task ID | Domain | Title | Depends On | REQs | DEFs | Verification Tests |
|---|---|---|---|---|---|---|
| `TASK-0042` | `PACKAGING_QUALIFICATION` | Execute Physical iPad2,4 A5 Hardware & Permission Qualification (T02/T24/T26 Pre-Gate) | TASK-0040, TASK-0041 | 2 REQs | 6 DEFs | TEST-0001, TEST-0005, TEST-0050, TEST-0052, TEST-0054, TEST-0057, TEST-0058 |
| `TASK-0043` | `PACKAGING_QUALIFICATION` | Execute Physical Visual & Interaction Parity Acceptance (A12-018) Against Reference Corpus | TASK-0037, TASK-0042 | 1 REQs | 1 DEFs | TEST-0057, TEST-0058 |
| `TASK-0044` | `PACKAGING_QUALIFICATION` | Execute Live WhatsApp End-to-End Interoperability & Final Implementation Acceptance (T26) | TASK-0030, TASK-0032, TASK-0036, TASK-0043 | 1 REQs | 1 DEFs | TEST-0057, TEST-0058 |

### `PRIVACY_LOCK_PARITY`

| Task ID | Domain | Title | Depends On | REQs | DEFs | Verification Tests |
|---|---|---|---|---|---|---|
| `TASK-0033` | `PRIVACY_LOCK_NOTIFICATIONS` | Implement 7 Server Privacy Categories, Blocked Contacts, Chat Lock & Full Local App Lock | TASK-0010, TASK-0012 | 3 REQs | 3 DEFs | TEST-0049 |
| `TASK-0034` | `PRIVACY_LOCK_NOTIFICATIONS` | Implement Privacy-Safe Local Notifications, 10-Min Repeat Throttle & iOS 9.3.5 Boundary | TASK-0007, TASK-0033 | 1 REQs | 2 DEFs | TEST-0007, TEST-0010, TEST-0049 |

### `RICH_PARITY`

| Task ID | Domain | Title | Depends On | REQs | DEFs | Verification Tests |
|---|---|---|---|---|---|---|
| `TASK-0030` | `RICH_CONTENT` | Implement Rich Content Cards (Link Preview, Motion Photo, Location, vCard, Polls, Interactive, Unsupported) | TASK-0013, TASK-0018 | 7 REQs | 6 DEFs | TEST-0016, TEST-0030, TEST-0043, TEST-0045, TEST-0047, TEST-0053 |

### `SETTINGS_PARITY`

| Task ID | Domain | Title | Depends On | REQs | DEFs | Verification Tests |
|---|---|---|---|---|---|---|
| `TASK-0035` | `SETTINGS_THEMES_I18N` | Build Searchable 8-Section Settings, Themes/Wallpaper UI, Own Profile (Photo/Name/About/Devices) & Files | TASK-0011, TASK-0033 | 6 REQs | 4 DEFs | TEST-0040, TEST-0050 |
| `TASK-0036` | `SETTINGS_THEMES_I18N` | Fix Streaming Cancellable Chat Export (UTF-8 Text + Optional Downloaded Media ZIP) | TASK-0026, TASK-0035 | 1 REQs | 1 DEFs | TEST-0051 |

### `STICKERS_GIFS_PARITY`

| Task ID | Domain | Title | Depends On | REQs | DEFs | Verification Tests |
|---|---|---|---|---|---|---|
| `TASK-0029` | `VOICE_AUDIO_STICKERS_GIFS` | Build 3-Tab Emoji/GIF/Sticker Picker, Autonomous Sticker Import/Maker, Shelves & Sync | TASK-0010, TASK-0026 | 6 REQs | 5 DEFs | TEST-0046 |

### `UI_PARITY`

| Task ID | Domain | Title | Depends On | REQs | DEFs | Verification Tests |
|---|---|---|---|---|---|---|
| `TASK-0011` | `UI_DESIGN_SYSTEM` | Implement Design Tokens (21-Role Palette, Built-in Themes, Typography, 94 Vector Icons) | TASK-0002 | 0 REQs | 1 DEFs | TEST-0017, TEST-0020, TEST-0050 |
| `TASK-0012` | `UI_DESIGN_SYSTEM` | Build Adaptive iPad Navigation Rail & 3-Pane/1-Pane UISplitViewController Shell | TASK-0011 | 3 REQs | 1 DEFs | TEST-0017, TEST-0020, TEST-0050 |
| `TASK-0013` | `UI_DESIGN_SYSTEM` | Build Structured Bubble UIKit Cell, Footer Ticks & Anchored Reaction Pills | TASK-0011 | 2 REQs | 2 DEFs | TEST-0023, TEST-0025 |
| `TASK-0014` | `AUTH_SESSION` | Build Dedicated Login & Linking UIKit Card (QR + Phone Code + Sync Progress) | TASK-0005, TASK-0011 | 1 REQs | 1 DEFs | TEST-0007, TEST-0012 |
| `TASK-0017` | `CHATS_NAVIGATION` | Build Chat List Panel (Search, Filter Chips, Draft/Tick/Typing Rows, Context Menu) | TASK-0012, TASK-0013 | 5 REQs | 5 DEFs | TEST-0012, TEST-0017, TEST-0018, TEST-0019, TEST-0020, TEST-0023, TEST-0025, TEST-0033, TEST-0036, TEST-0050 |

### `VOIP_PARITY`

| Task ID | Domain | Title | Depends On | REQs | DEFs | Verification Tests |
|---|---|---|---|---|---|---|
| `TASK-0031` | `CALLS_VOIP` | Fix VoIP Camera Switch Rollback, Encoder/Capture Sync, Adaptive Bitrate & Preserve Audio/Video Core | TASK-0002, TASK-0007 | 2 REQs | 18 DEFs | TEST-0048 |
| `TASK-0032` | `CALLS_VOIP` | Build Full Call Surface (PiP, Group Tiles, Device Picker, Minimized Strip), Calls Tab & In-Chat Call Bubbles | TASK-0012, TASK-0031 | 2 REQs | 2 DEFs | TEST-0048 |

## 3. Acceptance Test Layers (`ACCEPTANCE.json`)

| Test Layer | Count | Authority / Host Execution Boundary |
|---|---|---|
| `HOST_AND_CI` | `11` | Runs in automated CI / synthetic host harness unless marked `PHYSICAL_DEVICE` or `LIVE_WHATSAPP` (`T26` required) |
| `HOST_AND_LIVE` | `8` | Runs in automated CI / synthetic host harness unless marked `PHYSICAL_DEVICE` or `LIVE_WHATSAPP` (`T26` required) |
| `HOST_AND_PHYSICAL` | `4` | Runs in automated CI / synthetic host harness unless marked `PHYSICAL_DEVICE` or `LIVE_WHATSAPP` (`T26` required) |
| `HOST_AND_UI` | `17` | Runs in automated CI / synthetic host harness unless marked `PHYSICAL_DEVICE` or `LIVE_WHATSAPP` (`T26` required) |
| `LIVE_AND_HOST` | `3` | Runs in automated CI / synthetic host harness unless marked `PHYSICAL_DEVICE` or `LIVE_WHATSAPP` (`T26` required) |
| `PHYSICAL_A5` | `2` | Runs in automated CI / synthetic host harness unless marked `PHYSICAL_DEVICE` or `LIVE_WHATSAPP` (`T26` required) |
| `PHYSICAL_LIVE_E2E` | `1` | Runs in automated CI / synthetic host harness unless marked `PHYSICAL_DEVICE` or `LIVE_WHATSAPP` (`T26` required) |
| `UI_AND_ACCESSIBILITY` | `1` | Runs in automated CI / synthetic host harness unless marked `PHYSICAL_DEVICE` or `LIVE_WHATSAPP` (`T26` required) |
| `UI_AND_HOST` | `1` | Runs in automated CI / synthetic host harness unless marked `PHYSICAL_DEVICE` or `LIVE_WHATSAPP` (`T26` required) |
| `UI_AND_LIVE` | `4` | Runs in automated CI / synthetic host harness unless marked `PHYSICAL_DEVICE` or `LIVE_WHATSAPP` (`T26` required) |
| `UI_AND_VISUAL` | `6` | Runs in automated CI / synthetic host harness unless marked `PHYSICAL_DEVICE` or `LIVE_WHATSAPP` (`T26` required) |

## 4. Critical Blockers to Complete Before Final Implementation (`T26`) & Hardening (`H01–H05`)

- **Automated Structural & ABI Blockers**: `TASK-0002` (break monoliths), `TASK-0011..0013` (Design tokens + UIKit structured bubbles replacing `ZFLDisplayText`), `TASK-0026..0032` (Media streaming/albums/PTV/PTT/VoIP completion).
- **Offline CI Qualification Gate**: `python3 scripts/host-regression.py global` + all `TEST-0001..TEST-0054` green without skipped assertions.
- **Authorized Physical Device & Live Interoperability Gates**: `TASK-0042`, `TASK-0043`, `TASK-0044`, `TASK-0045` (`TEST-0055..TEST-0058`) on physical iPad2,4 (A5 512MB, iOS 9.3.5).
