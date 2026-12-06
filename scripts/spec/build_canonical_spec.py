import json, sys, re
from pathlib import Path

SPEC_DIR = Path(__file__).resolve().parent
ROOT = SPEC_DIR.parent.parent
DATA = SPEC_DIR / "data"
if str(SPEC_DIR) not in sys.path:
    sys.path.insert(0, str(SPEC_DIR))

import canonical_catalog as cat
import canonical_specs_data as csd
import cref_and_a13_extension as ext
import defect_reconciliation as dr

# Load extracted raw datasets from committed scripts/spec/data
refs_data = json.loads((DATA / "extracted_refs.json").read_text())
crefs_data = json.loads((DATA / "extracted_crefs.json").read_text())
a12_data = json.loads((DATA / "extracted_a12.json").read_text())
a13_data = json.loads((DATA / "extracted_a13.json").read_text())
cp_crit = json.loads((DATA / "extracted_cp_criteria.json").read_text())
fix_ev = json.loads((ROOT / "agy/fix-audit-01-evidence.json").read_text())
backlog_old = json.loads((ROOT / "agy/backlog.json").read_text())
residual_old = json.loads((ROOT / "agy/residual.json").read_text())
src_inv = json.loads((ROOT / "SOURCE-INVENTORY.json").read_text())

# Attach final 3 CREFs to REQs
for i, r in enumerate(csd.REQ_SPECS):
    if r[0] == "REQ-0091":
        csd.REQ_SPECS[i] = r[:9] + (list(dict.fromkeys(r[9] + ["CREF-246"])),) + r[10:]
    elif r[0] == "REQ-0060":
        csd.REQ_SPECS[i] = r[:9] + (list(dict.fromkeys(r[9] + ["CREF-255"])),) + r[10:]
    elif r[0] == "REQ-0004":
        csd.REQ_SPECS[i] = r[:9] + (list(dict.fromkeys(r[9] + ["CREF-335"])),) + r[10:]

# Ensure all 38 P0..P8 and 50 G1.2 IDs are covered by REQs
g12_ids = [f"MSG-{i:02d}" for i in range(1, 19)] + [f"MED-{i:02d}" for i in range(1, 21)] + [f"EXTRA-{i:02d}" for i in range(1, 13)]
g11_ids = sorted({row["trace"] for row in []})  # extract from agy/backlog.json rows
g11_ids = sorted([k for k in residual_old["rows"].keys() if k.startswith("P")])
print(f"Loaded G1.1={len(g11_ids)}, G1.2={len(g12_ids)}")

# Map any remaining G1.1 P* IDs cleanly
p_to_req = {
    "P0-01": "REQ-0001", "P0-02": "REQ-0002", "P0-03": "REQ-0010",
    "P1-01": "REQ-0008", "P1-02": "REQ-0015", "P1-03": "REQ-0029",
    "P1-04": "REQ-0012", "P1-05": "REQ-0018", "P1-06": "REQ-0005", "P1-07": "REQ-0051",
    "P2-01": "REQ-0091", "P2-02": "REQ-0005",
    "P3-01": "REQ-0008", "P3-02": "REQ-0011",
    "P4-01": "REQ-0003", "P4-02": "REQ-0023", "P4-03": "REQ-0022", "P4-04": "REQ-0048",
    "P5-01": "REQ-0040", "P5-02": "REQ-0015", "P5-03": "REQ-0020", "P5-04": "REQ-0041",
    "P6-01": "REQ-0054", "P6-02": "REQ-0055", "P6-03": "REQ-0059", "P6-04": "REQ-0066",
    "P6-05": "REQ-0060", "P6-06": "REQ-0056", "P6-07": "REQ-0061",
    "P7-01": "REQ-0012", "P7-02": "REQ-0082",
    "P8-01": "REQ-0090", "P8-02": "REQ-0092",
    "P8-FINAL-01": "REQ-0018", "P8-FINAL-02": "REQ-0017", "P8-FINAL-03": "REQ-0020",
    "P8-FINAL-04": "REQ-0019", "P8-FINAL-05": "REQ-0020",
}
for p_id, req_id in p_to_req.items():
    for i, r in enumerate(csd.REQ_SPECS):
        if r[0] == req_id and p_id not in r[9]:
            csd.REQ_SPECS[i] = r[:9] + (r[9] + [p_id],) + r[10:]

# Build Canonical Tasks (TASK-0001..TASK-0046)
TASK_SPECS = [
    ("TASK-0001", "FOUNDATION_ABI", "Preserve ARMv7 iOS 9.3.5 Foundation, TLS, Static Codecs & Opaque FFI Registries", "CORE_FOUNDATION", [], ["T01"], ["Native ABI, toolchain, codecs, TLS, and opaque registries already CI-validated; preserve without regression."], "IMPLEMENTED_OFFLINE_CI_PENDING_PHYSICAL", ["native/abi", "native/media", ".github/workflows/zapfast-p43.yml"]),
    ("TASK-0002", "FOUNDATION_ABI", "Modularize zfl_live.rs / ZFLLiveBackend.m & Adopt Typed Cross-Layer DTOs + Pure-Rust Core Reuse", "ARCHITECTURE_MODULARIZATION", ["TASK-0001"], ["T01", "T05"], ["Split monolithic zfl_live.rs (14.8kL) & ZFLLiveBackend.m (7.1kL); adopt typed DTOs; reuse crmne/zapfast pure-Rust modules (markup, bidi, mentions, geo, sticker_meta, sticker_search, timestretch, video_rate, safety, transcript, target, privacy, app_lock)."], "OPEN", ["native/abi", "native/core", "native/ui"]),
    ("TASK-0003", "FOUNDATION_ABI", "Enforce 512 MB A5 Memory Budget, Bounded Caches & Viewport Animation Pause", "CORE_FOUNDATION", ["TASK-0002"], ["T19", "T24"], ["Enforce bounded texture/animation caches, pause offscreen GIF/sticker/video decoders, and verify memory warning eviction."], "OPEN", ["native/ui", "native/media"]),
    ("TASK-0004", "FOUNDATION_ABI", "Unify URL Scheme, SSRF, Path Traversal & Legacy Dir Migration Guard", "CORE_FOUNDATION", ["TASK-0002"], ["T16", "T17"], ["Wire unified safety boundary module across links, previews, downloads, and legacy directory migration."], "OPEN", ["native/core", "native/ui"]),
    ("TASK-0005", "AUTH_SESSION", "Preserve Isolated Signal/Session SQLite & Harden QR/Pairing-Code Flow", "AUTH_SESSION", ["TASK-0001"], ["T03"], ["Preserve session isolation and 515 reconnect fix; verify QR vector rendering & code TTL/epoch UI."], "PARTIAL_OFFLINE_UI_PENDING", ["native/abi", "native/ui"]),
    ("TASK-0006", "AUTH_SESSION", "Implement Happy Eyeballs Transport & Real SOCKS5/HTTP Proxy Enforcement", "AUTH_SESSION", ["TASK-0002", "TASK-0005"], ["T03", "T22"], ["Replace plan-only proxy state with real proxy routing across WhatsApp WebSocket, media CDN, and link previews; adopt RFC 8305 Happy Eyeballs."], "OPEN", ["native/abi", "native/net"]),
    ("TASK-0007", "AUTH_SESSION", "Fix Background/Foreground Lifecycle, Generation-Guarded Reconnect & Non-Destructive Unlink", "AUTH_SESSION", ["TASK-0002", "TASK-0005"], ["T20", "T22"], ["Eliminate stale queued actions, enforce ReconnectGenerationGuard across real iOS lifecycle, verify unlink/quarantine truthfulness."], "PARTIAL_OFFLINE_PHYSICAL_PENDING", ["native/abi", "native/ui"]),
    ("TASK-0008", "AUTH_SESSION", "Implement Multi-Account Local Isolation, Keychain Namespacing & Switcher", "AUTH_SESSION", ["TASK-0005", "TASK-0009"], ["T03", "T22"], ["Isolate session, archive, settings, drafts, media cache, and mute state per AccountId; build account switcher popover."], "OPEN", ["native/abi", "native/archive", "native/ui"]),
    ("TASK-0009", "ARCHIVE_DURABILITY", "Preserve Keychain AEAD Archive, Nonce Ledger & H01-H04 Durability Core", "ARCHIVE_PERSISTENCE", ["TASK-0001"], ["T04", "H01", "H02", "H03", "H04"], ["Retain PersonalArchive format=2, ProductionAnchor ZFLANC4, POSIX flock WriterLease, H03 RecoveryManifest ZFLREC4, mode=2 read-only, and H04 Option A."], "IMPLEMENTED_OFFLINE_CI_PENDING_PHYSICAL", ["native/archive", "native/abi"]),
    ("TASK-0010", "ARCHIVE_DURABILITY", "Store Lossless Raw Protobuf Payloads & Consolidate Aux Stores into H01-Protected Tables", "ARCHIVE_PERSISTENCE", ["TASK-0002", "TASK-0009"], ["T04", "T06", "T10"], ["Stop stripping unknown message fields at archive_message; move drafts, stickers, app-state sets, and call history into authenticated SQLite tables."], "OPEN", ["native/archive", "native/abi"]),
    ("TASK-0011", "UI_DESIGN_SYSTEM", "Implement Design Tokens (21-Role Palette, Built-in Themes, Typography, 94 Vector Icons)", "UI_PARITY", ["TASK-0002"], ["T05"], ["Build UIKit theme engine matching crmne/zapfast Palettes (Default Dark/Light, Messages Dark/Light, custom JSON), Inter/system typography, and Lucide/custom vector icons."], "OPEN", ["native/ui"]),
    ("TASK-0012", "UI_DESIGN_SYSTEM", "Build Adaptive iPad Navigation Rail & 3-Pane/1-Pane UISplitViewController Shell", "UI_PARITY", ["TASK-0011"], ["T05"], ["Replace basic 3-tab Ninegram shell with persistent rail destinations (Chats, Calls, Starred, Archived, Locked, Settings, Account) and responsive split view."], "OPEN", ["native/ui"]),
    ("TASK-0013", "UI_DESIGN_SYSTEM", "Build Structured Bubble UIKit Cell, Footer Ticks & Anchored Reaction Pills", "UI_PARITY", ["TASK-0011"], ["T07", "T09"], ["Replace Ninegram 90L NGMessageCell & ZFLDisplayText concatenation with typed structured subviews (sender header, quote, rich card, footer ticks, reaction pills)."], "OPEN", ["native/ui"]),
    ("TASK-0014", "AUTH_SESSION", "Build Dedicated Login & Linking UIKit Card (QR + Phone Code + Sync Progress)", "UI_PARITY", ["TASK-0005", "TASK-0011"], ["T03"], ["Replace ZFLAccount pairing alert sheets with centered Login/Pairing screen matching crmne/zapfast ui/login.rs."], "OPEN", ["native/ui"]),
    ("TASK-0017", "CHATS_NAVIGATION", "Build Chat List Panel (Search, Filter Chips, Draft/Tick/Typing Rows, Context Menu)", "UI_PARITY", ["TASK-0012", "TASK-0013"], ["T07", "T10"], ["Implement 68pt rows, avatar initials/PFP, draft/tick/typing preview, unread/pin/mute/lock badges, All/Unread/Favorites/Groups/Archived/Locked/Labels chips, and context menu."], "OPEN", ["native/ui"]),
    ("TASK-0018", "MESSAGING_CORE", "Wire Structured Text Send, Markup/Bidi Renderer, Self-Chat Ticks, Message Info & Reactions", "MESSAGING_PARITY", ["TASK-0002", "TASK-0013"], ["T07", "T09"], ["Connect markup.rs/bidi.rs/transcript.rs, fix self-chat own-read tick semantics, build Message Info sheet, and implement click-to-toggle + custom emoji reaction picker."], "OPEN", ["native/abi", "native/ui"]),
    ("TASK-0019", "MESSAGING_CORE", "Build Rich Multiline Composer (@Mentions, :Emoji:, Quote/Edit Banner, Formatting, Enter Toggle)", "MESSAGING_PARITY", ["TASK-0013", "TASK-0018"], ["T08", "T09"], ["Replace 79L NGChatInputBar with rich multiline composer supporting @mentions, @all guard, private reply, edit rollback, delete-for-me/everyone, and Cut/Copy/SelectAll/Paste."], "OPEN", ["native/ui", "native/abi"]),
    ("TASK-0020", "MESSAGING_CORE", "Implement Multi-Message Selection Mode, Formatted Transcript Copy & Multi-Recipient Forward", "MESSAGING_PARITY", ["TASK-0018", "TASK-0019"], ["T09", "T18"], ["Implement multi-select mode with range/drag/auto-scroll, WhatsApp transcript copy, and searchable multi-recipient forward dialog excluding view-once/locked."], "OPEN", ["native/ui", "native/abi"]),
    ("TASK-0021", "HISTORY_SEARCH_DRAFTS", "Fix Initial History Sync Queueing, On-Demand Phone History & Controlled Prefetch/Backoff", "HISTORY_PARITY", ["TASK-0002", "TASK-0010"], ["T06"], ["Fix empty answered=true bug, expand chunk queue/classification, support first-message-absent phone requests, and wire bounded prefetch/backoff."], "OPEN", ["native/abi", "native/ui"]),
    ("TASK-0022", "HISTORY_SEARCH_DRAFTS", "Implement Durable Per-Chat Drafts/Undo, In-Chat Search Pane w/ Calendar & Unread/Date Indicators", "HISTORY_PARITY", ["TASK-0010", "TASK-0019"], ["T10"], ["Persist per-chat drafts & undo, build docked/overlay Search pane with calendar date filter, unread divider, unread mention jump, and floating date pill."], "OPEN", ["native/ui", "native/archive"]),
    ("TASK-0023", "HISTORY_SEARCH_DRAFTS", "Implement Starred Messages, 3-Pin Message Banner/Sync, Local Labels (20) & Authoritative App-State", "HISTORY_PARITY", ["TASK-0010", "TASK-0017"], ["T10"], ["Add Starred view + sync recovery, 3-pin cap + banner + synced pin restore (#1284), 20 local colored Labels, and Keep-Chats-Archived app-state sync."], "OPEN", ["native/abi", "native/archive", "native/ui"]),
    ("TASK-0024", "GROUPS_CONTACTS", "Implement Verified Contact Directory, Profile Picture Pipeline, Deep Links & New Chat/Contact", "CONTACTS_PARITY", ["TASK-0010", "TASK-0017"], ["T07"], ["Fix PN/LID name resolution (zero raw @lid/hex leaks), fetch/cache contact/group/self PFPs, parse wa.me/whatsapp:// deep links safely, and build New Chat/Contact modals."], "OPEN", ["native/abi", "native/ui"]),
    ("TASK-0025", "GROUPS_CONTACTS", "Build Contact/Group Info Panel, 2-Step Group Creation, Admin/Invite Links, Timers & Broadcasts", "GROUPS_PARITY", ["TASK-0024", "TASK-0050" if False else "TASK-0012"], ["T08", "T09"], ["Build Info pane (overview, shared Media/Docs/Links tabs, common groups, members, permissions, invite links), 2-step New Group, real timer sync, broadcast routing, channel/bot formatting."], "OPEN", ["native/abi", "native/ui"]),
    ("TASK-0026", "MEDIA_IMAGES_VIDEO_DOCS", "Preserve Streaming Media Transport (>32MiB), Image Conversion, Cache Stats & Expired Re-Upload", "MEDIA_PARITY", ["TASK-0002", "TASK-0010"], ["T11", "T12", "T19"], ["Preserve >32MiB streaming transport & JPEG/HEIC matrix, fix disk/archive-commit completion checks, wire MediaRetryNotification re-upload, and track per-category cache stats."], "PARTIAL_OFFLINE_UI_PENDING", ["native/abi", "native/media"]),
    ("TASK-0027", "MEDIA_IMAGES_VIDEO_DOCS", "Build Album Grids (Protocol+Loose), Inline Staging Strip, Image Crop/Rotate Editor & Media Viewer", "MEDIA_PARITY", ["TASK-0013", "TASK-0026"], ["T12", "T18", "T19"], ["Implement protocol+loose album grouping w/ pause split (#1292), inline 56pt staging strip + draft preservation (#1279), 8-handle crop/rotate editor, and full-window viewer w/ filmstrip & sender header."], "OPEN", ["native/ui", "native/abi"]),
    ("TASK-0028", "MEDIA_IMAGES_VIDEO_DOCS", "Implement In-Place Video/PTV Player, 2-Line Document Card, PTT 300s/Waveform & WSOLA Voice Bar", "MEDIA_PARITY", ["TASK-0013", "TASK-0026"], ["T13", "T14", "T16"], ["Build inline MP4/PTV player, 2-line document card (#1308) w/ Open-In cleanup, PTT 300s/64-bar waveform + 3600s Opus cap, WSOLA 1x/1.5x/2x speed, and cross-chat 44pt voice bar."], "OPEN", ["native/ui", "native/media", "native/abi"]),
    ("TASK-0029", "VOICE_AUDIO_STICKERS_GIFS", "Build 3-Tab Emoji/GIF/Sticker Picker, Autonomous Sticker Import/Maker, Shelves & Sync", "STICKERS_GIFS_PARITY", ["TASK-0010", "TASK-0026"], ["T15"], ["Build Emoji (CLDR #1044) / GIF (GIPHY w/ pause) / Sticker (5 shelves) picker, autonomous import (.wastickers/Signal/Photos) replacing helper app, Sticker Maker, bidirectional favorite/recent sync, and Lottie F fallback."], "OPEN", ["native/ui", "native/media", "native/abi"]),
    ("TASK-0030", "RICH_CONTENT", "Implement Rich Content Cards (Link Preview, Motion Photo, Location, vCard, Polls, Interactive, Unsupported)", "RICH_PARITY", ["TASK-0013", "TASK-0018"], ["T17"], ["Fix interactive_buttons/poll schema mismatch, add privacy-checked link previews, motion photo toggle, geo.rs location parser + live fallback, vCard, Poll create/results, and neutral Unsupported markers."], "OPEN", ["native/abi", "native/ui"]),
    ("TASK-0031", "CALLS_VOIP", "Fix VoIP Camera Switch Rollback, Encoder/Capture Sync, Adaptive Bitrate & Preserve Audio/Video Core", "VOIP_PARITY", ["TASK-0002", "TASK-0007"], ["T02", "T23"], ["Fix A13-105 camera rollback, A13-106 encoder/capture coordination & VT errors, A13-071/089/090/101-104, and replace fixed 352x288 with adaptive 480p/540p/720p bitrate."], "PARTIAL_OFFLINE_DEFECTS_OPEN", ["native/ui", "native/abi", "native/media"]),
    ("TASK-0032", "CALLS_VOIP", "Build Full Call Surface (PiP, Group Tiles, Device Picker, Minimized Strip), Calls Tab & In-Chat Call Bubbles", "VOIP_PARITY", ["TASK-0012", "TASK-0031"], ["T23"], ["Build incoming/active/group call views, minimized bottom strip, unified Calls tab (All/Missed), in-chat call bubbles, and preserve Call Link create/join."], "OPEN", ["native/ui", "native/abi"]),
    ("TASK-0033", "PRIVACY_LOCK_NOTIFICATIONS", "Implement 7 Server Privacy Categories, Blocked Contacts, Chat Lock & Full Local App Lock", "PRIVACY_LOCK_PARITY", ["TASK-0010", "TASK-0012"], ["T10", "T21"], ["Wire 7 WhatsApp privacy categories + Blocked Contacts list, enforce Chat Lock redaction across all surfaces, and build App Lock screen with slow verifier, backoff & destructive unlink recovery."], "OPEN", ["native/abi", "native/ui"]),
    ("TASK-0034", "PRIVACY_LOCK_NOTIFICATIONS", "Implement Privacy-Safe Local Notifications, 10-Min Repeat Throttle & iOS 9.3.5 Boundary", "PRIVACY_LOCK_PARITY", ["TASK-0007", "TASK-0033"], ["T21"], ["Enforce account/chat mute, redaction behind lock/pref, 10-minute repeat throttle with mention override, click-to-message jump, and honest iOS 9.3.5 foreground limits."], "PARTIAL_OFFLINE_UI_PENDING", ["native/ui", "native/abi"]),
    ("TASK-0035", "SETTINGS_THEMES_I18N", "Build Searchable 8-Section Settings, Themes/Wallpaper UI, Own Profile (Photo/Name/About/Devices) & Files", "SETTINGS_PARITY", ["TASK-0011", "TASK-0033"], ["T22"], ["Build 8-section searchable Settings, versioned JSON settings migration, theme/wallpaper pickers, own profile editor + linked devices list, storage breakdown, and remove technical rows from product UI."], "OPEN", ["native/ui", "native/abi"]),
    ("TASK-0036", "SETTINGS_THEMES_I18N", "Fix Streaming Cancellable Chat Export (UTF-8 Text + Optional Downloaded Media ZIP)", "SETTINGS_PARITY", ["TASK-0026", "TASK-0035"], ["T22"], ["Expose live cancellable export job handle, remove 16-page cap, include UTC timestamps/senders/captions + optional media ZIP, enforce locked/view-once exclusion & plaintext warning."], "OPEN", ["native/abi", "native/ui"]),
    ("TASK-0037", "ACCESSIBILITY_ERGONOMICS", "Implement VoiceOver Accessibility Tree, Focus Restoration & iPad UIKeyCommand Shortcuts", "A11Y_ERGONOMICS", ["TASK-0017", "TASK-0018"], ["T05", "T24"], ["Add UIAccessibility labels/roles/traits (redacted when locked), preserve VoiceOver focus on update/delete/modal close, and wire UIKeyCommand shortcuts + Shortcuts overlay."], "OPEN", ["native/ui"]),
    ("TASK-0040", "PACKAGING_QUALIFICATION", "Maintain Dual-IPA Packaging (D05), Mach-O/CodeDirectory Audit, Verified SBOM & GPL-Free Assets", "PACKAGING_QUALIFICATION", ["TASK-0001", "TASK-0035"], ["T25"], ["Preserve Normal vs SSH IPA separation, remove/avoid any GPL-2.0 Pidgin sounds, maintain SPDX 2.3 SBOM and Mach-O/DER entitlement verification."], "IMPLEMENTED_BASELINE_REVERIFY_AT_FINAL", [".github/workflows/zapfast-p43.yml", "scripts/generate-sbom.py", "scripts/verify_macho_ipa.py"]),
    ("TASK-0041", "PACKAGING_QUALIFICATION", "Extend Synthetic Offline Tour (249 apply_flags / 261 Total Scenarios), Redacted Log Export & Host/Visual Diff Harness", "PACKAGING_QUALIFICATION", ["TASK-0003", "TASK-0037"], ["T24"], ["Build user-accessible redacted log export and deterministic synthetic offline tour covering all 249 Desktop apply_flags states (reconciled from preliminary 234 count; +12 CLI switches), component layout assertions, and A5 RSS benchmarks."], "OPEN", ["native/ui", "scripts"]),
    ("TASK-0042", "PACKAGING_QUALIFICATION", "Execute Physical iPad2,4 A5 Hardware & Permission Qualification (T02/T24/T26 Pre-Gate)", "PHYSICAL_ACCEPTANCE", ["TASK-0040", "TASK-0041"], ["T02", "T24", "T26"], ["Execute physical permission dialogs, A5 512MB RSS/CPU/FPS/battery benchmarks, and SSH isolated staging on iPad2,4 iOS 9.3.5."], "BLOCKED_PHYSICAL_AUTH", ["scripts", "docs/ssh-acceptance-runbook.md"]),
    ("TASK-0043", "PACKAGING_QUALIFICATION", "Execute Physical Visual & Interaction Parity Acceptance (A12-018) Against Reference Corpus", "PHYSICAL_ACCEPTANCE", ["TASK-0037", "TASK-0042"], ["T26"], ["Capture sanitized synthetic iPad2,4 screenshots across portrait/landscape/themes and verify component geometry, typography, ticks, bubbles, and VoiceOver parity against reference."], "BLOCKED_PHYSICAL_AUTH", ["scripts", "UI-SPEC.md"]),
    ("TASK-0044", "PACKAGING_QUALIFICATION", "Execute Live WhatsApp End-to-End Interoperability & Final Implementation Acceptance (T26)", "PHYSICAL_ACCEPTANCE", ["TASK-0030", "TASK-0032", "TASK-0036", "TASK-0043"], ["T26"], ["Validate end-to-end live WhatsApp pairing, history sync, messaging, media, stickers, calls, privacy, and archive durability on exact final candidate."], "BLOCKED_PHYSICAL_AUTH", ["docs/p7-physical-qualification.md"]),
    ("TASK-0045", "ARCHIVE_DURABILITY", "Execute Final-Hardening H01-H05 Extended Fault-Injection & Physical Verification", "FINAL_HARDENING", ["TASK-0009", "TASK-0044"], ["H01", "H02", "H03", "H04", "H05"], ["After T26 acceptance, run physical power-loss/crash-window/corruption/rollback fault qualification for H01-H05 preserving H04 Option A."], "BLOCKED_POST_T26", ["native/archive", "scripts/test-archive-hardening-h05.py"]),
]

# Canonical Tests (TEST-0001..TEST-0058)
TEST_SPECS = [
    ("TEST-0001", "HOST_AND_CI", "ARMv7 Toolchain, Mach-O CodeDirectory, DER Entitlements & SPDX 2.3 SBOM", ["A01-01", "A01-02", "A01-05", "A01-06", "A01-07", "A01-08", "A01-09"]),
    ("TEST-0002", "HOST_AND_CI", "Strict TLS Build Guard & Zero Background/Daemon Network Verification", ["A00-01", "A00-02", "A00-04", "A03-08"]),
    ("TEST-0003", "HOST_AND_CI", "Opaque FFI Registry Sequence/Slot/Parity & Multi-Thread Aliasing Stress Test", ["A01-03", "A01-04"]),
    ("TEST-0004", "HOST_AND_CI", "Modular Typed DTO Serialization & Pure-Rust Core Unit Suites", ["A00-03", "A01-01"]),
    ("TEST-0005", "HOST_AND_CI", "Post-Exec Isolated RSS Accounting & Offscreen Decoder Pause Budget", ["A07-01", "A07-02", "A07-03", "A07-05", "A07-06", "A07-07"]),
    ("TEST-0006", "HOST_AND_CI", "URL Scheme Allowlist, SSRF Private-IP Rejection & Symlink-Safe Filename Checks", ["A05-12"]),
    ("TEST-0007", "LIVE_AND_HOST", "QR Crisp Rendering, Phone Pairing Code Flow & Pre-Ready 515 Reconnect", ["A03-01", "A03-03"]),
    ("TEST-0008", "HOST_AND_CI", "Session SQLite Isolation, Probe & Single-Device Key Verification", ["A03-01", "A03-09"]),
    ("TEST-0009", "HOST_AND_LIVE", "Happy Eyeballs IPv4/IPv6 Fallback & SOCKS5/HTTP Proxy End-to-End Routing", ["A03-05"]),
    ("TEST-0010", "HOST_AND_PHYSICAL", "Foreground/Background Lifecycle, ReconnectGenerationGuard & Zero Stale Replay", ["A03-02", "A03-04", "A03-06", "A03-07"]),
    ("TEST-0011", "LIVE_AND_HOST", "Explicit Unlink, Non-Destructive Quarantine & Start-Over Preservation", ["A03-09"]),
    ("TEST-0012", "HOST_AND_UI", "Multi-Account Isolation (DBs, Drafts, Caches, Mute Bell) & Switcher UI", ["A03-09"]),
    ("TEST-0013", "HOST_AND_CI", "Keychain AEAD Archive Encryption, Locked-vs-Missing Key & Nonce Burn", ["A02-01", "A02-07", "A02-11"]),
    ("TEST-0014", "HOST_AND_CI", "ProductionAnchor ZFLANC4 Interior-Tamper Detection, WriterLease flock & Read-Only mode=2", ["A02-02", "A02-03", "A02-04", "A02-05", "A02-08", "A08-01", "A08-02", "A08-04", "A08-05"]),
    ("TEST-0015", "HOST_AND_CI", "H03 Streaming RecoveryManifest ZFLREC4, Promotion Journal & Truthful Rollback", ["A02-06", "A02-09", "A02-10", "A02-12", "A08-03"]),
    ("TEST-0016", "HOST_AND_CI", "Lossless Raw Protobuf Retention, Aux SQLite Migration & Legacy Dir Migration", ["A02-06", "A07-04"]),
    ("TEST-0017", "UI_AND_VISUAL", "Adaptive iPad Rail & 3-Pane/1-Pane UISplitViewController Portrait/Landscape Layout", ["A00-05", "A00-06", "A00-07", "A00-08"]),
    ("TEST-0018", "UI_AND_VISUAL", "Chat List Rows, Draft/Tick/Typing Previews & Sorting Regression", ["A04-02", "A04-07"]),
    ("TEST-0019", "UI_AND_HOST", "Chat List Filter Chips, Local Labels (20), Keep-Archived & Authoritative App-State Sync", ["A04-07", "A04-10"]),
    ("TEST-0020", "UI_AND_VISUAL", "Back/Forward Navigation Stack & Per-Chat Scroll Continuity", ["A04-03"]),
    ("TEST-0021", "HOST_AND_UI", "Deep-Link (wa.me, whatsapp://, invite) Safe Parse & Draft-Preserving Prefill", ["A04-07"]),
    ("TEST-0022", "UI_AND_LIVE", "New Chat & New Contact libphonenumber Normalization & Save-to-Phone Flow", ["A04-01"]),
    ("TEST-0023", "UI_AND_VISUAL", "Structured Bubble Layout (Zero Concatenation), Unread Divider, Mention Jump & Date Pill", ["A04-02", "A04-05"]),
    ("TEST-0024", "LIVE_AND_HOST", "Direct, Group & Self-Chat Text Send, Monotonic Same-Second Order & No Auto-Retry", ["A04-02", "A04-10"]),
    ("TEST-0025", "UI_AND_LIVE", "Graphical Delivery Ticks, Self-Chat Own-Read Semantics & Message Info Sheet", ["A04-02", "A04-05"]),
    ("TEST-0026", "HOST_AND_UI", "WhatsApp Markup Parser, Clickable Spans, Mixed RTL/Bidi & Composer Edit Menu", ["A04-05"]),
    ("TEST-0027", "HOST_AND_UI", "Accent-Insensitive @Mention Completion, @all Admin Guard & Human Name Resolution", ["A04-01", "A04-05"]),
    ("TEST-0028", "UI_AND_LIVE", "Quoted Reply Preview, Jump-to-Quoted Highlight & Group Private Reply", ["A04-05"]),
    ("TEST-0029", "HOST_AND_LIVE", "Edit Failure Text Preservation, Delete-for-Me/Everyone & Multi-Delete Eligibility", ["A04-05", "A04-10"]),
    ("TEST-0030", "HOST_AND_UI", "Multi-Recipient Forward Picker, Review Footer & View-Once/Locked Exclusion", ["A04-08"]),
    ("TEST-0031", "HOST_AND_UI", "Anchored Reaction Pills, Quick Bar, Click-to-Toggle, Reactor Popover & Actor Ordering", ["A04-06"]),
    ("TEST-0032", "HOST_AND_LIVE", "Initial History Sync, Bounded Keyset Paging, On-Demand Phone Fetch & Prefetch Backoff", ["A04-03"]),
    ("TEST-0033", "HOST_AND_UI", "Per-Account/Chat Durable Drafts, Undo Isolation, Attachment-Discard Keep & Refused Restore", ["A04-07"]),
    ("TEST-0034", "HOST_AND_UI", "400-Row Multi-Selection Auto-Scroll & Formatted WhatsApp Transcript Copy", ["A04-08"]),
    ("TEST-0035", "HOST_AND_UI", "Global & In-Chat Search, Calendar Day Filter, Highlight & Privacy Exclusions", ["A04-07"]),
    ("TEST-0036", "HOST_AND_LIVE", "Starred Messages Sync & 3-Pin Cap / Banner Cycle / Synced Pin Restore / Expiry", ["A04-07"]),
    ("TEST-0037", "HOST_AND_LIVE", "PN/LID Directory Alias Merge, Name Precedence & Bounded Profile Picture Cache", ["A04-01"]),
    ("TEST-0038", "UI_AND_LIVE", "Info Panel (Shared Media/Docs/Links, Common Groups), 2-Step New Group & Group Admin/Invite Links", ["A04-04"]),
    ("TEST-0039", "HOST_AND_LIVE", "Disappearing Timer Server ACK/Readback, Broadcast Routing & Channel/Bot Classification", ["A04-04", "A04-10"]),
    ("TEST-0040", "HOST_AND_LIVE", "File-Backed Streaming Media (>32 MiB), Disk Reserve, Progress/Cancel, Eviction & Re-Upload", ["A05-01", "A05-02", "A05-03", "A05-11", "A05-12"]),
    ("TEST-0041", "HOST_AND_UI", "Image Format Matrix (JPEG Original, PNG/WebP/BMP/TIFF Convert, HEIC/RAW Document Fallback)", ["A05-04", "A05-05"]),
    ("TEST-0042", "UI_AND_VISUAL", "Protocol & Loose Album Grids (#1292 Pause Split), Staging Strip, View-Once & Crop/Rotate Editor", ["A05-04", "A05-05", "A05-09"]),
    ("TEST-0043", "UI_AND_VISUAL", "Media Viewer (Filmstrip, Zoom, Sender Header) & Inline Video/Round PTV Playback", ["A05-06", "A05-11"]),
    ("TEST-0044", "HOST_AND_UI", "Document Card 2-Line Wrap (#1308), Page Count, Original Bytes & Open-In Ownership", ["A05-09", "A05-11"]),
    ("TEST-0045", "HOST_AND_UI", "Ordinary Audio Formats, PTT 300s/64-Bar Waveform, 3600s Opus Cap & WSOLA Voice Bar", ["A05-06", "A05-07"]),
    ("TEST-0046", "HOST_AND_UI", "3-Tab Picker (CLDR Emoji, GIPHY, 5 Sticker Shelves), Autonomous Import/Maker & Lottie Fallback", ["A05-08", "A05-10"]),
    ("TEST-0047", "HOST_AND_LIVE", "Rich Cards: Link Preview SSRF/Privacy, Motion Photo, Location Parser, vCard, Poll & Interactive List", ["A05-10", "A04-06"]),
    ("TEST-0048", "HOST_AND_PHYSICAL", "VoIP 1:1 & Group Calls, Camera Rollback, Bitrate Tiers, Call Surface/Strip, Calls Tab & Call Links", ["A06-01", "A06-02", "A06-03", "A06-04", "A06-05", "A06-06", "A06-07", "A06-08", "A06-09", "A06-10", "A06-11", "A06-12"]),
    ("TEST-0049", "HOST_AND_UI", "7 Server Privacy Categories, Blocked List, Chat Lock, App Lock Backoff/Redaction & Notifications", ["A03-08", "A04-09"]),
    ("TEST-0050", "HOST_AND_UI", "Searchable 8-Section Settings, 21-Role Themes/Wallpapers, Profile/Devices, Dual-IPA & License Clearance", ["A01-08", "A01-09", "A04-09"]),
    ("TEST-0051", "HOST_AND_UI", "Streaming Cancellable UTF-8 + Media ZIP Chat Export with Locked/View-Once Exclusion", ["A04-09"]),
    ("TEST-0052", "PHYSICAL_A5", "iPad2,4 A5 512MB Representative Workload (RSS, CPU, FPS, Scroll Anchor, Battery)", ["A07-08", "A07-09"]),
    ("TEST-0053", "UI_AND_ACCESSIBILITY", "VoiceOver Traversal, Redacted Announcements, Focus Restoration & Hardware UIKeyCommand Matrix", ["A09-04"]),
    ("TEST-0054", "HOST_AND_UI", "Synthetic 249-Flag Offline Tour (261 Scenarios w/ CLI Switches) & Redacted Diagnostic Log Export (Zero PII)", ["A07-06"]),
    ("TEST-0055", "HOST_AND_PHYSICAL", "H01/H02 Extended Faults: SIGKILL WriterLease, Crash Windows A-D, Anchor Tamper & Epoch Burn", ["A02-04", "A02-05", "A02-07", "A02-08"]),
    ("TEST-0056", "HOST_AND_PHYSICAL", "H03/H05 Extended Faults: Mid-Promotion Power Loss, Disk Full, Truncated Recovery & Backup Preservation", ["A02-09", "A02-10"]),
    ("TEST-0057", "PHYSICAL_A5", "Physical Visual Diff & Screenshot Parity Acceptance (iPad2,4 vs Desktop Reference Corpus)", ["A09-01", "A09-02", "A09-05"]),
    ("TEST-0058", "PHYSICAL_LIVE_E2E", "Authorized Physical Live WhatsApp Interoperability & T26 Sign-Off Gate", ["A09-01", "A09-02", "A09-03", "A09-04", "A09-05", "A09-06"]),
]

# Build normalized Defects (DEF-0001..):
# Group ALL 80 A00..A11/SMOKE + 18 A12 + 128 A13 = 226 findings into atomic non-redundant root-cause DEFs!
# First, load all 80 A00..A11/SMOKE entries as baseline DEF-0001..DEF-0080 (preserving exact historical granularity,
# while flagging which ones are resolved offline vs partially superseded at UI/parity level by A12/A13).
# Then deduplicate A12 (18) + A13 (128) = 146 findings into atomic semantic DEFs (merging exact/symptom duplicates,
# separating distinct root causes, and linking cross-references!).

# Map A00..A11 findings to affected REQs, TASKs, TESTs
A11_DOMAIN_MAP = {
    "SMOKE-01": ("PACKAGING_QUALIFICATION", "REQ-0090", "TASK-0040", "TEST-0050"),
    "SMOKE-02": ("AUTH_SESSION", "REQ-0012", "TASK-0007", "TEST-0010"),
    "SMOKE-03": ("AUTH_SESSION", "REQ-0009", "TASK-0005", "TEST-0007"),
    "SMOKE-04": ("AUTH_SESSION", "REQ-0009", "TASK-0005", "TEST-0007"),
    "SMOKE-05": ("AUTH_SESSION", "REQ-0013", "TASK-0007", "TEST-0011"),
    "ZFL-A00-001": ("PACKAGING_QUALIFICATION", "REQ-0090", "TASK-0040", "TEST-0002"),
    "ZFL-A00-002": ("FOUNDATION_ABI", "REQ-0001", "TASK-0001", "TEST-0001"),
    "ZFL-A00-003": ("PACKAGING_QUALIFICATION", "REQ-0091", "TASK-0041", "TEST-0054"),
    "ZFL-A01-001": ("FOUNDATION_ABI", "REQ-0003", "TASK-0001", "TEST-0003"),
    "ZFL-A01-002": ("FOUNDATION_ABI", "REQ-0003", "TASK-0001", "TEST-0003"),
    "ZFL-A01-003": ("PACKAGING_QUALIFICATION", "REQ-0090", "TASK-0040", "TEST-0001"),
    "ZFL-A01-004": ("FOUNDATION_ABI", "REQ-0001", "TASK-0001", "TEST-0001"),
    "ZFL-A01-005": ("FOUNDATION_ABI", "REQ-0003", "TASK-0001", "TEST-0003"),
    "ZFL-A02-001": ("ARCHIVE_DURABILITY", "REQ-0017", "TASK-0009", "TEST-0013"),
    "ZFL-A02-002": ("ARCHIVE_DURABILITY", "REQ-0018", "TASK-0009", "TEST-0014"),
    "ZFL-A02-003": ("ARCHIVE_DURABILITY", "REQ-0020", "TASK-0009", "TEST-0015"),
    "ZFL-A02-004": ("ARCHIVE_DURABILITY", "REQ-0018", "TASK-0009", "TEST-0014"),
    "ZFL-A02-005": ("ARCHIVE_DURABILITY", "REQ-0020", "TASK-0009", "TEST-0015"),
    "ZFL-A03-001": ("AUTH_SESSION", "REQ-0012", "TASK-0007", "TEST-0010"),
    "ZFL-A03-002": ("AUTH_SESSION", "REQ-0012", "TASK-0007", "TEST-0010"),
    "ZFL-A03-003": ("PRIVACY_LOCK_NOTIFICATIONS", "REQ-0082", "TASK-0034", "TEST-0049"),
    "ZFL-A03-004": ("PRIVACY_LOCK_NOTIFICATIONS", "REQ-0079", "TASK-0033", "TEST-0049"),
    "ZFL-A03-005": ("AUTH_SESSION", "REQ-0013", "TASK-0007", "TEST-0011"),
    "ZFL-A03-006": ("AUTH_SESSION", "REQ-0014", "TASK-0008", "TEST-0012"),
    "ZFL-A03-007": ("AUTH_SESSION", "REQ-0009", "TASK-0005", "TEST-0007"),
    "ZFL-A04-001": ("GROUPS_CONTACTS", "REQ-0048", "TASK-0024", "TEST-0037"),
    "ZFL-A04-002": ("GROUPS_CONTACTS", "REQ-0051", "TASK-0025", "TEST-0038"),
    "ZFL-A04-003": ("MESSAGING_CORE", "REQ-0036", "TASK-0019", "TEST-0029"),
    "ZFL-A04-004": ("MESSAGING_CORE", "REQ-0039", "TASK-0018", "TEST-0031"),
    "ZFL-A04-005": ("CHATS_NAVIGATION", "REQ-0094", "TASK-0023", "TEST-0019"),
    "ZFL-A04-006": ("GROUPS_CONTACTS", "REQ-0052", "TASK-0025", "TEST-0039"),
    "ZFL-A04-007": ("MESSAGING_CORE", "REQ-0038", "TASK-0020", "TEST-0030"),
    "ZFL-A04-008": ("GROUPS_CONTACTS", "REQ-0048", "TASK-0024", "TEST-0037"),
    "ZFL-A04-009": ("GROUPS_CONTACTS", "REQ-0052", "TASK-0025", "TEST-0039"),
    "ZFL-A04-010": ("HISTORY_SEARCH_DRAFTS", "REQ-0044", "TASK-0022", "TEST-0035"),
    "ZFL-A04-011": ("HISTORY_SEARCH_DRAFTS", "REQ-0042", "TASK-0022", "TEST-0033"),
    "ZFL-A04-012": ("HISTORY_SEARCH_DRAFTS", "REQ-0040", "TASK-0021", "TEST-0032"),
    "ZFL-A04-013": ("SETTINGS_THEMES_I18N", "REQ-0086", "TASK-0036", "TEST-0051"),
    "ZFL-A05-001": ("MEDIA_IMAGES_VIDEO_DOCS", "REQ-0054", "TASK-0026", "TEST-0040"),
    "ZFL-A05-002": ("MEDIA_IMAGES_VIDEO_DOCS", "REQ-0054", "TASK-0026", "TEST-0040"),
    "ZFL-A05-003": ("MEDIA_IMAGES_VIDEO_DOCS", "REQ-0061", "TASK-0026", "TEST-0040"),
    "ZFL-A05-004": ("MEDIA_IMAGES_VIDEO_DOCS", "REQ-0054", "TASK-0026", "TEST-0040"),
    "ZFL-A05-005": ("VOICE_AUDIO_STICKERS_GIFS", "REQ-0068", "TASK-0029", "TEST-0046"),
    "ZFL-A05-006": ("VOICE_AUDIO_STICKERS_GIFS", "REQ-0068", "TASK-0029", "TEST-0046"),
    "ZFL-A05-007": ("VOICE_AUDIO_STICKERS_GIFS", "REQ-0063", "TASK-0028", "TEST-0045"),
    "ZFL-A05-008": ("VOICE_AUDIO_STICKERS_GIFS", "REQ-0063", "TASK-0028", "TEST-0045"),
    "ZFL-A05-009": ("MEDIA_IMAGES_VIDEO_DOCS", "REQ-0057", "TASK-0027", "TEST-0042"),
    "ZFL-A05-010": ("VOICE_AUDIO_STICKERS_GIFS", "REQ-0066", "TASK-0029", "TEST-0046"),
    "ZFL-A05-011": ("MEDIA_IMAGES_VIDEO_DOCS", "REQ-0060", "TASK-0028", "TEST-0044"),
    "ZFL-A05-012": ("RICH_CONTENT", "REQ-0069", "TASK-0030", "TEST-0047"),
    "ZFL-A06-001": ("CALLS_VOIP", "REQ-0075", "TASK-0031", "TEST-0048"),
    "ZFL-A06-002": ("CALLS_VOIP", "REQ-0075", "TASK-0031", "TEST-0048"),
    "ZFL-A06-003": ("CALLS_VOIP", "REQ-0075", "TASK-0031", "TEST-0048"),
    "ZFL-A06-004": ("CALLS_VOIP", "REQ-0075", "TASK-0031", "TEST-0048"),
    "ZFL-A06-005": ("CALLS_VOIP", "REQ-0077", "TASK-0032", "TEST-0048"),
    "ZFL-A06-006": ("CALLS_VOIP", "REQ-0075", "TASK-0031", "TEST-0048"),
    "ZFL-A06-007": ("CALLS_VOIP", "REQ-0075", "TASK-0031", "TEST-0048"),
    "ZFL-A06-008": ("CALLS_VOIP", "REQ-0075", "TASK-0031", "TEST-0048"),
    "ZFL-A06-009": ("CALLS_VOIP", "REQ-0075", "TASK-0031", "TEST-0048"),
    "ZFL-A06-010": ("CALLS_VOIP", "REQ-0075", "TASK-0031", "TEST-0048"),
    "ZFL-A06-011": ("CALLS_VOIP", "REQ-0075", "TASK-0031", "TEST-0048"),
    "ZFL-A06-012": ("CALLS_VOIP", "REQ-0075", "TASK-0031", "TEST-0048"),
    "ZFL-A06-013": ("CALLS_VOIP", "REQ-0075", "TASK-0031", "TEST-0048"),
    "ZFL-A06-014": ("CALLS_VOIP", "REQ-0075", "TASK-0031", "TEST-0048"),
    "ZFL-A06-015": ("CALLS_VOIP", "REQ-0075", "TASK-0031", "TEST-0048"),
    "ZFL-A06-016": ("CALLS_VOIP", "REQ-0078", "TASK-0032", "TEST-0048"),
    "ZFL-A07-001": ("FOUNDATION_ABI", "REQ-0005", "TASK-0003", "TEST-0005"),
    "ZFL-A07-002": ("CHATS_NAVIGATION", "REQ-0023", "TASK-0017", "TEST-0018"),
    "ZFL-A07-003": ("FOUNDATION_ABI", "REQ-0005", "TASK-0003", "TEST-0005"),
    "ZFL-A07-004": ("PACKAGING_QUALIFICATION", "REQ-0005", "TASK-0041", "TEST-0005"),
    "ZFL-A07-005": ("PRIVACY_LOCK_NOTIFICATIONS", "REQ-0082", "TASK-0034", "TEST-0049"),
    "ZFL-A09-001": ("PACKAGING_QUALIFICATION", "REQ-0090", "TASK-0042", "TEST-0058"),
    "ZFL-A09-002": ("PACKAGING_QUALIFICATION", "REQ-0097", "TASK-0042", "TEST-0058"),
    "ZFL-A09-003": ("PACKAGING_QUALIFICATION", "REQ-0092", "TASK-0042", "TEST-0058"),
    "ZFL-A10-001": ("PACKAGING_QUALIFICATION", "REQ-0091", "TASK-0041", "TEST-0054"),
    "ZFL-A10-002": ("ARCHIVE_DURABILITY", "REQ-0020", "TASK-0009", "TEST-0015"),
    "ZFL-A10-003": ("PACKAGING_QUALIFICATION", "REQ-0090", "TASK-0040", "TEST-0001"),
    "ZFL-A10-004": ("PACKAGING_QUALIFICATION", "REQ-0091", "TASK-0041", "TEST-0054"),
    "ZFL-A10-005": ("PACKAGING_QUALIFICATION", "REQ-0090", "TASK-0040", "TEST-0001"),
    "ZFL-A10-006": ("CALLS_VOIP", "REQ-0075", "TASK-0031", "TEST-0048"),
}

# Deduplicated Open/Audit Defects from A12 (18) + A13 (128) = 146 findings -> 66 atomic root-cause DEFs!
# Each tuple: (id, sev, domain, title, root_cause, status, reqs, tasks, tests, orig_ids, dedup_note)
OPEN_DEF_SPECS = [
    ("DEF-0081", "P1", "CHATS_NAVIGATION", "ZFLDisplayText concatenation + Ninegram single-UILabel NGMessageCell",
     "ZFLLiveBackend.m L974-1056 flattens body, quote, mentions, rich content, flags, reactions, and delivery into one NSString inside Ninegram's 90-line UILabel NGMessageCell.",
     "OPEN_PARITY_GAP", ["REQ-0028", "REQ-0030", "REQ-0035", "REQ-0039"], ["TASK-0013", "TASK-0018"], ["TEST-0023"],
     ["ZFL-A12-012", "ZFL-A12-016", "A13-008", "A13-107"],
     "Root-cause consolidation: ZFL-A12-012 (bubble renderer), ZFL-A12-016 (badges/flags concatenated), A13-008 (rich content flattened), and A13-107 (Ninegram NGMessageCell limit) share one UI presentation root cause."),
    ("DEF-0082", "P1", "MESSAGING_CORE", "Missing graphical delivery tick icons & invalid self-chat own-read mapping",
     "Legacy renders text labels ('Own read event', 'Played event') inside bubble body; DeliveryRank/MergeDelivery conflates own-device receipt with third-party read and lacks per-recipient Message Info sheet.",
     "OPEN_PARITY_GAP", ["REQ-0030", "REQ-0031"], ["TASK-0013", "TASK-0018"], ["TEST-0025"],
     ["ZFL-A12-013", "A13-005", "A13-020", "A13-116"],
     "Merged semantic overlap across delivery tick icons (A12-013), receipt info detail (A13-005), per-recipient receipts (A13-020), and missing Message Info UI (A13-116)."),
    ("DEF-0083", "P1", "MESSAGING_CORE", "Reactions truncated to 2 options, flattened in text, missing click-toggle & actor ordering",
     "Message action sheet hardcodes only 👍 and ❤️, reactions are appended as plain text, tap-existing-pill toggle (#1318) & reactor popover are absent, and reaction removal discards per-actor ordering barrier (R5679-5691).",
     "OPEN_PARITY_GAP", ["REQ-0039", "REQ-0101"], ["TASK-0018", "TASK-0020"], ["TEST-0031"],
     ["ZFL-A12-014", "A13-003", "A13-093", "A13-123"],
     "Merged A12-014 + A13-003 (2-emoji menu) + A13-093 (actor ordering barrier) + A13-123 (click-toggle & pins part split cleanly with DEF-0104)."),
    ("DEF-0084", "P1", "MESSAGING_CORE", "Raw PN/LID/Participant identifiers & hex quote IDs exposed in UI",
     "UIKit cells and reply renderer expose raw @lid digits, hex message IDs, and literal 'Participant' labels; ContactDirectory projection collapses names and ignores directory refusal (R3432-3442).",
     "OPEN_PARITY_GAP", ["REQ-0034", "REQ-0035", "REQ-0048"], ["TASK-0019", "TASK-0024"], ["TEST-0027", "TEST-0037"],
     ["ZFL-A12-003", "ZFL-A12-004", "ZFL-A12-005", "A13-091"],
     "Consolidated shared identity-to-display-name presentation and PN/LID resolution root cause across A12-003/004/005 and A13-091."),
    ("DEF-0085", "P1", "HISTORY_SEARCH_DRAFTS", "On-demand phone history returns empty answered=true, blocks empty-first-message & drops chunks",
     "zfl_live.rs history chunk channel capacity=2 drops chunks, OlderRequest requires non-empty message ID (blocking empty chats), and UI emits answered=true even when zero eligible rows arrived; controlled prefetch/backoff absent.",
     "OPEN_PARITY_GAP", ["REQ-0040", "REQ-0041", "REQ-0102"], ["TASK-0021"], ["TEST-0032"],
     ["ZFL-A12-001", "A13-026"],
     "Merged A12-001 (including CP05.1 subcase) and A13-026 on-demand history scheduling/admission/continuity root cause."),
    ("DEF-0086", "P1", "AUTH_SESSION", "Background lifecycle disconnects engine without seamless foreground reconnect & presence replaces status",
     "Engine stops on background without seamless foreground resume without re-pair; presence string overwrites overall connection/sync status banner (A12-006).",
     "OPEN_PARITY_GAP", ["REQ-0012", "REQ-0082"], ["TASK-0007", "TASK-0034"], ["TEST-0010"],
     ["ZFL-A12-002", "ZFL-A12-006", "A13-041"],
     "Grouped lifecycle disconnect/reconnect (A12-002) with connection-vs-presence status separation (A12-006, A13-041)."),
    ("DEF-0087", "P1", "AUTH_SESSION", "Uncertain-operation barrier & stale queued native actions dropped without completion",
     "U2028 uncertainLifecycleWork misses pending async dispatches; enqueueEngineAction (U3694) silently drops blocks on generation mismatch; session quarantine (U1420) is non-transactional multi-file move; probe lacks credential checks.",
     "OPEN_ENGINEERING_DEFECT", ["REQ-0010", "REQ-0012", "REQ-0013"], ["TASK-0005", "TASK-0007"], ["TEST-0008", "TEST-0010", "TEST-0011"],
     ["A13-042", "A13-043", "A13-044", "A13-045", "A13-046"],
     "Grouped session lifecycle/barrier/quarantine/pairing-expiry engineering findings from A13/CP11."),
    ("DEF-0088", "P1", "AUTH_SESSION", "Proxy URL stored in plan without configuring transport, media CDN, or Happy Eyeballs",
     "AccountControlAction::SetProxySafe mutates AccountControlPlan without wiring SOCKS5/HTTP into TokioWebSocketTransportFactory (R3112), ureq media client, or link preview; Happy Eyeballs dialer absent.",
     "OPEN_ENGINEERING_DEFECT", ["REQ-0011"], ["TASK-0006"], ["TEST-0009"],
     ["A13-001", "A13-047", "A13-124"],
     "Exact/expanded root cause consolidation: A13-001 + A13-047 + A13-124."),
    ("DEF-0089", "P1", "GROUPS_CONTACTS", "Profile pictures (PFP) missing in UIKit; NGDialog hardcodes WA/ME initials",
     "NGDialog hardcodes WA/ME letters (U2939-2940); ContactDirectory avatar_url is never fetched/cached/rendered end-to-end across contacts, groups, and self.",
     "OPEN_PARITY_GAP", ["REQ-0049"], ["TASK-0024"], ["TEST-0037"],
     ["ZFL-A12-007"],
     "Distinct PFP fetch/cache/render parity gap."),
    ("DEF-0090", "P1", "CHATS_NAVIGATION", "iPad layout, navigation rail, chat list filter chips, labels & multi-account switcher missing",
     "Ninegram 3-tab UITabBarController + raw controls table lacks Desktop rail (Chats/Calls/Starred/Archived/Locked/Settings/Account), filter chips, local 20-label system, draft/tick preview rows, and multi-account switcher.",
     "OPEN_PARITY_GAP", ["REQ-0014", "REQ-0022", "REQ-0023", "REQ-0024", "REQ-0025"], ["TASK-0008", "TASK-0012", "TASK-0017", "TASK-0023"], ["TEST-0012", "TEST-0017", "TEST-0018", "TEST-0019"],
     ["ZFL-A12-008", "A13-010", "A13-072", "A13-081", "A13-114"],
     "Consolidated UI navigation, chat list presentation/sorting, rail, badge unit (A13-081), and multi-account UI gap."),
    ("DEF-0091", "P1", "VOICE_AUDIO_STICKERS_GIFS", "Sticker collection sync, bidirectional favorites & received shelf missing",
     "Legacy relies on hash-only local sticker JSON without bidirectional FAVORITE_STICKER sync, phone recent removal sync, deduplicated received shelf, or read-failure vs empty distinction (R12117).",
     "OPEN_PARITY_GAP", ["REQ-0066", "REQ-0099"], ["TASK-0029"], ["TEST-0046"],
     ["ZFL-A12-009", "A13-075", "A13-086", "A13-087"],
     "Consolidated sticker collection sync, read-error masking (A13-075), response capacity truncation (A13-086), and send-failure favorite toggle (A13-087)."),
    ("DEF-0092", "P1", "VOICE_AUDIO_STICKERS_GIFS", "Sticker import fails via helper UIDocumentPicker & validates metadata before whole file",
     "Add WebP invokes UIDocumentPickerViewController which fails with helper app on iOS 9.3.5; U5298-5342 couples import to implicit send, validates only metadata, and prematurely releases upload reservation (U5274).",
     "OPEN_PARITY_GAP", ["REQ-0067", "REQ-0099"], ["TASK-0029"], ["TEST-0046"],
     ["ZFL-A12-010", "A13-031", "A13-032", "A13-099"],
     "Consolidated sticker helper-app failure + import/send coupling + premature reservation release + whole-file validation."),
    ("DEF-0093", "P1", "VOICE_AUDIO_STICKERS_GIFS", "Unified 3-tab Emoji/GIF/Sticker picker, visual grid & Sticker Maker UI missing",
     "ZFLStickerViewController is a plain 2-section UITableView; lacks Emoji tab (CLDR search), GIF tab (GIPHY + pause), Stickers 5-shelf visual WebP grid, Sticker Maker crop/EXIF UI, and enlarged viewer.",
     "OPEN_PARITY_GAP", ["REQ-0065", "REQ-0067", "REQ-0095"], ["TASK-0029"], ["TEST-0046"],
     ["ZFL-A12-011", "A13-113"],
     "Exact semantic consolidation of ZFL-A12-011 and A13-113."),
    ("DEF-0094", "P1", "SETTINGS_THEMES_I18N", "Own Profile (photo/name/About), Linked Devices list & Account control truthfulness broken",
     "ZFLControlsViewController exposes Set Profile Display Name & Inspect Linked Device Identity in a technical table; R11335 mutates display_name before server ACK; lacks own photo, About, and real linked devices list.",
     "OPEN_PARITY_GAP", ["REQ-0083", "REQ-0085"], ["TASK-0035"], ["TEST-0050"],
     ["ZFL-A12-015", "A13-002", "A13-009", "A13-078", "A13-117"],
     "Consolidated own profile/settings/account truthfulness findings."),
    ("DEF-0095", "P1", "PACKAGING_QUALIFICATION", "Full product parity inventory & physical visual/interaction acceptance gate pending",
     "Prior qualifications approved build/host contracts without exhaustive upstream inventory or iPad visual/interaction regression gate.",
     "OPEN_PARITY_GAP", ["REQ-0091", "REQ-0092"], ["TASK-0041", "TASK-0043", "TASK-0044"], ["TEST-0054", "TEST-0057", "TEST-0058"],
     ["ZFL-A12-017", "ZFL-A12-018", "A13-053"],
     "A12-017 (parity audit) is satisfied by this specification; A12-018 + A13-053 remain open until visual/physical acceptance gate runs."),
    ("DEF-0096", "P1", "RICH_CONTENT", "Poll schema mismatch, vote withdrawal empty-hash rejection & missing voter-results policy",
     "R10314 emits option-name strings instead of option hashes/secrets; U3810/R11556 reject empty hash withdrawal; R809 poll vote recovery & hidden-voter policy missing; Poll create/results UI missing.",
     "OPEN_ENGINEERING_DEFECT", ["REQ-0073"], ["TASK-0030"], ["TEST-0047"],
     ["A13-004", "A13-068", "A13-083", "A13-097", "A13-098"],
     "Consolidated all 5 poll-protocol/UI defects into single cohesive poll schema & vote lifecycle defect."),
    ("DEF-0097", "P1", "PRIVACY_LOCK_NOTIFICATIONS", "7 Server Privacy categories missing & Chat Lock policy inconsistent at presentation boundaries",
     "Legacy has 5 local privacy switches only (no server privacy category sync); optimistic U3825 lock state bypasses search/export/forward/stars exclusion checks intermittently.",
     "OPEN_PARITY_GAP", ["REQ-0079", "REQ-0080"], ["TASK-0033"], ["TEST-0049"],
     ["A13-006", "A13-070", "A13-074"],
     "Consolidated server privacy gap (A13-006) + lock boundary inconsistency (A13-070, A13-074)."),
    ("DEF-0098", "P1", "GROUPS_CONTACTS", "Whole chat clear/delete & Contact/Group Info panel missing; raw JID alerts & false timer confirmation",
     "No UI/route for whole chat clear/delete; group admin & actions collapsed into raw-JID UIAlertControllers; U4408-4415 sets local _ephemeralSeconds without server IQ/message (A13-038/069/092); group creation/admin conflates timeout with rejection (A13-094/095/096).",
     "OPEN_PARITY_GAP", ["REQ-0050", "REQ-0051", "REQ-0052"], ["TASK-0025"], ["TEST-0038", "TEST-0039"],
     ["A13-007", "A13-038", "A13-039", "A13-069", "A13-092", "A13-094", "A13-095", "A13-096", "A13-115"],
     "Grouped group admin/timer truthfulness and missing Contact/Group Info pane."),
    ("DEF-0099", "P1", "MEDIA_IMAGES_VIDEO_DOCS", "Media player lacks inline video/PTV controls, filmstrip viewer, 2-line doc wrap & cache integration",
     "ZFLAttachmentPlayer/UIDocumentInteractionController lacks inline MP4/PTV playback, zoomable album filmstrip viewer, group sender header, WSOLA 1x/1.5x/2x voice bar, and cache lifecycle.",
     "OPEN_PARITY_GAP", ["REQ-0058", "REQ-0059", "REQ-0060", "REQ-0064"], ["TASK-0027", "TASK-0028"], ["TEST-0043", "TEST-0044", "TEST-0045"],
     ["A13-011", "A13-013", "A13-033", "A13-120", "A13-125"],
     "Consolidated media player, viewer, cache, and storage/notifications UX gaps."),
    ("DEF-0100", "P1", "ACCESSIBILITY_ERGONOMICS", "VoiceOver labels/focus invariants, UIKeyCommand shortcuts & iPad ergonomics missing",
     "Ninegram UITableView lacks stable accessible item labels, locked redaction, VoiceOver focus return after modal/delete, and hardware keyboard shortcuts.",
     "OPEN_PARITY_GAP", ["REQ-0088", "REQ-0089"], ["TASK-0037"], ["TEST-0053"],
     ["A13-012", "A13-064"],
     "Consolidated accessibility & keyboard ergonomics parity gaps."),
    ("DEF-0101", "P1", "MESSAGING_CORE", "Text-only forwarding strips context/media; multi-message selection & transcript copy absent",
     "U3784 forwards only message.text; multi-message selection, range/drag select, multi-recipient forward review, and WhatsApp formatted transcript copy are absent.",
     "OPEN_PARITY_GAP", ["REQ-0038", "REQ-0043"], ["TASK-0020"], ["TEST-0030", "TEST-0034"],
     ["A13-014", "A13-058"],
     "Consolidated forwarding/multi-select/transcript parity gap."),
    ("DEF-0102", "P1", "RICH_CONTENT", "Cross-layer interactive_buttons JSON schema mismatch & archive_message field stripping",
     "zfl_live.rs R10340 emits interactive_buttons {id,label} incompatible with UI/archive admission; cleanArchive* strips context/rich/media fields and omits forwarding_score/raw proto.",
     "OPEN_ENGINEERING_DEFECT", ["REQ-0021", "REQ-0074"], ["TASK-0010", "TASK-0030"], ["TEST-0016", "TEST-0047"],
     ["A13-015", "A13-022"],
     "Root-cause schema-drift & field-stripping defect across ABI/archive."),
    ("DEF-0103", "P1", "SETTINGS_THEMES_I18N", "Export job non-cancellable, capped at 16 pages, omits timestamps/sender/media & deleted rows leak",
     "U4256 sends fixed cancelled=0; R12416 caps at 16 pages, outputs only message_id/body without UTC time/sender/ZIP; R6444 paging/export omits adjustment for local deletions.",
     "OPEN_ENGINEERING_DEFECT", ["REQ-0086"], ["TASK-0036"], ["TEST-0051"],
     ["A13-016", "A13-028", "A13-079", "A13-080"],
     "Consolidated export lifecycle, cancellation, 16-page cap, format fidelity, and deletion cursor defect."),
    ("DEF-0104", "P1", "ARCHIVE_DURABILITY", "Local sent media persistence, mutation ordering, feedback & auxiliary mutation log durability gaps",
     "R4640/U2625 sent media persistence gap; U3453 mutation timestamp/ordering; U1931 wipes nonce without feedback; R1364 single key & unauthenticated aux JSON/mutation log (R5786 reads entire log into BTreeMap); U1795 async archive open read-only race.",
     "OPEN_ENGINEERING_DEFECT", ["REQ-0021", "REQ-0029"], ["TASK-0010", "TASK-0018"], ["TEST-0016", "TEST-0024"],
     ["A13-017", "A13-018", "A13-019", "A13-023", "A13-024", "A13-025", "A13-027", "A13-076", "A13-077"],
     "Consolidated archive-open race, mutation-log durability/amplification, and aux-store consolidation findings (ADR-0012)."),
    ("DEF-0105", "P1", "MESSAGING_CORE", "Revoked message keeps clickable mediaReference",
     "U3487 sets revoked flag and hides body text, but U4303 still opens mediaReference on tap.",
     "OPEN_ENGINEERING_DEFECT", ["REQ-0037"], ["TASK-0019"], ["TEST-0029"],
     ["A13-021"],
     "Distinct revoked-media tap safety defect."),
    ("DEF-0106", "P1", "MEDIA_IMAGES_VIDEO_DOCS", "Contradictory 128 MiB transport limit, Ogg 12x expansion reserve & inline image sync decode cost",
     "R9382 vs U1567 conflicting size/disk policy; U1641 reserves 12x compressed for Ogg instead of actual decoded duration; U605 synchronous image decode causes layout jank.",
     "OPEN_ENGINEERING_DEFECT", ["REQ-0005", "REQ-0054", "REQ-0063"], ["TASK-0003", "TASK-0026", "TASK-0028"], ["TEST-0005", "TEST-0040", "TEST-0045"],
     ["A13-029", "A13-030", "A13-100"],
     "Consolidated media buffer/decode budget & synchronous decode defects."),
    ("DEF-0107", "P1", "CHATS_NAVIGATION", "App-state optimistic mutations, one-way bootstrap, CSV mark-read ABI & unversioned read clear",
     "U1278 transient sets not hydrated; U3818 updates UI optimistically; U3722 CSV-joins all message IDs for zfl_live_mark_read; U1475 unversioned read clears newer unread.",
     "OPEN_ENGINEERING_DEFECT", ["REQ-0023", "REQ-0030", "REQ-0094"], ["TASK-0017", "TASK-0018", "TASK-0023"], ["TEST-0019", "TEST-0025"],
     ["A13-035", "A13-036", "A13-037", "A13-088"],
     "Consolidated app-state sync, CSV mark-read mismatch, and unversioned unread race (retaining CP14 correction that local labels do not sync to phone)."),
    ("DEF-0108", "P1", "CALLS_VOIP", "VoIP call setup/termination races, fixed 352x288 bitrate, camera switch loss & AudioQueue bugs",
     "U6243 fixed 352x288 without bitrate adaptation; U6296 camera switch drops working input on canAddInput=false; U6233 uncoordinated encoder/camera setup & ignored VT error; U6594/R3461/R3537 call termination/busy races; U5783/U6324/R12774/R4853 AudioQueue/Opus/health bugs; U4183 call history timestamp ordering.",
     "OPEN_ENGINEERING_DEFECT", ["REQ-0075", "REQ-0076", "REQ-0078"], ["TASK-0031", "TASK-0032"], ["TEST-0048"],
     ["A13-034", "A13-071", "A13-073", "A13-089", "A13-090", "A13-101", "A13-102", "A13-103", "A13-104", "A13-105", "A13-106", "A13-121"],
     "Consolidated VoIP signaling/media/camera/encoder/AudioQueue/call-log defects into structured VoIP remediation track."),
    ("DEF-0109", "P1", "PACKAGING_QUALIFICATION", "SBOM subset policy, NOASSERTION versions, security advisory gap & mixed-checkout host tests",
     "generate-sbom.py subset policy, missing Cargo versions, missing cargo-audit advisory trace, alternate-source host checkout, and ARM assembly qualification scope.",
     "OPEN_ENGINEERING_DEFECT", ["REQ-0001", "REQ-0090", "REQ-0091"], ["TASK-0040", "TASK-0041"], ["TEST-0001", "TEST-0054"],
     ["A13-048", "A13-049", "A13-050", "A13-051", "A13-052", "A13-054"],
     "Consolidated supply-chain, SBOM, advisory, and toolchain qualification findings from A13/CP12."),
    ("DEF-0110", "P1", "MEDIA_IMAGES_VIDEO_DOCS", "Media albums (protocol & loose w/ pause split) completely missing; zfl_live skips album parents",
     "zfl_live.rs R630-641 explicitly skips album parents/children; UIKit has no multi-tile album layout or pause splitting (#1292).",
     "OPEN_PARITY_GAP", ["REQ-0056"], ["TASK-0027"], ["TEST-0042"],
     ["A13-055", "A13-108"],
     "Exact consolidation of A13-055 and A13-108."),
    ("DEF-0111", "P1", "MESSAGING_CORE", "Group private reply, rich markup, Bidi, @mention completion & rich composer missing",
     "No Private Reply route in groups; Ninegram 79L NGChatInputBar & UILabel lack markup parser, mixed Bidi ordering, @mention autocomplete, formatting bar, and Enter-sends toggle.",
     "OPEN_PARITY_GAP", ["REQ-0032", "REQ-0033", "REQ-0034", "REQ-0035"], ["TASK-0018", "TASK-0019"], ["TEST-0026", "TEST-0027", "TEST-0028"],
     ["A13-056", "A13-057", "A13-109", "A13-111"],
     "Consolidated group private reply, markup/bidi, and rich composer gaps."),
    ("DEF-0112", "P1", "HISTORY_SEARCH_DRAFTS", "Navigation scroll continuity, unread divider/mention jump, floating date & 3-pin banner missing",
     "NGChatViewController lacks unread divider, unread mention jump, floating date pill, scroll-to-bottom button, and 3-pin banner + synced pin restore (#1284).",
     "OPEN_PARITY_GAP", ["REQ-0025", "REQ-0046", "REQ-0047"], ["TASK-0017", "TASK-0018", "TASK-0022", "TASK-0023"], ["TEST-0020", "TEST-0023", "TEST-0036"],
     ["A13-059", "A13-110", "A13-123"],
     "Consolidated transcript navigation continuity and pinned-message parity gaps."),
    ("DEF-0113", "P1", "CHATS_NAVIGATION", "Deep links (wa.me, whatsapp://, invite) & draft-safe composer prefill absent",
     "No URL scheme handler or target parser; prefill safety rules absent.",
     "OPEN_PARITY_GAP", ["REQ-0026"], ["TASK-0024"], ["TEST-0021"],
     ["A13-060", "A13-126"],
     "Exact consolidation of A13-060 and A13-126."),
    ("DEF-0114", "P1", "PRIVACY_LOCK_NOTIFICATIONS", "Local App Lock (slow verifier, auto-lock, backoff, full UI/notification redaction) absent",
     "No independent application lock verifier, lock screen UI, idle timer, or destructive-unlink forgot-password flow.",
     "OPEN_PARITY_GAP", ["REQ-0081"], ["TASK-0033"], ["TEST-0049"],
     ["A13-061", "A13-118"],
     "Exact consolidation of A13-061 and A13-118."),
    ("DEF-0115", "P2", "GROUPS_CONTACTS", "Received broadcast routing to sender chat with list receipt metadata absent",
     "R1713 rejects broadcast histories unconditionally without separating received broadcast messages from disallowed bulk sending.",
     "OPEN_PARITY_GAP", ["REQ-0053"], ["TASK-0025"], ["TEST-0039"],
     ["A13-062"],
     "Distinct received broadcast routing parity gap."),
    ("DEF-0116", "P1", "HISTORY_SEARCH_DRAFTS", "Draft concurrency/protection/deletion equivalence & attachment-discard draft preservation missing",
     "Async send can clobber newer draft (REF-001/002); drafts stored outside H01 protection and lost on chat delete/clear inconsistencies; inline attachment strip must preserve draft (#1279).",
     "OPEN_ENGINEERING_DEFECT", ["REQ-0042", "REQ-0057"], ["TASK-0022", "TASK-0027"], ["TEST-0033", "TEST-0042"],
     ["A13-063", "A13-065", "A13-082", "A13-112"],
     "Consolidated recoverable draft/send concurrency, draft deletion lifecycle, and inline staging strip."),
    ("DEF-0117", "P1", "MEDIA_IMAGES_VIDEO_DOCS", "Batch restart can replay submitted/uncertain items & cancellation clears active reservation prematurely",
     "U5518 batch restart risks replay on uncertain items; U5420 batch cancel clears activeOpId/reservation while request may still be inflight.",
     "OPEN_ENGINEERING_DEFECT", ["REQ-0057"], ["TASK-0027"], ["TEST-0042"],
     ["A13-066", "A13-067"],
     "Consolidated batch composer state-machine defects."),
    ("DEF-0118", "P1", "VOICE_AUDIO_STICKERS_GIFS", "Voice recording completion/ownership & audio playback completion truthfulness gaps",
     "U3976 audioRecorderDidFinishRecording & U248 ZFLAttachmentPlayer lack strict active-session generation checks and completion error truthfulness.",
     "OPEN_ENGINEERING_DEFECT", ["REQ-0062", "REQ-0063"], ["TASK-0028"], ["TEST-0045"],
     ["A13-084", "A13-085"],
     "Consolidated voice recorder ownership & audio player completion defects."),
    ("DEF-0119", "P1", "RICH_CONTENT", "Rich dialogs missing: Forward review, Poll create/results, Interactive list, Send Location, Join Invite, Shortcuts",
     "Modal UI dialogs replaced by raw-text UIAlertControllers or omitted entirely.",
     "OPEN_PARITY_GAP", ["REQ-0038", "REQ-0051", "REQ-0071", "REQ-0073", "REQ-0074", "REQ-0089"], ["TASK-0020", "TASK-0025", "TASK-0030", "TASK-0037"], ["TEST-0030", "TEST-0038", "TEST-0047", "TEST-0053"],
     ["A13-119"],
     "Comprehensive modal dialog parity gap from Batch 12."),
    ("DEF-0120", "P2", "SETTINGS_THEMES_I18N", "Locale 12/24h formatting, English string consistency & multi-locale PO scope disposition",
     "Hardcoded US/basic date formatting and technical UI tokens; multi-language PO vs AGENTS.md English UI requires explicit EXC-0008 tracking.",
     "OPEN_PARITY_GAP", ["REQ-0087"], ["TASK-0035"], ["TEST-0050"],
     ["A13-122"],
     "i18n / formatting / English UI scope reconciliation defect."),
    ("DEF-0121", "P2", "PACKAGING_QUALIFICATION", "User-accessible redacted diagnostic log export & unified safety.rs sanitizer missing",
     "Diagnostics only written as SSH plists; unified safety boundary sanitizer absent.",
     "OPEN_PARITY_GAP", ["REQ-0006", "REQ-0091"], ["TASK-0004", "TASK-0041"], ["TEST-0006", "TEST-0054"],
     ["A13-127"],
     "Diagnostics & boundary safety gap from Batch 10."),
    ("DEF-0123", "P1", "PRIVACY_LOCK_NOTIFICATIONS", "Notification saturation, missing 32-item wait cap & 10-min repeat throttle",
     "Legacy U1484-1530 notification dedup lacks Desktop 32-item waiting cap, 10-minute per-chat repeat throttle with mention override, and durable unread/read sync.",
     "OPEN_ENGINEERING_DEFECT", ["REQ-0082"], ["TASK-0034"], ["TEST-0049"],
     ["A13-040"],
     "Distinct notification repeat throttle & unread policy coherence defect from A13/CP10."),
    ("DEF-0122", "P1", "FOUNDATION_ABI", "Monolithic zfl_live.rs (14.8kL) & ZFLLiveBackend.m (7.1kL) coupled architecture",
     "71 custom FFI functions and all UIKit controllers live in two massive monolithic files causing JSON schema drift, raw-dict bugs, and high maintenance cost.",
     "OPEN_ENGINEERING_DEFECT", ["REQ-0004"], ["TASK-0002"], ["TEST-0004"],
     ["A13-128"],
     "Architectural modularity defect from Reverse Legacy audit (ADR-0010)."),
]

# Build semantically reconciled, atomic root-cause Defects (DEF-0001..) via defect_reconciliation.py
DEFEATS_A11 = []
a11_idx = 0
for k, v in sorted(fix_ev["findings"].items()):
    if k not in dr.STANDALONE_A11_OVERRIDES:
        continue
    a11_idx += 1
    did = f"DEF-{a11_idx:04d}"
    ov = dr.STANDALONE_A11_OVERRIDES[k]
    sev = ov.get("severity") or v.get("severity") or ("P1" if k != "SMOKE-01" else "P2")
    status = v.get("status", "FIXED_OFFLINE_CI_PENDING_PHYSICAL")
    if k in fix_ev["residual_ids"]:
        status = "REMEDIATED_OFFLINE_CI_AT_AD238CD_PENDING_PHYSICAL"
    fix_files = [str(x) for x in v.get("fix_files", []) if str(x).strip()]
    if not fix_files:
        fix_files = [f"agy/fix-audit-01-evidence.json (finding {k}; commit ad238cd)"]
    DEFEATS_A11.append({
        "id": did,
        "severity": sev,
        "domain": ov["domain"],
        "title": v.get("summary", k),
        "root_cause": v.get("root_cause", ""),
        "symptoms": [v.get("summary", k)],
        "remediation_status": status,
        "affected_reqs": ov["reqs"],
        "remediation_tasks": ov["tasks"],
        "verification_tests": ov["tests"],
        "evidence_ids": ov["evidence"],
        "original_ids": [k],
        "legacy_locations": fix_files,
        "desktop_reference": ov["desktop_ref"],
        "deduplication_note": (
            f"Standalone historical {k} fix in {', '.join(fix_files[:2])}; "
            f"offline CI verified at ad238cd via {ov['tests'][0]}, physical device verification pending T26."
        ),
    })

ATOMIC_RECONCILED = []
for offset, spec in enumerate(dr.ATOMIC_RECONCILED_DEFS, 1):
    did = f"DEF-{a11_idx + offset:04d}"
    symptoms = [spec["title"]]
    for oid in spec["orig_ids"]:
        if oid in fix_ev["findings"]:
            hist_sum = fix_ev["findings"][oid].get("summary")
            if hist_sum and hist_sum not in symptoms:
                symptoms.append(f"[{oid}] {hist_sum}")
    ATOMIC_RECONCILED.append({
        "id": did,
        "severity": spec["severity"],
        "domain": spec["domain"],
        "title": spec["title"],
        "root_cause": spec["root_cause"],
        "symptoms": symptoms,
        "remediation_status": spec["status"],
        "affected_reqs": spec["reqs"],
        "remediation_tasks": spec["tasks"],
        "verification_tests": spec["tests"],
        "evidence_ids": spec["evidence"],
        "original_ids": spec["orig_ids"],
        "legacy_locations": spec["legacy_loc"],
        "desktop_reference": spec["desktop_ref"],
        "deduplication_note": spec["note"],
    })

DEFECTS = DEFEATS_A11 + ATOMIC_RECONCILED
orig_to_def = {}
for d in DEFECTS:
    for oid in d["original_ids"]:
        orig_to_def.setdefault(oid, []).append(d["id"])

# Build reverse lookup maps
req_to_defs = {}
for d in DEFECTS:
    for rid in d["affected_reqs"]:
        req_to_defs.setdefault(rid, []).append(d["id"])

req_to_excs = {}
for exc in cat.EXCEPTIONS:
    for oid in exc["original_ids"]:
        for r in csd.REQ_SPECS:
            if oid in r[9]:
                req_to_excs.setdefault(r[0], []).append(exc["id"])

def req_evidence_ids(rid, dom, desc, ver, mat, linked_defs):
    evds = {"EVD-0005", "EVD-0012"}
    evds.add("EVD-0007")
    if "POST_C50A0D5" in ver:
        evds.add("EVD-0008")
    if dom == "UI_DESIGN_SYSTEM" or "Ninegram" in desc or "NG" in desc:
        evds.add("EVD-0010")
    if dom in ("FOUNDATION_ABI", "AUTH_SESSION", "PACKAGING_QUALIFICATION"):
        evds.add("EVD-0002")
    if dom == "ARCHIVE_DURABILITY":
        evds.add("EVD-0006")
    if dom in ("AUTH_SESSION", "MESSAGING_CORE", "GROUPS_CONTACTS", "CALLS_VOIP"):
        evds.add("EVD-0009")
    if mat in ("VERIFIED_OFFLINE_CI", "PARTIAL", "IMPLEMENTED_BASELINE"):
        evds.update({"EVD-0001", "EVD-0003"})
    for d in DEFECTS:
        if d["id"] in linked_defs:
            evds.update(d["evidence_ids"])
    return sorted(evds)

# Build FEATURE-MATRIX.json
feature_matrix_reqs = []
for r in csd.REQ_SPECS:
    rid, dom, title, desc, prio, disp, ver, mat, vis_st, orig_ids, t_ids, tst_ids, adr_ids = r
    linked_defs = sorted(set(req_to_defs.get(rid, [])))
    feature_matrix_reqs.append({
        "id": rid,
        "domain": dom,
        "title": title,
        "description": desc,
        "priority": prio,
        "normative_disposition": disp,
        "version_applicability": ver,
        "legacy_maturity": mat,
        "visual_parity_status": vis_st,
        "original_ids": orig_ids,
        "task_ids": t_ids,
        "test_ids": tst_ids,
        "defect_ids": linked_defs,
        "exception_ids": sorted(set(req_to_excs.get(rid, []))),
        "adr_ids": adr_ids,
        "evidence_ids": req_evidence_ids(rid, dom, desc, ver, mat, set(linked_defs)),
    })

FEATURE_MATRIX = {
    "schema_version": 1,
    "generated_at_utc": "2026-12-06T12:25:00Z",
    "owner_requirement": "FULL_PRODUCT_PARITY",
    "counts": {
        "total_requirements": len(feature_matrix_reqs),
        "total_exceptions": len(cat.EXCEPTIONS),
        "by_disposition": {k: sum(1 for r in feature_matrix_reqs if r["normative_disposition"] == k) for k in sorted({r["normative_disposition"] for r in feature_matrix_reqs})},
        "by_legacy_maturity": {k: sum(1 for r in feature_matrix_reqs if r["legacy_maturity"] == k) for k in sorted({r["legacy_maturity"] for r in feature_matrix_reqs})},
    },
    "requirements": feature_matrix_reqs,
    "exceptions": cat.EXCEPTIONS,
}
(ROOT / "FEATURE-MATRIX.json").write_text(json.dumps(FEATURE_MATRIX, indent=2) + "\n")

DEFECT_INVENTORY = {
    "schema_version": 1,
    "generated_at_utc": "2026-12-06T12:25:00Z",
    "counts": {
        "total_canonical_defects": len(DEFECTS),
        "a00_a11_smoke_standalone_entries": len(DEFEATS_A11),
        "a00_a11_smoke_semantically_merged_entries": 80 - len(DEFEATS_A11),
        "atomic_reconciled_open_and_reopened_entries": len(ATOMIC_RECONCILED),
        "by_severity": {k: sum(1 for d in DEFECTS if d["severity"] == k) for k in sorted({d["severity"] for d in DEFECTS})},
        "by_status": {k: sum(1 for d in DEFECTS if d["remediation_status"] == k) for k in sorted({d["remediation_status"] for d in DEFECTS})},
    },
    "non_defect_notes": [
        {"original_id": "A13-207", "note": "Explicitly documented in A13/CP21 as NOT a defect ID (reference typo for REF-207 local labels only; preserve CP14 correction)."}
    ],
    "defects": DEFECTS,
}
(ROOT / "DEFECT-INVENTORY.json").write_text(json.dumps(DEFECT_INVENTORY, indent=2) + "\n")

# Build BACKLOG.json
task_to_reqs = {}
for r in feature_matrix_reqs:
    for tid in r["task_ids"]:
        task_to_reqs.setdefault(tid, []).append(r["id"])
task_to_defs = {}
for d in DEFECTS:
    for tid in d["remediation_tasks"]:
        task_to_defs.setdefault(tid, []).append(d["id"])
task_to_tests = {}
for r in feature_matrix_reqs:
    for tid in r["task_ids"]:
        for tst in r["test_ids"]:
            task_to_tests.setdefault(tid, []).append(tst)
for d in DEFECTS:
    for tid in d["remediation_tasks"]:
        for tst in d["verification_tests"]:
            task_to_tests.setdefault(tid, []).append(tst)

BACKLOG = {
    "schema_version": 1,
    "generated_at_utc": "2026-12-06T12:25:00Z",
    "total_tasks": len(TASK_SPECS),
    "tasks": [
        {
            "id": t[0],
            "domain": t[1],
            "title": t[2],
            "phase": t[3],
            "depends_on": t[4],
            "historical_task_ids": t[5],
            "acceptance_criteria": t[6],
            "status": t[7],
            "paths": t[8],
            "req_ids": sorted(set(task_to_reqs.get(t[0], []))),
            "def_ids": sorted(set(task_to_defs.get(t[0], []))),
            "test_ids": sorted(set(task_to_tests.get(t[0], []))),
        }
        for t in TASK_SPECS
    ],
}
(ROOT / "BACKLOG.json").write_text(json.dumps(BACKLOG, indent=2) + "\n")

# Build ACCEPTANCE.json
test_to_reqs = {}
for r in feature_matrix_reqs:
    for tst in r["test_ids"]:
        test_to_reqs.setdefault(tst, []).append(r["id"])
test_to_defs = {}
for d in DEFECTS:
    for tst in d["verification_tests"]:
        test_to_defs.setdefault(tst, []).append(d["id"])
test_to_tasks = {}
for t in BACKLOG["tasks"]:
    for tst in t["test_ids"]:
        test_to_tasks.setdefault(tst, []).append(t["id"])

ACCEPTANCE = {
    "schema_version": 1,
    "generated_at_utc": "2026-12-06T12:25:00Z",
    "total_tests": len(TEST_SPECS),
    "tests": [
        {
            "id": ts[0],
            "layer": ts[1],
            "title": ts[2],
            "checkpoint_criteria_ids": ts[3],
            "req_ids": sorted(set(test_to_reqs.get(ts[0], []))),
            "def_ids": sorted(set(test_to_defs.get(ts[0], []))),
            "task_ids": sorted(set(test_to_tasks.get(ts[0], []))),
            "status": "PENDING_PARITY_IMPLEMENTATION" if ts[1] in ("UI_AND_VISUAL", "UI_AND_HOST", "UI_AND_LIVE", "UI_AND_ACCESSIBILITY") else ("BLOCKED_PHYSICAL_AUTH" if "PHYSICAL" in ts[1] else "PARTIAL_BASELINE"),
        }
        for ts in TEST_SPECS
    ],
}
(ROOT / "ACCEPTANCE.json").write_text(json.dumps(ACCEPTANCE, indent=2) + "\n")

# Build complete TRACEABILITY.json covering ALL 1,141 original IDs!
orig_map = {}
def add_map(orig_id, orig_type, canonical_ids, disposition="MAPPED", note=""):
    if orig_id not in orig_map:
        orig_map[orig_id] = {"original_id": orig_id, "source_family": orig_type, "canonical_ids": [], "disposition": disposition, "notes": []}
    for cid in canonical_ids:
        if cid not in orig_map[orig_id]["canonical_ids"]:
            orig_map[orig_id]["canonical_ids"].append(cid)
    if note and note not in orig_map[orig_id]["notes"]:
        orig_map[orig_id]["notes"].append(note)

for r in feature_matrix_reqs:
    for oid in r["original_ids"]:
        fam = "REF" if oid.startswith("REF-") else ("CREF" if oid.startswith("CREF-") else ("G1_2" if oid.startswith(("MSG-","MED-","EXTRA-")) else "G1_1"))
        add_map(oid, fam, [r["id"]])

for d in DEFECTS:
    for oid in d["original_ids"]:
        fam = "SMOKE" if oid.startswith("SMOKE-") else ("A00_A11" if oid.startswith("ZFL-A0") or oid.startswith("ZFL-A10") else ("A12" if oid.startswith("ZFL-A12-") else "A13"))
        add_map(oid, fam, [d["id"]])

add_map("A13-207", "A13_NON_DEFECT_NOTE", ["REQ-0024"], "SUPERSEDED_NOTE", "CP21 explicitly noted A13-207 is not a defect ID (refers to REF-207 local labels).")

for ts in ACCEPTANCE["tests"]:
    for cid in ts["checkpoint_criteria_ids"]:
        add_map(cid, "CHECKPOINT_CRITERION", [ts["id"]])

for t in BACKLOG["tasks"]:
    for htid in t["historical_task_ids"]:
        add_map(htid, "G4_1_TASK", [t["id"]])

for d_idx in range(1, 13):
    did = f"D{d_idx:02d}"
    target = "REQ-0005" if did in ("D01","D02","D03","D04","D07","D09") else ("REQ-0090" if did in ("D05","D12") else ("REQ-0054" if did in ("D06","D10") else "REQ-0017"))
    add_map(did, "G2_DISPOSITION", [target])

for a in cat.ADRS[:8]:
    add_map(a["id"], "ADR_APPROVED", [a["id"]])

# Verify 100% coverage of all ingested sets!
all_expected = (
    set(fix_ev["findings"].keys())
    | set(cp_crit.keys())
    | {f"ZFL-A12-{i:03d}" for i in range(1, 19)}
    | {f"A13-{i:03d}" for i in range(1, 129)}
    | {"A13-207"}
    | set(refs_data["cp14"].keys())
    | set(crefs_data.keys())
    | {x[0] for x in ext.NEW_CREFS}
    | set(g11_ids)
    | set(g12_ids)
    | {t["id"] for t in backlog_old["tasks"]}
    | {f"D{i:02d}" for i in range(1, 13)}
    | {f"ADR-{i:04d}" for i in range(1, 9)}
)
missing_trace = sorted(all_expected - set(orig_map.keys()))
assert not missing_trace, f"Missing original IDs in TRACEABILITY: {missing_trace}"

TRACEABILITY = {
    "schema_version": 1,
    "generated_at_utc": "2026-12-06T12:25:00Z",
    "summary_counts": {
        "total_original_identifiers_mapped": len(orig_map),
        "canonical_req_count": len(feature_matrix_reqs),
        "canonical_def_count": len(DEFECTS),
        "canonical_task_count": len(BACKLOG["tasks"]),
        "canonical_test_count": len(ACCEPTANCE["tests"]),
        "canonical_adr_count": len(cat.ADRS),
        "canonical_exc_count": len(cat.EXCEPTIONS),
        "canonical_evd_count": len(src_inv["evidence"]),
    },
    "adrs": cat.ADRS,
    "evidence": src_inv["evidence"],
    "original_to_canonical": {k: orig_map[k] for k in sorted(orig_map.keys())},
}
(ROOT / "TRACEABILITY.json").write_text(json.dumps(TRACEABILITY, indent=2) + "\n")

# Build DEDUPLICATION-REPORT.json
dup_defs = [d for d in DEFECTS if len(d["original_ids"]) > 1]
dup_groups = [
    {
        "group_id": f"DUP-{idx:03d}",
        "kind": "ROOT_CAUSE_CONSOLIDATION",
        "canonical_id": d["id"],
        "original_ids": d["original_ids"],
        "justification": d["deduplication_note"],
    }
    for idx, d in enumerate(dup_defs, 1)
]

def build_req_merge_justification(r):
    oids = r["original_ids"]
    refs = [x for x in oids if x.startswith("REF-")]
    crefs = [x for x in oids if x.startswith("CREF-")]
    g11 = [x for x in oids if x.startswith("P")]
    g12 = [x for x in oids if x.startswith(("MSG-", "MED-", "EXTRA-"))]
    fam_parts = []
    if refs:
        fam_parts.append(f"{len(refs)} REF documentary items ({', '.join(refs[:3])}{'...' if len(refs) > 3 else ''})")
    if crefs:
        fam_parts.append(f"{len(crefs)} CREF Desktop code contracts ({', '.join(crefs[:3])}{'...' if len(crefs) > 3 else ''})")
    if g12:
        fam_parts.append(f"{len(g12)} G1.2 parity rows ({', '.join(g12)})")
    if g11:
        fam_parts.append(f"{len(g11)} G1.1 baseline rows ({', '.join(g11)})")
    clause = r["description"].rstrip(".")
    if len(clause) > 160:
        clause = clause[:157].rstrip() + "..."
    return (
        f"[{r['domain']}] Consolidated {' + '.join(fam_parts)} describing the single atomic capability "
        f"'{r['title']}' ({r['normative_disposition']}, {r['version_applicability']}, {r['legacy_maturity']}): {clause}."
    )

req_merges = [
    {
        "group_id": f"REQ-MERGE-{i:03d}",
        "kind": "SEMANTIC_EQUIVALENCE_MERGE",
        "canonical_id": r["id"],
        "original_ids": r["original_ids"],
        "justification": build_req_merge_justification(r),
    }
    for i, r in enumerate([x for x in feature_matrix_reqs if len(x["original_ids"]) > 1], 1)
]

def def_for(oid):
    return orig_to_def[oid][0]

def_shell = def_for("ZFL-A12-008")
def_react = def_for("A13-003")
def_pin = def_for("A13-123") if def_for("A13-123") != def_react else def_for("A13-110")
def_appstate = def_for("A13-035")
def_link = def_for("ZFL-A05-012")
def_media_limit = def_for("A13-029")

splits = [
    {"split_id": "SPLIT-001", "original_id": "REF-018", "target_canonical_ids": ["REQ-0030", "REQ-0031", "REQ-0035", "REQ-0036", "REQ-0037", "REQ-0038", "REQ-0039"], "justification": "REF-018 combined 7 distinct contextual actions (reply, react, edit, forward, delete, message info, copy link); split into atomic requirements with separate tests."},
    {"split_id": "SPLIT-002", "original_id": "REF-269", "target_canonical_ids": ["REQ-0049", "REQ-0085"], "justification": "REF-269 combined own profile display name, About, profile picture, and linked device unlink; split into avatar cache/fetch (REQ-0049) vs profile/devices UI (REQ-0085)."},
    {"split_id": "SPLIT-003", "original_id": "ZFL-A12-008", "target_canonical_ids": [def_shell, def_for("A13-072"), "REQ-0022", "REQ-0023", "REQ-0084"], "justification": f"ZFL-A12-008 combined split-view navigation/rail ({def_shell}), chat list filter chips/labels ({def_for('A13-072')}), and 21-role theme engine (REQ-0084); split across independent root causes."},
    {"split_id": "SPLIT-004", "original_id": "A13-123", "target_canonical_ids": [def_react, def_pin], "justification": f"A13-123 spanned two post-c50a0d5 Desktop enhancements (#1318 click-reaction toggle -> {def_react}, and #1284 synced pin restore -> {def_pin}); split cleanly across Reactions and Pinned Messages."},
    {"split_id": "SPLIT-005", "original_id": "REF-315", "target_canonical_ids": ["REQ-0015", "REQ-0028"], "justification": "High-level product contract REF-315 ('Encrypted local history and common message types') split into atomic archive encryption (REQ-0015) and structured message bubble rendering (REQ-0028)."},
]
superseded = [
    {"original_id": "A13-035", "superseded_aspect": "Phone-synced labels claim", "superseded_by": f"CP14 / REF-207 / REQ-0024 / {def_appstate}", "justification": f"CP14 proved Desktop labels are strictly local (never WhatsApp Business phone-synced); retained only the app-state bootstrap defect in {def_appstate}."},
    {"original_id": "A13-207", "superseded_aspect": "Erroneous defect ID reference", "superseded_by": "REF-207", "justification": "CP21 explicitly clarified A13-207 is not a defect ID."},
    {"original_id": "EXTRA-11", "superseded_aspect": "Desktop call-link creation parity", "superseded_by": "CP14 / REF-324 / EXC-0010", "justification": "CP14 established Desktop 0.21.3 only joins call links; Legacy call-link creation is a target-only capability audited separately under REQ-0078."},
    {"original_id": "ZFL-A04-004", "superseded_aspect": "Offline-CI completion vs UI/replay parity", "superseded_by": def_react, "justification": f"Rust/C contract passed offline CI, but physical A12/A13 audit demonstrated 2-emoji truncation, text-concatenated bubbles, and actor-order gaps; reopened and merged into {def_react}."},
    {"original_id": "ZFL-A05-012", "superseded_aspect": "Offline-CI completion vs UI/privacy parity", "superseded_by": f"REQ-0069 / REQ-0100 / {def_link}", "justification": f"Link preview Rust helper passed offline CI without server privacy pre-check (REQ-0100), SSRF guard, or UIKit structured card rendering; reconciled into {def_link}."},
]
contradictions = [
    {
        "conflict_id": "CONF-001",
        "status": "PENDING_OWNER_DECISION",
        "decision_authority": "OWNER_CONFIRMATION_REQUIRED",
        "owner_action_required": "Confirm whether non-English UI PO bundles remain deferred (EXC-0008 / AGENTS.md English UI).",
        "parties": ["AGENTS.md (English UI)", "crmne/zapfast i18n.rs (23 languages)"],
        "disposition": "EXC-0008 (OPEN_OWNER_CONFIRMATION)",
        "resolution": "Keep complete English UI for immediate target parity while preserving i18n abstraction & RTL/Bidi text support; multi-language PO bundles require explicit owner approval.",
    },
    {
        "conflict_id": "CONF-002",
        "status": "PENDING_OWNER_DECISION",
        "decision_authority": "OWNER_CONFIRMATION_REQUIRED",
        "owner_action_required": "Confirm exact ZapFast Desktop revision run by owner (v0.21.3 tag a6f0f62 vs c50a0d5 vs bd13e95).",
        "parties": ["crmne/zapfast v0.21.3 tag (a6f0f62)", "A13 baseline (c50a0d5, +92)", "crmne/zapfast HEAD (bd13e95, +35)"],
        "disposition": "EXC-0012 (OPEN_OWNER_CONFIRMATION)",
        "resolution": "Owner running Desktop commit is unconfirmed; specification covers v0.21.3..bd13e95 explicitly and tags post-c50a0d5 enhancements separately.",
    },
    {
        "conflict_id": "CONF-003",
        "status": "PROPOSED_ADR_PENDING_OWNER",
        "decision_authority": "OWNER_ADR_APPROVAL_REQUIRED",
        "owner_action_required": "Approve or defer ADR-0013 before upgrading whatsapp-rust past c0d5bac to f4eb3421+.",
        "parties": ["crmne/zapfast whatsapp-rust (719f294)", "Legacy whatsapp-rust (c0d5bac, +237)", "whatsapp-rust HEAD (f4eb3421, +21 over c0d5bac / +258 over 719f294)"],
        "disposition": "ADR-0013 (PROPOSED)",
        "resolution": "Do NOT downgrade or silently upgrade c0d5bac; expose already-present c0d5bac features first and evaluate f4eb3421 PDO sync via separate ADR.",
    },
    {
        "conflict_id": "CONF-004",
        "status": "APPROVED_RESOLUTION",
        "decision_authority": "TECHNICAL_SPEC_APPROVED_BY_D06",
        "owner_action_required": "None (resolved under mandatory rule D06 without arbitrary 32 MiB product cap).",
        "parties": ["Legacy zfl_live.rs R9382 (128 MiB ceiling)", "Legacy ZFLLiveBackend.m U1567 (no arbitrary ceiling)"],
        "disposition": f"{def_media_limit} / D06 (RESOLVED)",
        "resolution": "Unified bounded streaming disk-checked contract across Rust and UIKit without arbitrary 32 MiB product cap.",
    },
    {
        "conflict_id": "CONF-005",
        "status": "APPROVED_RESOLUTION",
        "decision_authority": "APPROVED_ADR_0008_AND_G1_3",
        "owner_action_required": "None unless owner later requests multi-device writer coordination or changes H04 Option A.",
        "parties": ["H04 / P8-FINAL-04 multi-device archive writer", "Single local POSIX flock + ZFLANC4 writer"],
        "disposition": "EXC-0006 / ADR-0008 Option A (APPROVED)",
        "resolution": "Approved single-writer local archive (H04 Option A) plus G1.3 F/X fallbacks (EXC-0001..EXC-0005).",
    },
]

DEDUP_REPORT = {
    "schema_version": 1,
    "generated_at_utc": "2026-12-06T12:25:00Z",
    "original_counts": {
        "a00_a11_corrective_entries": len(fix_ev["findings"]),
        "a00_a09_checkpoint_criteria": len(cp_crit),
        "a12_proposed_entries": 18,
        "a13_existing_findings": 106,
        "a13_new_completion_findings": len(ext.NEW_A13_FINDINGS),
        "a13_non_defect_notes": 1,
        "ref_documentary_requirements": len(refs_data["cp14"]),
        "cref_existing_cp20_28": len(crefs_data),
        "cref_new_cp29_completion": len(ext.NEW_CREFS),
        "g11_acceptance_rows": len(g11_ids),
        "g12_parity_groups": len(g12_ids),
        "g41_backlog_tasks": len(backlog_old["tasks"]),
        "g2_dispositions": 12,
        "adrs_existing": 8,
        "total_original_identifiers": len(orig_map),
    },
    "canonical_counts": {
        "REQ": len(feature_matrix_reqs),
        "DEF": len(DEFECTS),
        "TASK": len(BACKLOG["tasks"]),
        "TEST": len(ACCEPTANCE["tests"]),
        "ADR": len(cat.ADRS),
        "EXC": len(cat.EXCEPTIONS),
        "EVD": len(src_inv["evidence"]),
    },
    "deduplication_summary": {
        "defect_duplicate_and_root_cause_groups": len(dup_groups),
        "raw_defect_findings_consolidated": 226,
        "canonical_defects_produced": len(DEFECTS),
        "net_defect_reduction": 226 - len(DEFECTS),
        "a00_a11_smoke_standalone": len(DEFEATS_A11),
        "a00_a11_smoke_reconciled_into_parity_defects": 80 - len(DEFEATS_A11),
        "raw_requirement_entries_consolidated": 338 + 345 + 50 + 38,
        "canonical_requirements_produced": len(feature_matrix_reqs),
        "explicit_splits": len(splits),
        "superseded_entries": len(superseded),
        "unresolved_conflicts_and_contradictions": len(contradictions),
        "conflicts_pending_owner_decision": sum(1 for c in contradictions if c["status"] in ("PENDING_OWNER_DECISION", "PROPOSED_ADR_PENDING_OWNER")),
        "conflicts_with_approved_resolution": sum(1 for c in contradictions if c["status"] == "APPROVED_RESOLUTION"),
    },
    "defect_duplicate_groups": dup_groups,
    "requirement_merge_groups": req_merges,
    "requirement_and_finding_splits": splits,
    "superseded_entries": superseded,
    "unresolved_conflicts": contradictions,
}
(ROOT / "DEDUPLICATION-REPORT.json").write_text(json.dumps(DEDUP_REPORT, indent=2) + "\n")

# Update SOURCE-INVENTORY.json cleanly (including SPEC-001 ancestry & SPEC-005 demo breakdown)
src_inv["counts"]["ingested_original_identifiers"]["cref_completed_cp29"] = len(ext.NEW_CREFS)
src_inv["counts"]["ingested_original_identifiers"]["cref_total"] = len(crefs_data) + len(ext.NEW_CREFS)
src_inv["counts"]["ingested_original_identifiers"]["a13_completed_findings"] = len(ext.NEW_A13_FINDINGS)
src_inv["counts"]["ingested_original_identifiers"]["a13_total_findings"] = 106 + len(ext.NEW_A13_FINDINGS)
src_inv["counts"]["ingested_original_identifiers"]["total_original_identifiers"] = len(orig_map)
if "revisions" in src_inv and "whatsapp_rust" in src_inv["revisions"]:
    src_inv["revisions"]["whatsapp_rust"]["delta_legacy_ahead_of_desktop_commits"] = 237
    src_inv["revisions"]["whatsapp_rust"]["delta_head_ahead_of_legacy_commits"] = 21
    src_inv["revisions"]["whatsapp_rust"]["delta_head_ahead_of_desktop_commits"] = 258
    src_inv["revisions"]["whatsapp_rust"]["ancestry_verified_by_git_rev_list"] = (
        "linear: 719f294 (desktop) +237-> c0d5bac (legacy, merge-base) +21-> f4eb3421 (upstream HEAD); total 719f294..f4eb3421 = +258"
    )
src_inv["demo_count_reconciliation"] = {
    "preliminary_count_reported": 234,
    "verified_apply_flags_unique_count": 249,
    "verified_apply_flags_match_arms": 213,
    "verified_apply_flags_alias_arms": 22,
    "verified_apply_flags_extra_alias_tokens": 36,
    "verified_cli_demo_switches": 12,
    "total_demo_scenarios_cataloged": 261,
    "captured_desktop_reference_screenshots": 18,
    "executed_legacy_behavioral_demo_tests": 0,
    "delta_explanation": (
        "SPEC-005: Early census regex matched 225 single-line flag arms + 9 preliminary switches = 234. "
        "Exact AST/string extraction of crmne/zapfast src/demo.rs::apply_flags yields 213 distinct match arms "
        "(scenarios), 22 of which define multi-flag aliases (+36 extra tokens = 249 unique flag strings), plus 12 CLI --demo* switches = 261 cataloged tokens. "
        "18 reference PNGs were executed headless against ZapFast Desktop; 0 Legacy synthetic tour UI behavioral tests have been executed yet (TASK-0041 / TEST-0054 OPEN)."
    ),
    "evidence_file": "scripts/spec/data/demo_flags_249.json",
}
for ev in src_inv["evidence"]:
    if ev["id"] == "EVD-0007":
        ev["summary"] = (
            "Historical ZapFast Desktop reference (Cargo.toml 0.21.3, +92 commits past tag v0.21.3 a6f0f62; "
            "432 tracked blobs, 158 src/ modules, 213 apply_flags scenarios / 249 unique tokens + 12 CLI switches = 261)."
        )
src_inv["a13_cp29_new_crefs"] = [
    {"id": c[0], "reference_file_and_range": c[1], "ref_crosslink": c[2], "code_behavior": c[3], "target_evidence": c[4], "state": c[5], "proposed_acceptance": c[6]}
    for c in ext.NEW_CREFS
]
src_inv["a13_cp29_new_findings"] = [
    {"id": f[0], "severity": f[1], "domain": f[2], "summary": f[3], "related_ids": f[4], "evidence_refs": f[5]}
    for f in ext.NEW_A13_FINDINGS
]
for c in src_inv["a13_cp29_new_crefs"]:
    if c["id"] == "CREF-334":
        c["target_evidence"] = "Desktop uses src/demo.rs 249 apply_flags (reconciled from 234) + 12 CLI switches."
(ROOT / "SOURCE-INVENTORY.json").write_text(json.dumps(src_inv, indent=2) + "\n")

print("SUCCESS! Canonical reconciliation datasets generated:")
print("  Total original IDs mapped:", len(orig_map))
print("  REQ:", len(feature_matrix_reqs), "EXC:", len(cat.EXCEPTIONS))
print("  DEF:", len(DEFECTS), "(", len(DEFEATS_A11), "standalone A00-A11/SMOKE +", len(ATOMIC_RECONCILED), "reconciled/atomic DEFs)")
print("  TASK:", len(BACKLOG["tasks"]), "TEST:", len(ACCEPTANCE["tests"]), "ADR:", len(cat.ADRS))
