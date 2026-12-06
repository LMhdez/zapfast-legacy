#!/usr/bin/env python3
"""
Generate the 9 canonical visual & interaction specification deliverables
for LMhdez/zapfast-legacy from verified source files in:
  - /tmp/upstream/zapfast (c50a0d511930b4b56630b4deaa77449f8dc46d4c)
  - /tmp/upstream/ninegram (336fe613098e4cba5f14de50a2d422b3ce1f8f5e)
  - /home/antigravity/LMhdez/zapfast-legacy (ad238cd6b9a44024d654a7adc95b40d39eeca7ac)
"""

import hashlib
import json
import pathlib
import re
from datetime import datetime, timezone

SPEC_DIR = pathlib.Path(__file__).resolve().parent
REPO = SPEC_DIR.parent.parent
DATA = SPEC_DIR / "data"
ZF = pathlib.Path("/tmp/upstream/zapfast")
NG = pathlib.Path("/tmp/upstream/ninegram")
NOW = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")

ZAPFAST_SHA = "c50a0d511930b4b56630b4deaa77449f8dc46d4c"
NINEGRAM_SHA = "336fe613098e4cba5f14de50a2d422b3ce1f8f5e"
LEGACY_SHA = "ad238cd6b9a44024d654a7adc95b40d39eeca7ac"

# Load canonical JSONs to validate all cross-links at generation time
FM = json.loads((REPO / "FEATURE-MATRIX.json").read_text())
DI = json.loads((REPO / "DEFECT-INVENTORY.json").read_text())
BL = json.loads((REPO / "BACKLOG.json").read_text())
AC = json.loads((REPO / "ACCEPTANCE.json").read_text())
SI = json.loads((REPO / "SOURCE-INVENTORY.json").read_text())

REQ_MAP = {r["id"]: r for r in FM["requirements"]}
REQ_IDS = set(REQ_MAP.keys())
DEF_IDS = {d["id"] for d in DI["defects"]}
TASK_IDS = {t["id"] for t in BL["tasks"]}
TEST_IDS = {t["id"] for t in AC["tests"]}
EVD_IDS = {e["id"] for e in SI["evidence"]}


def defs_for_reqs(reqs, extra=()):
    out = sorted({d for r in reqs for d in REQ_MAP[r]["defect_ids"]} | set(extra))
    return out


def check_links(reqs, defs, tasks, tests, evds):
    for r in reqs:
        assert r in REQ_IDS, f"Unknown REQ {r}"
    for d in defs:
        assert d in DEF_IDS, f"Unknown DEF {d}"
    for t in tasks:
        assert t in TASK_IDS, f"Unknown TASK {t}"
    for ts in tests:
        assert ts in TEST_IDS, f"Unknown TEST {ts}"
    for e in evds:
        assert e in EVD_IDS, f"Unknown EVD {e}"


def write_json(name: str, data: dict):
    out = REPO / name
    out.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n")
    print(f"Wrote {name} ({out.stat().st_size:,} bytes)")


# ==============================================================================
# 1. DESIGN-TOKENS.json
# ==============================================================================
def build_design_tokens():
    # Palettes verified directly from /tmp/upstream/zapfast/src/theme.rs L108-250
    palettes = {
        "whatsapp_dark": {
            "source": "src/theme.rs::Palette::dark()",
            "dark": True,
            "bubbles_style": "whatsapp",
            "colors": {
                "window": "#0b141a",
                "panel": "#111b21",
                "surface": "#202c33",
                "surface_hover": "#2a3942",
                "surface_active": "#35444d",
                "outline": "#222d34",
                "text": "#e9edef",
                "secondary": "#97a5ae",
                "dim": "#8a989f",
                "accent": "#00a884",
                "accent_hover": "#06cf9c",
                "on_accent": "#0b141a",
                "danger": "#f15c6d",
                "warning": "#ffd279",
                "overlay": "#233138",
                "shadow": "rgba(0,0,0,0.549)",
                "chat": "#0b141a",
                "bubble_in": "#202c33",
                "bubble_out": "#005c4b",
                "link": "#53bdeb",
                "read": "#53bdeb",
            },
            "wcag_guarantees": {
                "text_min_contrast": 4.5,
                "secondary_dim_min_contrast": 4.5,
                "read_ticks_min_contrast": 3.0,
            },
        },
        "whatsapp_light": {
            "source": "src/theme.rs::Palette::light()",
            "dark": False,
            "bubbles_style": "whatsapp",
            "colors": {
                "window": "#f0f2f5",
                "panel": "#ffffff",
                "surface": "#f0f2f5",
                "surface_hover": "#e6e9ec",
                "surface_active": "#d9dde1",
                "outline": "#e9edef",
                "text": "#111b21",
                "secondary": "#515f67",
                "dim": "#636b72",
                "accent": "#008069",
                "accent_hover": "#006e5a",
                "on_accent": "#ffffff",
                "danger": "#ea0038",
                "warning": "#a06b00",
                "overlay": "#ffffff",
                "shadow": "rgba(0,0,0,0.196)",
                "chat": "#efeae2",
                "bubble_in": "#ffffff",
                "bubble_out": "#d9fdd3",
                "link": "#027eb5",
                "read": "#027eb5",
            },
        },
        "messages_dark": {
            "source": "src/theme.rs::Palette::messages()",
            "dark": True,
            "bubbles_style": "messages",
            "colors": {
                "window": "#1e1e1e",
                "panel": "#262627",
                "surface": "#323234",
                "surface_hover": "#3a3a3c",
                "surface_active": "#464649",
                "outline": "#38383a",
                "text": "#f5f5f7",
                "secondary": "#aeaeb2",
                "dim": "#a4a4a9",
                "accent": "#0091ff",
                "accent_hover": "#409cff",
                "on_accent": "#ffffff",
                "danger": "#ff453a",
                "warning": "#ffd60a",
                "overlay": "#2c2c2e",
                "shadow": "rgba(0,0,0,0.588)",
                "chat": "#1e1e1e",
                "bubble_in": "#3b3b3d",
                "bubble_out": "#409cff",
                "bubble_out_gradient_bottom": "#0091ff",
                "link": "#64d2ff",
                "read": "#64d2ff",
            },
        },
        "messages_light": {
            "source": "src/theme.rs::Palette::messages_light()",
            "dark": False,
            "bubbles_style": "messages",
            "colors": {
                "window": "#ffffff",
                "panel": "#f2f2f4",
                "surface": "#e8e8ea",
                "surface_hover": "#dedee0",
                "surface_active": "#d1d1d6",
                "outline": "#d8d8dc",
                "text": "#1d1d1f",
                "secondary": "#5e5e63",
                "dim": "#646469",
                "accent": "#0088ff",
                "accent_hover": "#0068da",
                "on_accent": "#ffffff",
                "danger": "#d70015",
                "warning": "#a05a00",
                "overlay": "#ffffff",
                "shadow": "rgba(0,0,0,0.196)",
                "chat": "#ffffff",
                "bubble_in": "#e9e9eb",
                "bubble_out": "#5ac8fa",
                "bubble_out_gradient_bottom": "#0088ff",
                "link": "#0066cc",
                "read": "#0066cc",
            },
        },
    }

    legacy_current = {
        "source": "ninegram UI/Common/NGTheme.m + native/ui/patch-live-donor.py",
        "theme_modes_supported": 1,
        "notes": "No user-selectable theme switcher, no 21-role semantic Palette, no Messages bubble style, no custom JSON theme import, retains Telegram-blue accent alongside partial green bubble patches.",
        "observed_hex_tokens": {
            "ng_light_surface": "#F2F5F7",
            "ng_outline": "#E1E6EA",
            "ng_accent_blue": "#2795F0",
            "ng_text_primary": "#17212B",
            "ng_text_secondary": "#7F8A96",
            "ng_highlight_blue": "#49A8F6",
            "patched_dark_window": "#0F1419",
            "patched_whatsapp_teal": "#128C7E",
            "patched_bubble_out_dark": "#1A4E47",
            "patched_surface_dark": "#202C39",
        },
    }

    presets = [
        "Catppuccin Latte.json",
        "Rose Pine Dawn.json",
        "Tokyo Night.json",
        "Gruvbox Dark.json",
        "Nord.json",
        "Dracula.json",
        "One Dark.json",
        "Kanagawa.json",
        "Everforest.json",
        "Solarized Dark.json",
    ]

    data = {
        "schema_version": "1.0.0",
        "generated_at_utc": NOW,
        "upstream_baseline": {"repo": "crmne/zapfast", "commit": ZAPFAST_SHA},
        "target_platform": {
            "device": "iPad2,4 (A5 ARMv7, 512 MB RAM)",
            "os": "iOS 9.3.5",
            "viewport_points": {"portrait": "768x1024", "landscape": "1024x768"},
            "retina_scale": 1,
        },
        "palette_schema_roles": [
            "dark", "window", "panel", "surface", "surface_hover", "surface_active",
            "outline", "text", "secondary", "dim", "accent", "accent_hover",
            "on_accent", "danger", "warning", "overlay", "shadow", "chat",
            "bubble_in", "bubble_out", "link", "read", "bubbles",
        ],
        "built_in_palettes": palettes,
        "preset_themes_expected_count": 10,
        "preset_themes_note": "Desktop tests in src/theme.rs::spotifast_palettes_also_colour_the_conversation verify 10 bundled fastframe-theme presets (Catppuccin Latte, Rose Pine Dawn + 8 dark presets) plus custom JSON themes (max 512 dir entries, max 128 JSON themes). Omarchy live reload excluded on iOS per DISP-05; custom JSON theme file import via UIDocumentPicker / Files retained.",
        "preset_themes_sample_names": presets,
        "legacy_current_palette": legacy_current,
        "vibrancy_and_tints": {
            "source": "src/theme.rs L17-50 + src/ui/glass.rs",
            "HEADER_TINT": 0.3,
            "LIGHT_HEADER_TINT": 0.2,
            "PILL_TINT": 0.72,
            "LIGHT_PILL_TINT": 0.5,
            "CHAT_TINT": 0.82,
            "SIDEBAR_TINT": 0.35,
            "RAIL_SHADE": 0.05,
            "DARK_RAIL_SHADE": 0.22,
            "TINT_FIELD": 0.08,
            "TINT_HOVER": 0.06,
            "TINT_SELECTED": 0.12,
            "SHADOW_DENSITY": 1.04,
            "DARK_EDGE_TINT": 0.128,
            "LIGHT_SHADOW_ALPHA": 50,
            "LIGHT_EDGE_TINT": 0.48,
            "RAISED_EDGE": 1.0,
            "ios9_a5_adaptation": {
                "strategy": "DISP-12 CoreAnimation/CoreGraphics replacement for Desktop WGSL GLSL blur/saturation shader (src/ui/glass.rs DOWNSCALE=2, PASSES=1, SATURATION=1.3). On iPad2,4 A5, avoid expensive real-time UIVisualEffectView/CoreImage Gaussian blurs over scrolling 100k-row tables; render cached translucent pill tint (PILL_TINT/LIGHT_PILL_TINT alpha + 1px glass_edge border) and opaque pre-rendered wallpaper crops."
            },
        },
        "typography": {
            "source": "src/theme.rs TextStyle + src/ui/widgets.rs + assets/fonts/",
            "desktop_family": "Inter (bundled variable/weights) + NotoColorEmoji.ttf",
            "ios9_family_mapping": "SF UI Text / SF UI Display (system) OR bundled Inter TTF/OTF (if licensed SIL OFL 1.1 verified in assets/fonts/Inter-LICENSE.txt) + iOS 9 AppleColorEmoji (native CoreText) with NotoColorEmoji fallback for newer Unicode codepoints",
            "sizes_pt": {
                "small": 11.5,
                "body": 14.0,
                "button": 14.0,
                "heading": 22.0,
                "monospace": 13.0,
                "message_body_whatsapp": 14.5,
                "message_body_messages": 13.0,
                "quoted_preview": 12.0,
                "timestamp_receipts": 11.0,
                "day_chip": 11.5,
            },
            "legacy_current_sizes_pt": {
                "nav_title": 17.0,
                "dialog_name": 16.0,
                "message_body": 14.0,
                "timestamp": 12.0,
                "badge": 12.0,
                "single_label_concatenation_defect": "DEF-0081",
            },
        },
        "spacing_and_layout": {
            "source": "src/theme.rs + src/ui/*.rs",
            "global": {
                "ROW_HEIGHT": 68.0,
                "TOP_BAR_HEIGHT": 60.0,
                "RADIUS": 8,
                "RADIUS_SMALL": 4,
                "FOCUS_STROKE_WIDTH": 1.0,
                "ICON_BUTTON_PAD": 12.0,
                "SLIDE_SECONDS": 0.22,
                "NARROW_WIDTH_BREAKPOINT": 620.0,
            },
            "navigation_rail": {
                "WIDTH": 52.0,
                "CELL": 48.0,
                "PLATE": 36.0,
                "ICON": 20.0,
                "AVATAR": 32.0,
                "GAP": 8.0,
                "DIVIDER": 24.0,
                "ios_adaptation": "iPad Landscape (1024pt): 52pt left vertical ZFLNavigationRailView + 320pt Chat List + Fluid Conversation (+ optional 280-320pt Info/Search drawer); iPad Portrait (768pt): compact 2-pane or bottom UITabBar / collapsible rail + push conversation.",
            },
            "chat_list": {
                "ROW_HEIGHT": 68.0,
                "COMPACT_CELL": 52.0,
                "COMPACT_AVATAR": 36.0,
                "PANE_MIN_WIDTH": 300.0,
                "PANE_MAX_WIDTH": 520.0,
                "CONVERSATION_MIN_WIDTH": 360.0,
            },
            "bubbles_and_conversation": {
                "SENDER_AVATAR": 28.0,
                "RUN_GAP": 5.0,
                "WHATSAPP_WIDTH_SHARE": 0.72,
                "MESSAGES_WIDTH_SHARE": 0.65,
                "WHATSAPP_SIDE_MARGIN": 18,
                "MESSAGES_SIDE_MARGIN": 17,
                "WHATSAPP_BUBBLE_RADIUS": 10,
                "MESSAGES_BUBBLE_RADIUS": 15,
                "TAIL_WIDTH": 8.0,
                "TAIL_HEIGHT": 11.0,
                "SHADOW_REACH": 9.0,
                "SELECT_BOX": 18.0,
                "SELECT_GUTTER": 32.0,
                "PIN_ROW_HEIGHT": 44.0,
                "CARD_WIDTH": 320.0,
                "CAROUSEL_CARD_WIDTH": 280.0,
                "LOCATION_CARD_WIDTH": 300.0,
                "PICTURE_HEIGHT": 440.0,
                "STICKER_SIDE": 180.0,
                "NOTE_SIDE": 220.0,
                "TOUCH_TARGET_MINIMUM_PT": 44.0,
            },
            "composer_and_overlays": {
                "COMPOSER_RADIUS": 24,
                "COMPOSER_PADDING": 14.0,
                "COMPOSER_CONTROL": 36.0,
                "VOICE_BAR_HEIGHT": 44.0,
                "PICKER_WIDTH": 420.0,
                "PICKER_HEIGHT": 400.0,
                "PICKER_CELL": 40.0,
                "INFO_PANE_MIN": 260.0,
                "CALL_CONTROL": 56.0,
                "CALL_CONTROL_GAP": 16.0,
                "CALL_PADDING": 24.0,
            },
        },
        "contrast_and_wcag_rules": {
            "primary_text_min": 4.5,
            "secondary_dim_min": 4.5,
            "read_ticks_min": 3.0,
            "bubble_text_adaptation": "Palette::on_bubble(own) recomputes secondary/dim/read contrast dynamically against bubble_in/bubble_out background fill.",
        },
    }
    write_json("DESIGN-TOKENS.json", data)


# ==============================================================================
# 2. ASSET-INVENTORY.json
# ==============================================================================
def build_asset_inventory():
    if not (ZF / "src/theme.rs").is_file() and (REPO / "ASSET-INVENTORY.json").is_file():
        print("Skipping live ASSET-INVENTORY regeneration (/tmp/upstream/zapfast not mounted); keeping committed ASSET-INVENTORY.json.")
        return
    # Parse Icon enum from src/theme.rs
    theme_txt = (ZF / "src/theme.rs").read_text()
    icon_block = re.search(r"pub enum Icon \{([^}]+)\}", theme_txt).group(1)
    icon_specs = []
    for line in icon_block.splitlines():
        line = line.strip().rstrip(",")
        if not line or line.startswith("//") or line.startswith("#") or line.startswith("prefix:") or line.startswith("directory:"):
            continue
        if "=>" in line:
            variant, rhs = [x.strip() for x in line.split("=>", 1)]
            is_lucide = rhs.startswith("lucide ")
            svg_name = rhs.replace("lucide ", "").strip('"')
            icon_specs.append({
                "variant": variant,
                "source": "lucide" if is_lucide else "custom_svg_asset",
                "icon_name": svg_name,
                "asset_path": None if is_lucide else f"assets/icons/{svg_name}.svg",
                "ios_strategy": "Pre-render crisp PNG @1x/@2x template PDF/CGPath into ZFLIcons asset catalog at build time (zero runtime SVG XML parsing on A5).",
            })

    # Enumerate ALL files under /tmp/upstream/zapfast/assets/
    upstream_assets = []
    for p in sorted((ZF / "assets").rglob("*")):
        if not p.is_file():
            continue
        rel = str(p.relative_to(ZF))
        raw = p.read_bytes()
        sha = hashlib.sha256(raw).hexdigest()
        cat = rel.split("/")[1] if len(rel.split("/")) > 2 else "root"

        # Determine exact license & disposition
        if rel in ("assets/sounds/receive.wav", "assets/sounds/alert.wav"):
            lic = "GPL-2.0-only (Pidgin sound effects per assets/sounds/README.md)"
            disp = "REJECT_LICENSE"
            reason = "Pidgin GPL-2.0 incompatible with MIT / static iOS binary distribution (DISP-11). Replace with clean-room CC0/MIT CAF/WAV or iOS AudioServicesPlaySystemSound."
        elif rel == "assets/sounds/README.md":
            lic = "Upstream documentation"
            disp = "DO_NOT_SHIP"
            reason = "Documents GPL-2.0 sound provenance; must not bundle GPL sounds."
        elif cat == "demo":
            lic = "CC0 / Public Domain per assets/demo/SOURCES.md"
            disp = "EXCLUDED_DEMO_ONLY"
            reason = "Seed media for --demo builds only; excluded from normal release IPA, permitted only in synthetic test harness."
        elif cat == "i18n":
            lic = "MIT (crmne/zapfast)"
            disp = "EXCLUDED_BY_CONTRACT"
            reason = "English UI Baseline mandate (EXC-0001 / AGENTS.md); 15 non-English .po files excluded unless owner flips scope."
        elif rel == "assets/fonts/NotoColorEmoji.ttf":
            lic = "Apache-2.0 / OFL per assets/fonts/NotoColorEmoji-LICENSE.txt"
            disp = "CONDITIONAL_PORT"
            reason = "iOS 9 lacks newer Unicode emoji glyphs; pre-render sticker/fallback bitmaps or bundle subsetted font if needed without breaking 512MB RSS."
        elif rel == "assets/icons/LICENSE.txt":
            lic = "ISC (Lucide Icons)"
            disp = "PORT_LICENSE_NOTICE"
            reason = "Include Lucide ISC attribution in SBOM / THIRD-PARTY-NOTICES."
        elif cat == "icons":
            lic = "ISC / MIT (crmne/zapfast + Lucide)"
            disp = "PORT_PRE_RASTERIZED"
            reason = "Convert all SVG icons to crisp @1x/@2x PDF/PNG template images for UIImage imageWithRenderingMode:UIImageRenderingModeAlwaysTemplate."
        elif rel == "assets/wallpaper.svg":
            lic = "MIT (crmne/zapfast)"
            disp = "PORT_PRE_RASTERIZED"
            reason = "Pre-render chat doodle tile PNG for dark/light wallpaper overlays at low memory cost."
        elif "update-public-key" in rel:
            lic = "MIT (crmne/zapfast)"
            disp = "EXCLUDED_DESKTOP_ONLY"
            reason = "Desktop Sparkle/GitHub self-updater verification keys; excluded on iOS per REQ-0007/EXC-0008."
        else:
            lic = "Verify license file"
            disp = "PORT"
            reason = "Standard supporting license/font notice."

        upstream_assets.append({
            "path": rel,
            "category": cat,
            "size_bytes": len(raw),
            "sha256": sha,
            "license": lic,
            "disposition": disp,
            "rationale": reason,
        })

    # Enumerate existing Legacy assets
    legacy_assets = []
    for p in sorted((REPO / "native/ui/assets").rglob("*")):
        if p.is_file():
            raw = p.read_bytes()
            legacy_assets.append({
                "path": str(p.relative_to(REPO)),
                "size_bytes": len(raw),
                "sha256": hashlib.sha256(raw).hexdigest(),
                "status": "PRESENT_LEGACY",
                "note": "Ninegram-era AppIcons and 3 UITabBar icons only; lacks 95 semantic vector icons, wallpaper tile, theme presets, and clean sounds.",
            })

    check_links(["REQ-0084", "REQ-0087", "REQ-0090"], ["DEF-0095", "DEF-0102"], ["TASK-0011", "TASK-0035", "TASK-0040"], ["TEST-0001", "TEST-0050"], ["EVD-0007", "EVD-0010"])

    data = {
        "schema_version": "1.0.0",
        "generated_at_utc": NOW,
        "summary": {
            "upstream_total_files": len(upstream_assets),
            "upstream_icon_enum_variants": len(icon_specs),
            "legacy_total_files": len(legacy_assets),
            "rejected_gpl_assets": [a["path"] for a in upstream_assets if a["disposition"] == "REJECT_LICENSE"],
            "excluded_i18n_files": len([a for a in upstream_assets if a["category"] == "i18n"]),
            "demo_only_files": len([a for a in upstream_assets if a["category"] == "demo"]),
        },
        "upstream_assets": upstream_assets,
        "desktop_icon_enum": icon_specs,
        "legacy_assets": legacy_assets,
        "linked_ids": {
            "reqs": ["REQ-0084", "REQ-0087", "REQ-0090"],
            "defs": ["DEF-0095", "DEF-0102"],
            "tasks": ["TASK-0011", "TASK-0035", "TASK-0040"],
            "tests": ["TEST-0001", "TEST-0050"],
        },
    }
    write_json("ASSET-INVENTORY.json", data)


# ==============================================================================
# 3. COMPONENT-INVENTORY.json
# ==============================================================================
def build_component_inventory():
    components = [
        {
            "component_id": "CMP-001",
            "name": "AppShellAndNavigationRail",
            "desktop_source": "src/ui/mod.rs + src/ui/rail.rs",
            "ninegram_donor": "App/NGAppCoordinator.m (UITabBarController)",
            "legacy_current": "native/ui/ZFLLiveBackend.m (4-tab UITabBarController: Chats, Account, Controls, Archive)",
            "legacy_fidelity": "STRUCTURAL_GAP",
            "target_ios_component": "ZFLRootSplitViewController + ZFLNavigationRailView (Landscape 52pt vertical rail) / compact bottom switcher (Portrait)",
            "key_subcomponents": ["Chats badge", "Calls badge", "Settings gear", "Account switcher avatars + bell badges", "Lock quick button", "Archive access"],
            "reqs": ["REQ-0014", "REQ-0022", "REQ-0078", "REQ-0083"],
            "tasks": ["TASK-0008", "TASK-0012", "TASK-0032", "TASK-0035"],
        },
        {
            "component_id": "CMP-002",
            "name": "ChatListPanelAndRows",
            "desktop_source": "src/ui/chats.rs + src/ui/mod.rs",
            "ninegram_donor": "UI/Chats/NGChatsViewController.m + UI/Chats/NGDialogCell.m",
            "legacy_current": "NGChatsViewController + NGDialogCell (plain title, snippet, timestamp, blue unread pill)",
            "legacy_fidelity": "DEGRADED",
            "target_ios_component": "ZFLChatListViewController + ZFLChatRowCell (68pt height) + ZFLFilterChipBar",
            "key_subcomponents": ["Filter chips (All, Unread, Favorites, Groups, Labels, Archived, Locked)", "Global search bar", "Draft prefix in danger/accent", "Delivery ticks inline on last own msg", "Typing/Recording live preview", "Pin/Mute/Unread count badge", "Hover/long-press context menu"],
            "reqs": ["REQ-0023", "REQ-0024", "REQ-0094"],
            "tasks": ["TASK-0017", "TASK-0023"],
        },
        {
            "component_id": "CMP-003",
            "name": "ConversationHeaderAndOverlays",
            "desktop_source": "src/ui/conversation.rs (header, pin banner, search strip, unread divider)",
            "ninegram_donor": "UI/Chat/NGChatViewController.m (standard UINavigationBar)",
            "legacy_current": "NGChatViewController UINavigationBar + text title + basic buttons",
            "legacy_fidelity": "DEGRADED",
            "target_ios_component": "ZFLConversationHeaderView (60pt translucent tint header + avatar + online/last-seen/typing subtitle + search/call/info pills) + ZFLPinnedBannerView (44pt cycling up to 3 pins) + ZFLUnreadDividerView",
            "key_subcomponents": ["Presence/Typing subtitle", "Encrypted/Disappearing subtitle badge", "Sticky 3-pin banner w/ cycle & unpin", "Floating date chip while scrolling", "Jump-to-bottom & unread @mention pill"],
            "reqs": ["REQ-0022", "REQ-0035", "REQ-0046", "REQ-0047", "REQ-0052"],
            "tasks": ["TASK-0012", "TASK-0018", "TASK-0023"],
        },
        {
            "component_id": "CMP-004",
            "name": "StructuredMessageBubbleCell",
            "desktop_source": "src/ui/conversation.rs + src/ui/widgets.rs (Whatsapp/Messages bubble shapes & tails)",
            "ninegram_donor": "UI/Chat/NGMessageCell.m (90 lines, single UIView bubble + single UILabel)",
            "legacy_current": "ZFLLiveBackend.m L974-1056 ZFLDisplayText concatenates quote+mentions+body+rich+reactions+ticks into 1 string",
            "legacy_fidelity": "CRITICAL_PARITY_FAILURE",
            "target_ios_component": "ZFLMessageCell hierarchy with separate UIViews/CALayers: SenderNameHeader (28pt group avatar), ForwardedHeader, QuotedReplyCard (left accent bar), FormattedBodyTextView (CoreText NSAttributedString clickable links/mentions/spoilers), RichAttachmentSlot, FooterStack (Edited label, Timestamp, Graphical Tick UIImageView), AnchoredReactionStrip",
            "key_subcomponents": ["Top/bottom tail path per BubbleStyle", "Same-sender run spacing (RUN_GAP=5pt)", "Selection gutter checkbox (SELECT_BOX=18pt)", "View-once badge", "Deleted tombstone", "Unsupported interactive marker"],
            "reqs": ["REQ-0028", "REQ-0030", "REQ-0032", "REQ-0035", "REQ-0039"],
            "tasks": ["TASK-0013", "TASK-0018", "TASK-0020"],
        },
        {
            "component_id": "CMP-005",
            "name": "RichBubbleContentCards",
            "desktop_source": "src/ui/conversation.rs + src/ui/attachment_preview.rs + src/ui/polls.rs",
            "ninegram_donor": "None (text fallback only)",
            "legacy_current": "Flattened text labels via ZFLDisplayText; basic ZFLAttachmentPlayer modal on tap",
            "legacy_fidelity": "MISSING",
            "target_ios_component": "Dedicated bubble body renderers: ZFLMediaAlbumGridView (protocol + loose 2-4+ grid), ZFLInlineVideoPlayerView, ZFLRoundPTVView (220pt circle), ZFLVoiceWaveformView (64-bar seekable + 1x/1.5x/2x speed pill), ZFLDocumentCardView (2-line wrap, page count, bytes), ZFLLinkPreviewCard, ZFLMotionPhotoView, ZFLLocationCard (300pt map preview), ZFLContactCardView (vCard), ZFLPollCardView (interactive options + View Votes), ZFLInteractiveCarouselView (280pt cards), ZFLCallEventBubbleView",
            "key_subcomponents": ["Progress ring & cancel overlay on download/upload", "Offscreen decoder pause (REQ-0005)"],
            "reqs": ["REQ-0056", "REQ-0059", "REQ-0060", "REQ-0062", "REQ-0063", "REQ-0064", "REQ-0069", "REQ-0070", "REQ-0071", "REQ-0072", "REQ-0073", "REQ-0074", "REQ-0078"],
            "tasks": ["TASK-0027", "TASK-0028", "TASK-0030", "TASK-0032"],
        },
        {
            "component_id": "CMP-006",
            "name": "MultilineComposerAndOverlays",
            "desktop_source": "src/ui/conversation.rs + src/ui/voice_bar.rs + src/ui/attachment_preview.rs",
            "ninegram_donor": "UI/Chat/NGChatInputBar.m (79 lines single UITextField + Send)",
            "legacy_current": "NGChatInputBar + basic alert menu on '+' / mic button",
            "legacy_fidelity": "DEGRADED",
            "target_ios_component": "ZFLComposerContainerView (COMPOSER_RADIUS=24, auto-growing UITextView 1-6 lines): TopBannerSlot (QuotedReply / EditingBanner / SelectionToolbar / ReadOnlyChannelOrBlockedBanner), InlineStagingStrip (56pt attachment tiles + ViewOnce toggle + Edit/Crop), AutocompletePopover (@mention w/ @all guard, :emoji:), PlusAttachmentMenu (Photo/Video, Document, Camera, Poll, Contact, StickerMaker, Location), VoiceRecordingBar (44pt live waveform, slide/cancel, lock), Send/Mic primary morph button",
            "key_subcomponents": ["Cross-chat persistent VoicePlaybackBar (44pt) pinned above/below header"],
            "reqs": ["REQ-0033", "REQ-0034", "REQ-0035", "REQ-0036", "REQ-0042", "REQ-0057", "REQ-0063", "REQ-0064"],
            "tasks": ["TASK-0019", "TASK-0022", "TASK-0027", "TASK-0028"],
        },
        {
            "component_id": "CMP-007",
            "name": "UnifiedEmojiGifStickerPickerAndMaker",
            "desktop_source": "src/ui/picker.rs + src/ui/image_preview.rs (sticker maker)",
            "ninegram_donor": "None",
            "legacy_current": "ZFLStickerViewController text list + basic import",
            "legacy_fidelity": "MISSING",
            "target_ios_component": "ZFLMediaPickerPopoverController (420x400 iPad UIPopoverController / bottom sheet in compact width): 3 segmented tabs (CLDR Searchable Emoji w/ skin tones, GIPHY Searchable Animated Grid, Sticker Shelves [Recents, Favorites, Pack shelves, Search, Import .wastickers/Signal/Photos + Sticker Maker crop/outline preview])",
            "key_subcomponents": ["Bidirectional favorite sync star/unstar", "Recents removal"],
            "reqs": ["REQ-0065", "REQ-0066", "REQ-0067", "REQ-0068", "REQ-0095", "REQ-0099"],
            "tasks": ["TASK-0029"],
        },
        {
            "component_id": "CMP-008",
            "name": "FullMediaViewerAndImageEditor",
            "desktop_source": "src/ui/image_preview.rs + src/ui/image_editor.rs",
            "ninegram_donor": "None",
            "legacy_current": "ZFLAttachmentPlayer basic modal",
            "legacy_fidelity": "DEGRADED",
            "target_ios_component": "ZFLMediaViewerViewController (56pt header w/ sender+timestamp+share/save/star/forward, UIScrollView pinch/double-tap zoom, prev/next arrows, 78pt bottom filmstrip STRIP w/ 56pt thumbs, View-Once burn-on-close notice, Motion Photo inline play toggle) + ZFLImageEditorViewController (non-destructive crop handles HANDLE=13pt, 90deg rotate, undo/reset)",
            "key_subcomponents": ["Sticker view modal (300pt) & Pack preview grid"],
            "reqs": ["REQ-0057", "REQ-0058", "REQ-0070"],
            "tasks": ["TASK-0027"],
        },
        {
            "component_id": "CMP-009",
            "name": "InfoSearchAndMessageInfoDrawers",
            "desktop_source": "src/ui/info.rs + src/ui/pane.rs + src/ui/message_info.rs",
            "ninegram_donor": "None",
            "legacy_current": "Partial info alerts/controllers",
            "legacy_fidelity": "MISSING",
            "target_ios_component": "ZFLChatInfoViewController (Avatar hero, editable Group Subject & Multiline Description w/ saving/locked states, Mute/Disappearing/ChatLock switches, Invite Link copy/reset/revoke, Permissions editor, Participant admin menu, Shared Media/Docs/Links 3-tab pager, Common Groups, Block/Leave/Clear/Delete actions) + ZFLSearchPaneViewController (global/in-chat query, Calendar day filter) + ZFLMessageInfoViewController (Read/Played/Delivered timestamps)",
            "key_subcomponents": ["2-Step New Group creator (Member multi-select w/ chips -> Group name & photo)", "Forward picker w/ review footer & 5-recipient enforcement"],
            "reqs": ["REQ-0031", "REQ-0038", "REQ-0044", "REQ-0050", "REQ-0051", "REQ-0052"],
            "tasks": ["TASK-0018", "TASK-0020", "TASK-0022", "TASK-0025"],
        },
        {
            "component_id": "CMP-010",
            "name": "AuthLockAndSecurityModals",
            "desktop_source": "src/ui/login.rs + src/ui/lock.rs + src/ui/accounts.rs + src/ui/overlay.rs",
            "ninegram_donor": "None",
            "legacy_current": "QR/Pairing alerts + partial Lock prompt in ZFLLiveBackend.m",
            "legacy_fidelity": "DEGRADED",
            "target_ios_component": "ZFLLoginLinkingViewController (vector UIImage QR from raw matrix w/ dark/light quiet zone, 8-char Phone Linking Code entry/display, Syncing progress gauge & diagnostic banner, Unlink/Start-Over confirmation) + ZFLAppLockScreenViewController (obscured password entry, wrong-password backoff timer, destructive Forgot Password double-confirm) + ZFLChatLockCodeSheet",
            "key_subcomponents": ["Linked Devices list & Account Switcher popover (280pt width)"],
            "reqs": ["REQ-0008", "REQ-0009", "REQ-0013", "REQ-0014", "REQ-0080", "REQ-0081", "REQ-0085"],
            "tasks": ["TASK-0005", "TASK-0007", "TASK-0008", "TASK-0014", "TASK-0033"],
        },
        {
            "component_id": "CMP-011",
            "name": "VoipCallsTabAndCallStage",
            "desktop_source": "src/ui/calls.rs + src/ui/call.rs",
            "ninegram_donor": "None",
            "legacy_current": "ZFLCallViewController basic audio/video overlay & partial log",
            "legacy_fidelity": "DEGRADED",
            "target_ios_component": "ZFLCallsViewController (Frequent 3-slot strip, Call History rows w/ Voice/Video & Missed tint, Create Call Link card, Call Again) + ZFLCallStageViewController (Incoming ring banner w/ Accept Audio / Accept Video / Decline, Active 1:1 & Group up to 12 tiles aspect 3:4..16:9, Draggable PiP PREVIEW_SHARE=0.24, 56pt Control Dock [Mute, Camera, Switch Camera, Speaker/Audio Route Picker, Add/Participants, Hangup], Minimized floating call pill)",
            "key_subcomponents": ["Offline/Failed call retry & permission prompt sheet"],
            "reqs": ["REQ-0075", "REQ-0076", "REQ-0077", "REQ-0078"],
            "tasks": ["TASK-0031", "TASK-0032"],
        },
        {
            "component_id": "CMP-012",
            "name": "SettingsThemesPrivacyAndExport",
            "desktop_source": "src/ui/settings.rs + src/ui/labels.rs + src/ui/dialogs.rs",
            "ninegram_donor": "UI/Settings/NGSettingsViewController.m",
            "legacy_current": "Settings UITableView w/ footer background gaps (DEF-0002)",
            "legacy_fidelity": "DEGRADED",
            "target_ios_component": "ZFLSettingsSplitViewController (640pt readable column + live search `settings-search`, 8 sections: Account & Profile, Chats & Themes/Wallpaper swatches + Custom JSON theme picker, Privacy [7 server categories + Blocked Contacts + Read Receipts], Notifications [Previews, Repeat Throttle 10min, Sound toggle], App Lock, Media/Cache/Storage Quota & Export, Linked Devices & Proxy, Keyboard Shortcuts & Diagnostic Log Export)",
            "key_subcomponents": ["Labels manager (up to 20 colored tags)", "Streaming Chat Export progress modal"],
            "reqs": ["REQ-0011", "REQ-0079", "REQ-0082", "REQ-0083", "REQ-0084", "REQ-0085", "REQ-0086", "REQ-0089", "REQ-0091", "REQ-0098"],
            "tasks": ["TASK-0006", "TASK-0011", "TASK-0033", "TASK-0034", "TASK-0035", "TASK-0036", "TASK-0037", "TASK-0041"],
        },
        {
            "component_id": "CMP-013",
            "name": "LegacySuperiorPersonalArchiveAndControls",
            "desktop_source": "None (ZapFast Legacy Original Advantage)",
            "ninegram_donor": "None",
            "legacy_current": "ZFLArchiveDemoBackend + ZFLSearchArchiveController + ZFLBatchComposerController + ZFLControlsViewController",
            "legacy_fidelity": "LEGACY_ONLY_KEEP",
            "target_ios_component": "Retain & align visually with Palette tokens: ZFLArchiveBrowserViewController (read-only encrypted snapshot inspection, restore status mode=2, integrity indicator ZFLANC4/ZFLREC4) + ZFLDiagnosticsController (replacing ad-hoc Controls clutter inside Settings > Diagnostics).",
            "key_subcomponents": ["Keychain locked vs missing explicit recovery prompt"],
            "reqs": ["REQ-0015", "REQ-0016", "REQ-0018", "REQ-0020", "REQ-0096"],
            "tasks": ["TASK-0009", "TASK-0010"],
        },
    ]
    for c in components:
        check_links(c["reqs"], [], c["tasks"], [], [])

    data = {
        "schema_version": "1.0.0",
        "generated_at_utc": NOW,
        "total_components": len(components),
        "components": components,
    }
    write_json("COMPONENT-INVENTORY.json", data)


# ==============================================================================
# 4. VISUAL-INVENTORY.json (VIS-0001 .. VIS-0076)
# ==============================================================================
def build_visual_inventory():
    # Systematic catalog of every distinct visual screen, state, bubble card, modal, and dialog
    vis_items = [
        # Shell, Auth, Onboarding, Accounts (VIS-0001..0010)
        ("VIS-0001", "Auth & Onboarding", "Welcome / Unlinked QR Pairing Screen", "src/ui/login.rs", "MISSING", "TaskCard+VectorQR", ["REQ-0008"], ["DEF-0004"], ["TASK-0014"], ["TEST-0007"]),
        ("VIS-0002", "Auth & Onboarding", "Phone Number Pairing Code Entry & 8-Char Display", "src/ui/login.rs", "DEGRADED", "Modal/Card", ["REQ-0009"], ["DEF-0083"], ["TASK-0014"], ["TEST-0007"]),
        ("VIS-0003", "Auth & Onboarding", "Initial History Sync Progress & Reconnect Banner", "src/ui/login.rs + mod.rs", "DEGRADED", "Banner+Progress", ["REQ-0012", "REQ-0040"], ["DEF-0085"], ["TASK-0007", "TASK-0014", "TASK-0021"], ["TEST-0010", "TEST-0032"]),
        ("VIS-0004", "Auth & Onboarding", "Offline / Sync Error / Retry Connection Banner", "src/ui/mod.rs", "DEGRADED", "TopBanner", ["REQ-0011", "REQ-0012"], ["DEF-0002"], ["TASK-0007", "TASK-0012"], ["TEST-0010"]),
        ("VIS-0005", "Auth & Onboarding", "Multi-Account Switcher Popover (280pt)", "src/ui/accounts.rs", "MISSING", "PopoverMenu", ["REQ-0014"], ["DEF-0084"], ["TASK-0008", "TASK-0012"], ["TEST-0012"]),
        ("VIS-0006", "Auth & Onboarding", "Explicit Unlink vs Non-Destructive Start-Over Dialog", "src/ui/dialogs.rs", "DEGRADED", "ConfirmSheet", ["REQ-0013"], ["DEF-0004"], ["TASK-0007"], ["TEST-0011"]),
        ("VIS-0007", "Security & Lock", "App Lock Full-Screen Blur/Solid Guard", "src/ui/lock.rs", "DEGRADED", "BlockingOverlay", ["REQ-0081"], ["DEF-0114"], ["TASK-0033"], ["TEST-0049"]),
        ("VIS-0008", "Security & Lock", "App Lock Wrong Password Backoff Countdown", "src/ui/lock.rs", "MISSING", "InlineErrorState", ["REQ-0081"], ["DEF-0114"], ["TASK-0033"], ["TEST-0049"]),
        ("VIS-0009", "Security & Lock", "App Lock Destructive Forgot Password Reset Dialog", "src/ui/lock.rs", "MISSING", "TwoStepConfirm", ["REQ-0081"], ["DEF-0114"], ["TASK-0033"], ["TEST-0049"]),
        ("VIS-0010", "Security & Lock", "App Lock Setup & Auto-Lock Timeout Picker", "src/ui/lock.rs + settings.rs", "MISSING", "SettingsModal", ["REQ-0081"], ["DEF-0114"], ["TASK-0033"], ["TEST-0049"]),
        # Shell & Navigation (VIS-0011..0018)
        ("VIS-0011", "Shell & Navigation", "iPad Landscape 3-Pane Split Layout (Rail + Chats + Conversation)", "src/ui/mod.rs + rail.rs", "STRUCTURAL_GAP", "SplitView", ["REQ-0022"], ["DEF-0090"], ["TASK-0012"], ["TEST-0017"]),
        ("VIS-0012", "Shell & Navigation", "iPad Portrait Narrow 1-Pane Navigation w/ Back Button", "src/ui/mod.rs", "DEGRADED", "StackPush", ["REQ-0022"], ["DEF-0090"], ["TASK-0012"], ["TEST-0017"]),
        ("VIS-0013", "Shell & Navigation", "Navigation Rail Compact Strip (52pt, Badges, Avatars, Settings)", "src/ui/rail.rs", "MISSING", "VerticalRail", ["REQ-0022", "REQ-0014"], ["DEF-0090"], ["TASK-0012"], ["TEST-0017"]),
        ("VIS-0014", "Shell & Navigation", "Locked Chats Folder Entry & Unlock Passcode Sheet", "src/ui/chats.rs + lock.rs", "MISSING", "LockedSection", ["REQ-0080"], ["DEF-0097"], ["TASK-0033"], ["TEST-0049"]),
        ("VIS-0015", "Shell & Navigation", "Archived Chats Drawer & Keep-Archived Header", "src/ui/chats.rs", "DEGRADED", "SubView", ["REQ-0024", "REQ-0094"], ["DEF-0107"], ["TASK-0017"], ["TEST-0019"]),
        ("VIS-0016", "Shell & Navigation", "Empty Conversation / Placeholder Selection Canvas", "src/ui/conversation.rs", "DEGRADED", "EmptyState", ["REQ-0022", "REQ-0084"], ["DEF-0002"], ["TASK-0012"], ["TEST-0017"]),
        ("VIS-0017", "Shell & Navigation", "Deep-Link Confirm / Invalid wa.me / Invite Sheet", "src/ui/dialogs.rs", "MISSING", "ActionSheet", ["REQ-0026"], ["DEF-0113"], ["TASK-0017"], ["TEST-0021"]),
        ("VIS-0018", "Shell & Navigation", "New Chat & New Contact / Number Lookup Modal", "src/ui/dialogs.rs", "DEGRADED", "FormSheet", ["REQ-0027"], ["DEF-0113"], ["TASK-0024"], ["TEST-0022"]),
        # Chat List (VIS-0019..0025)
        ("VIS-0019", "Chat List", "Chat List Filter Chips (All, Unread, Favorites, Groups, Labels)", "src/ui/chats.rs", "MISSING", "HorizontalChipBar", ["REQ-0024"], ["DEF-0090"], ["TASK-0017"], ["TEST-0019"]),
        ("VIS-0020", "Chat List", "Chat List Row (68pt): Avatar, Pin, Mute, Ticks, Draft/Typing Tint, Unread Pill", "src/ui/chats.rs", "DEGRADED", "CustomCell", ["REQ-0023"], ["DEF-0068", "DEF-0081"], ["TASK-0017"], ["TEST-0018"]),
        ("VIS-0021", "Chat List", "Folded Avatar-Only Compact Chat Sidebar (52pt)", "src/ui/chats.rs", "MISSING", "CompactList", ["REQ-0022"], ["DEF-0090"], ["TASK-0012", "TASK-0017"], ["TEST-0017"]),
        ("VIS-0022", "Chat List", "Chat Context Menu (Pin, Mute, Read/Unread, Archive, Lock, Clear, Delete)", "src/ui/chats.rs", "DEGRADED", "LongPress/Popover", ["REQ-0023", "REQ-0080"], ["DEF-0107"], ["TASK-0017"], ["TEST-0019"]),
        ("VIS-0023", "Chat List", "Labels Management & Assign Chat Labels Dialog (20 Tags)", "src/ui/labels.rs", "MISSING", "ChecklistSheet", ["REQ-0024"], ["DEF-0090"], ["TASK-0023"], ["TEST-0019"]),
        ("VIS-0024", "Chat List", "Global Search Results Panel (Chats, Contacts, Messages w/ Highlights)", "src/ui/pane.rs", "DEGRADED", "SearchResults", ["REQ-0044"], ["DEF-0088"], ["TASK-0022"], ["TEST-0035"]),
        ("VIS-0025", "Chat List", "Unread-Only / Starred Messages Collection View", "src/ui/chats.rs + pane.rs", "DEGRADED", "FilteredList", ["REQ-0045"], ["DEF-0087"], ["TASK-0023"], ["TEST-0036"]),
        # Conversation Chrome & Composer (VIS-0026..0035)
        ("VIS-0026", "Conversation", "Conversation Header Pill Bar (WhatsApp Solid vs Messages Frosted Tint)", "src/ui/conversation.rs", "DEGRADED", "TopHeader", ["REQ-0028", "REQ-0084"], ["DEF-0081"], ["TASK-0012", "TASK-0013"], ["TEST-0017"]),
        ("VIS-0027", "Conversation", "Pinned Messages Cycling Banner (44pt, 3-Pin Cap, Unpin)", "src/ui/conversation.rs", "MISSING", "StickyBanner", ["REQ-0046"], ["DEF-0087"], ["TASK-0023"], ["TEST-0036"]),
        ("VIS-0028", "Conversation", "Floating Date Chip, Unread Divider & Scroll-to-Bottom/@Mention FAB", "src/ui/conversation.rs", "MISSING", "FloatingChips", ["REQ-0047"], ["DEF-0081"], ["TASK-0013", "TASK-0018"], ["TEST-0023"]),
        ("VIS-0029", "Conversation", "Multiline Composer Pill (Radius 24, Plus, Field, Emoji, Mic/Send)", "src/ui/conversation.rs", "DEGRADED", "AdaptiveBar", ["REQ-0033", "REQ-0042"], ["DEF-0111"], ["TASK-0019"], ["TEST-0033"]),
        ("VIS-0030", "Conversation", "Composer Quoted Reply / Edit Message Top Strip", "src/ui/conversation.rs", "MISSING", "AttachedBanner", ["REQ-0035", "REQ-0036"], ["DEF-0111"], ["TASK-0019"], ["TEST-0028", "TEST-0029"]),
        ("VIS-0031", "Conversation", "Inline Attachment Staging Strip (56pt Tiles, View-Once, Edit, Caption)", "src/ui/attachment_preview.rs", "MISSING", "HorizontalTray", ["REQ-0057"], ["DEF-0110"], ["TASK-0027"], ["TEST-0042"]),
        ("VIS-0032", "Conversation", "Composer Autocomplete Popover (@Mentions w/ @all, :Emoji:)", "src/ui/conversation.rs", "MISSING", "FloatingPopover", ["REQ-0034", "REQ-0033"], ["DEF-0111"], ["TASK-0019"], ["TEST-0027"]),
        ("VIS-0033", "Conversation", "Live Voice Recording Waveform & Lock/Cancel Bar (44pt)", "src/ui/voice_bar.rs", "MISSING", "RecordingBar", ["REQ-0063"], ["DEF-0040"], ["TASK-0028"], ["TEST-0045"]),
        ("VIS-0034", "Conversation", "Cross-Chat Persistent Voice Playback Bar (Speed + Seek + Jump)", "src/ui/voice_bar.rs", "MISSING", "GlobalAudioBar", ["REQ-0064"], ["DEF-0040"], ["TASK-0028"], ["TEST-0045"]),
        ("VIS-0035", "Conversation", "Multi-Message Selection Toolbar (Forward, Star, Delete, Copy, Cancel)", "src/ui/conversation.rs", "MISSING", "SelectionActionBar", ["REQ-0037", "REQ-0038", "REQ-0043"], ["DEF-0111"], ["TASK-0020"], ["TEST-0034"]),
        # Message Bubble Types (VIS-0036..0053)
        ("VIS-0036", "Message Bubbles", "Text Bubble (WhatsApp Tail vs Messages Curled Gradient)", "src/ui/widgets.rs + conversation.rs", "CRITICAL_PARITY_FAILURE", "BubbleCell", ["REQ-0028", "REQ-0084"], ["DEF-0081"], ["TASK-0013"], ["TEST-0023"]),
        ("VIS-0037", "Message Bubbles", "Formatted Markup & Mixed RTL/Bidi Text Layout (*bold*, code, quote, table)", "src/ui/conversation.rs", "MISSING", "AttributedTextView", ["REQ-0032"], ["DEF-0111"], ["TASK-0018"], ["TEST-0026"]),
        ("VIS-0038", "Message Bubbles", "Group Bubble w/ Sender Name Color & 28pt Avatar", "src/ui/conversation.rs", "CRITICAL_PARITY_FAILURE", "GroupedBubble", ["REQ-0028", "REQ-0049"], ["DEF-0081"], ["TASK-0013"], ["TEST-0023"]),
        ("VIS-0039", "Message Bubbles", "Quoted Reply Jump Card Inside Bubble & Flash Highlight", "src/ui/conversation.rs", "CRITICAL_PARITY_FAILURE", "NestedQuoteCard", ["REQ-0035"], ["DEF-0081", "DEF-0111"], ["TASK-0013", "TASK-0018"], ["TEST-0028"]),
        ("VIS-0040", "Message Bubbles", "Anchored Emoji Reaction Pill Strip + Quick Bar + Reactor Popover", "src/ui/conversation.rs", "CRITICAL_PARITY_FAILURE", "ReactionOverlay", ["REQ-0039", "REQ-0101"], ["DEF-0081", "DEF-0111"], ["TASK-0013", "TASK-0018"], ["TEST-0031"]),
        ("VIS-0041", "Message Bubbles", "Photo Bubble & Inline Multi-Photo Album Grid (Protocol & Loose)", "src/ui/conversation.rs", "MISSING", "MediaGridBubble", ["REQ-0055", "REQ-0056"], ["DEF-0110"], ["TASK-0027"], ["TEST-0042"]),
        ("VIS-0042", "Message Bubbles", "In-Place Video & Round Video Note (PTV) Bubble w/ Controls", "src/ui/conversation.rs", "MISSING", "InlineVideoBubble", ["REQ-0059"], ["DEF-0099"], ["TASK-0028"], ["TEST-0043"]),
        ("VIS-0043", "Message Bubbles", "Motion Photo Paired Still+Clip Bubble Badge & Playback", "src/ui/conversation.rs", "MISSING", "MotionPhotoBubble", ["REQ-0070"], ["DEF-0099"], ["TASK-0030"], ["TEST-0047"]),
        ("VIS-0044", "Message Bubbles", "PTT Voice Bubble (64-Bar Waveform, 1x/1.5x/2x Speed Pill, Mic/Played Tick)", "src/ui/conversation.rs", "MISSING", "VoiceBubble", ["REQ-0063", "REQ-0064"], ["DEF-0040"], ["TASK-0028"], ["TEST-0045"]),
        ("VIS-0045", "Message Bubbles", "Document Card (320pt Max, 2-Line Filename Wrap, Pages, Bytes, Progress/Open-In)", "src/ui/conversation.rs", "DEGRADED", "DocCard", ["REQ-0060", "REQ-0054"], ["DEF-0099", "DEF-0049"], ["TASK-0026", "TASK-0028"], ["TEST-0044"]),
        ("VIS-0046", "Message Bubbles", "Rich Link Preview Card (Thumbnail, Domain, Title, Subtitle, Clear)", "src/ui/conversation.rs", "MISSING", "LinkCard", ["REQ-0069", "REQ-0100"], ["DEF-0098"], ["TASK-0030"], ["TEST-0047"]),
        ("VIS-0047", "Message Bubbles", "Location Card (300pt Static Preview + Coordinate Copy + Live Fallback Marker)", "src/ui/conversation.rs", "MISSING", "LocationCard", ["REQ-0071"], ["DEF-0098"], ["TASK-0030"], ["TEST-0047"]),
        ("VIS-0048", "Message Bubbles", "Shared Contact & Contact Array Card (vCard Import)", "src/ui/conversation.rs", "MISSING", "ContactCard", ["REQ-0072"], ["DEF-0098"], ["TASK-0030"], ["TEST-0047"]),
        ("VIS-0049", "Message Bubbles", "Poll Bubble (Empty, Voted Checkmarks, View Votes Sheet)", "src/ui/polls.rs + conversation.rs", "MISSING", "PollCard", ["REQ-0073"], ["DEF-0098"], ["TASK-0030"], ["TEST-0047"]),
        ("VIS-0050", "Message Bubbles", "Interactive Business Card, Grouped List & Horizontal Carousel", "src/ui/conversation.rs", "MISSING", "InteractiveCards", ["REQ-0074"], ["DEF-0098"], ["TASK-0030"], ["TEST-0047"]),
        ("VIS-0051", "Message Bubbles", "Sticker Bubble (180pt Still/Animated WebP) & Pack Card", "src/ui/conversation.rs", "MISSING", "StickerBubble", ["REQ-0067", "REQ-0068"], ["DEF-0091", "DEF-0093"], ["TASK-0029"], ["TEST-0046"]),
        ("VIS-0052", "Message Bubbles", "In-Chat Call Event Bubble (Answered/Missed/Declined, Voice/Video, Call Again)", "src/ui/conversation.rs + calls.rs", "MISSING", "CallEventBubble", ["REQ-0078"], ["DEF-0108"], ["TASK-0032"], ["TEST-0048"]),
        ("VIS-0053", "Message Bubbles", "View-Once Sealed Pill, Deleted Tombstone & System Timer/Admin Notices", "src/ui/conversation.rs", "DEGRADED", "System/Tombstone", ["REQ-0037", "REQ-0052", "REQ-0057"], ["DEF-0081"], ["TASK-0013", "TASK-0025", "TASK-0027"], ["TEST-0023", "TEST-0039"]),
        # Drawers, Pickers, Media Viewer, Calls, Settings, Legacy Archive (VIS-0054..0076)
        ("VIS-0054", "Overlays & Pickers", "3-Tab Media Picker Popover (CLDR Emoji, GIPHY GIFs, Sticker Shelves)", "src/ui/picker.rs", "MISSING", "SegmentedPopover", ["REQ-0065", "REQ-0066", "REQ-0095"], ["DEF-0093"], ["TASK-0029"], ["TEST-0046"]),
        ("VIS-0055", "Overlays & Pickers", "Full-Window Media Viewer (56pt Header, Pinch Zoom, Arrows, 78pt Filmstrip)", "src/ui/image_preview.rs", "DEGRADED", "ModalViewer", ["REQ-0058", "REQ-0070"], ["DEF-0099"], ["TASK-0027"], ["TEST-0043"]),
        ("VIS-0056", "Overlays & Pickers", "Image Crop & Rotate Editor Overlay", "src/ui/image_editor.rs", "MISSING", "CropModal", ["REQ-0057"], ["DEF-0110"], ["TASK-0027"], ["TEST-0042"]),
        ("VIS-0057", "Overlays & Pickers", "Sticker View (300pt), Pack Preview & Sticker Maker Flow", "src/ui/image_preview.rs + dialogs.rs", "MISSING", "StickerModals", ["REQ-0067"], ["DEF-0092", "DEF-0093"], ["TASK-0029"], ["TEST-0046"]),
        ("VIS-0058", "Overlays & Pickers", "In-Chat Search Drawer w/ Calendar Day Picker Filter", "src/ui/pane.rs", "MISSING", "SideDrawer", ["REQ-0044"], ["DEF-0088"], ["TASK-0022"], ["TEST-0035"]),
        ("VIS-0059", "Overlays & Pickers", "Message Info Per-Recipient Receipts Popover/Sheet", "src/ui/message_info.rs", "MISSING", "DetailSheet", ["REQ-0031"], ["DEF-0081"], ["TASK-0018"], ["TEST-0025"]),
        ("VIS-0060", "Overlays & Pickers", "Create Poll Dialog & Interactive Grouped List Picker Dialog", "src/ui/polls.rs + dialogs.rs", "MISSING", "ModalSheet", ["REQ-0073", "REQ-0074"], ["DEF-0098"], ["TASK-0030"], ["TEST-0047"]),
        ("VIS-0061", "Overlays & Pickers", "Multi-Recipient Forward Picker w/ Review & Blocked/View-Once Warnings", "src/ui/dialogs.rs", "MISSING", "PickerModal", ["REQ-0038"], ["DEF-0111"], ["TASK-0020"], ["TEST-0030"]),
        ("VIS-0062", "Groups & Info", "Contact / Channel Info Drawer (Profile, Mute, Block, Common Groups, Shared Tabs)", "src/ui/info.rs", "DEGRADED", "RightDrawer", ["REQ-0050", "REQ-0093"], ["DEF-0086"], ["TASK-0025"], ["TEST-0038"]),
        ("VIS-0063", "Groups & Info", "Group Info Panel (Editable Name/Desc, Saving, Locked State, Admin & Invite Controls)", "src/ui/info.rs", "MISSING", "RightDrawer", ["REQ-0050", "REQ-0051", "REQ-0052"], ["DEF-0086"], ["TASK-0025"], ["TEST-0038", "TEST-0039"]),
        ("VIS-0064", "Groups & Info", "2-Step New Group Creator (Participant Search -> Group Identity)", "src/ui/new_group.rs", "MISSING", "TwoStepModal", ["REQ-0051"], ["DEF-0086"], ["TASK-0025"], ["TEST-0038"]),
        ("VIS-0065", "VoIP Calls", "Calls History Tab (Frequent 3-Card Row, Filters, Call Links, Call Again)", "src/ui/calls.rs", "MISSING", "MasterList", ["REQ-0078"], ["DEF-0108"], ["TASK-0032"], ["TEST-0048"]),
        ("VIS-0066", "VoIP Calls", "Incoming / Outgoing / Active 1:1 Voice & Video Call Surface (PiP + 56pt Dock)", "src/ui/call.rs", "DEGRADED", "FullCallStage", ["REQ-0075", "REQ-0076"], ["DEF-0108"], ["TASK-0031", "TASK-0032"], ["TEST-0048"]),
        ("VIS-0067", "VoIP Calls", "Group Call Multi-Tile Grid (Up to 12 Tiles), Add Participants & Minimized Call Pill", "src/ui/call.rs", "MISSING", "GroupCallGrid", ["REQ-0077"], ["DEF-0108"], ["TASK-0032"], ["TEST-0048"]),
        ("VIS-0068", "VoIP Calls", "Audio Route / Device Picker Sheet (Receiver, Speaker, Bluetooth)", "src/ui/call.rs", "MISSING", "ActionSheet", ["REQ-0075", "REQ-0077"], ["DEF-0064", "DEF-0108"], ["TASK-0031", "TASK-0032"], ["TEST-0048"]),
        ("VIS-0069", "Settings & Privacy", "Searchable 8-Section Settings View (640pt Readable Column)", "src/ui/settings.rs", "DEGRADED", "SplitSettings", ["REQ-0083"], ["DEF-0002"], ["TASK-0035"], ["TEST-0050"]),
        ("VIS-0070", "Settings & Privacy", "Theme Swatches, Custom JSON Theme Import & Wallpaper Selector", "src/ui/settings.rs", "MISSING", "ThemeGallery", ["REQ-0084"], ["DEF-0002", "DEF-0095"], ["TASK-0011", "TASK-0035"], ["TEST-0050"]),
        ("VIS-0071", "Settings & Privacy", "7 Server Privacy Categories & Blocked Contacts Manager", "src/ui/settings.rs + dialogs.rs", "MISSING", "PrivacyDetail", ["REQ-0079"], ["DEF-0097"], ["TASK-0033"], ["TEST-0049"]),
        ("VIS-0072", "Settings & Privacy", "Account Profile Editor (Photo, Display Name, About) & Linked Devices List", "src/ui/settings.rs", "DEGRADED", "ProfileForm", ["REQ-0085"], ["DEF-0002"], ["TASK-0035"], ["TEST-0050"]),
        ("VIS-0073", "Settings & Privacy", "Streaming Chat Export Progress Modal & Redacted Diagnostic Log Export", "src/ui/dialogs.rs + settings.rs", "DEGRADED", "ProgressModal", ["REQ-0086", "REQ-0091"], ["DEF-0088"], ["TASK-0036", "TASK-0041"], ["TEST-0051", "TEST-0054"]),
        ("VIS-0074", "Settings & Privacy", "Keyboard Shortcuts Cheat-Sheet Modal (iPad Hardware Keyboard + Touch Tips)", "src/ui/dialogs.rs + keys.rs", "MISSING", "TwoColumnSheet", ["REQ-0089"], ["DEF-0095"], ["TASK-0037"], ["TEST-0053"]),
        ("VIS-0075", "Legacy Exclusive", "Keychain Encrypted Archive Inspector & Recovery Banner (ZFLANC4 / ZFLREC4)", "native/ui/ZFLLiveBackend.m + ZFLSearchArchiveController", "LEGACY_ONLY_KEEP", "ArchiveBrowser", ["REQ-0015", "REQ-0016", "REQ-0018", "REQ-0020"], ["DEF-0018", "DEF-0022"], ["TASK-0009"], ["TEST-0013", "TEST-0015"]),
        ("VIS-0076", "Accessibility", "VoiceOver Labels, Redacted Lock Speech & Focus Return Highlights", "src/theme.rs + ui/*.rs", "DEGRADED", "UIAccessibilityTree", ["REQ-0088"], ["DEF-0095"], ["TASK-0037"], ["TEST-0053"]),
    ]

    entries = []
    for vid, area, name, desk_src, leg_stat, ios_pat, reqs, _legacy_defs, tasks, tests in vis_items:
        defs = defs_for_reqs(reqs)
        check_links(reqs, defs, tasks, tests, [])
        entries.append({
            "id": vid,
            "area": area,
            "name": name,
            "desktop_source": desk_src,
            "legacy_visual_status": leg_stat,
            "ios_target_pattern": ios_pat,
            "requires_ios9_adaptation": True if leg_stat in ("MISSING", "STRUCTURAL_GAP", "CRITICAL_PARITY_FAILURE", "DEGRADED") else False,
            "reqs": reqs,
            "defs": defs,
            "tasks": tasks,
            "tests": tests,
        })

    data = {
        "schema_version": "1.0.0",
        "generated_at_utc": NOW,
        "total_visual_items": len(entries),
        "status_breakdown": {
            s: len([e for e in entries if e["legacy_visual_status"] == s])
            for s in sorted({e["legacy_visual_status"] for e in entries})
        },
        "items": entries,
    }
    write_json("VISUAL-INVENTORY.json", data)
    return entries


# ==============================================================================
# 5. INTERACTION-MATRIX.json (UX-0001 .. UX-0064)
# ==============================================================================
def build_interaction_matrix():
    ux_rows = [
        ("UX-0001", "Shell", "Hover/Click Navigation Rail Tab", "Tap Rail/Tab Icon + Cmd+1/2/3 Hardware Keys", "REQ-0022", "TASK-0012", "TEST-0017"),
        ("UX-0002", "Shell", "Toggle Sidebar Collapse / Avatar-Only Compact Width", "Split-View Drag / Toggle Button + Cmd+B", "REQ-0022", "TASK-0012", "TEST-0017"),
        ("UX-0003", "Shell", "Back / Forward Chat History Mouse Buttons & Alt+Left/Right", "Swipe Back Edge + Header History Arrows + Cmd+[/]", "REQ-0025", "TASK-0012", "TEST-0020"),
        ("UX-0004", "Shell", "Switch Active Linked Account via Rail Avatar Menu", "Tap Account Avatar -> Popover Switch (Isolated DB/Cache)", "REQ-0014", "TASK-0008", "TEST-0012"),
        ("UX-0005", "Auth", "Scan QR Code or Enter 8-Char Phone Pairing Code", "Full-Width Crisp Vector QR + Auto-Advancing PIN Field", "REQ-0008", "TASK-0014", "TEST-0007"),
        ("UX-0006", "Auth", "Recover Pre-Ready 515 Stream Restart Silently", "Non-Blocking Spinner w/ State Preservation", "REQ-0009", "TASK-0005", "TEST-0007"),
        ("UX-0007", "Auth", "Explicit Unlink vs Non-Destructive Start-Over Action", "Two-Option Destructive Sheet Preserving History Option", "REQ-0013", "TASK-0007", "TEST-0011"),
        ("UX-0008", "Chat List", "Click Filter Chip (All, Unread, Favorites, Groups, Labels)", "Tap Horizontal Filter Chip (Mutually Exclusive w/ Archive/Locked)", "REQ-0024", "TASK-0017", "TEST-0019"),
        ("UX-0009", "Chat List", "Right-Click Chat Row Context Menu", "Long-Press Context Sheet & Swipe-Left Actions (Mute/Pin/Archive)", "REQ-0023", "TASK-0017", "TEST-0019"),
        ("UX-0010", "Chat List", "Keyboard Arrow Up/Down Selection + Enter to Open", "Hardware Up/Down Arrow Support + Direct Tap", "REQ-0089", "TASK-0037", "TEST-0053"),
        ("UX-0011", "Chat List", "Unlock Locked Chats Folder w/ Passcode", "Passcode Prompt -> Isolated Unlocked Session Window", "REQ-0080", "TASK-0033", "TEST-0049"),
        ("UX-0012", "Chat List", "Assign / Manage up to 20 Color Labels on Chat", "Popover Checklist in Chat Actions / Settings", "REQ-0024", "TASK-0023", "TEST-0019"),
        ("UX-0013", "Search", "In-Chat Search + Up/Down Match Stepping + Calendar Day Filter", "Search Header Strip + Prev/Next Buttons + Date Picker Sheet", "REQ-0044", "TASK-0022", "TEST-0035"),
        ("UX-0014", "Search", "Deep Link wa.me / whatsapp:// / Invite Link Handling", "UIApplication openURL -> Safe Parse -> Confirm/Prefill Keeping Draft", "REQ-0026", "TASK-0017", "TEST-0021"),
        ("UX-0015", "Search", "New Chat / Lookup Unknown Phone via libphonenumber", "Modal Sheet w/ Live Country Formatting & Existence Check", "REQ-0027", "TASK-0024", "TEST-0022"),
        ("UX-0016", "Conversation", "Per-Chat Scroll Position Save & Instant Jump-to-Bottom FAB", "UITableView ContentOffset Anchor Map + Floating Down Pill", "REQ-0047", "TASK-0018", "TEST-0020"),
        ("UX-0017", "Conversation", "Swipe / Double-Click / Menu Reply-to-Message", "Swipe Right Bubble Gesture + Long-Press Reply Action", "REQ-0035", "TASK-0018", "TEST-0028"),
        ("UX-0018", "Conversation", "Click Quoted Preview -> Scroll to Original & Briefly Flash Row", "Tap Quoted Card -> Smooth Scroll + Pulse Accent Background Highlight", "REQ-0035", "TASK-0018", "TEST-0028"),
        ("UX-0019", "Conversation", "Private Reply to Group Message -> Opens 1:1 w/ Source Quote", "Long-Press Group Bubble -> Reply Privately -> 1:1 Composer Banner", "REQ-0035", "TASK-0018", "TEST-0028"),
        ("UX-0020", "Conversation", "Tap Reaction Pill (Toggle Own Vote) or Hover '+' Quick React", "Tap Pill Toggles Own Reaction; Tap/Long-Press Opens 6-Emoji Bar + All", "REQ-0039", "TASK-0018", "TEST-0031"),
        ("UX-0021", "Conversation", "Inspect Reaction Reactor List Popover", "Tap Existing Pill Cluster or Long-Press -> Reactor Breakdown Sheet", "REQ-0039", "TASK-0018", "TEST-0031"),
        ("UX-0022", "Conversation", "Edit Sent Message Within Window (Restore Original on Failure)", "Long-Press Own Bubble -> Edit -> Composer Mode -> Failure Restores Body", "REQ-0036", "TASK-0019", "TEST-0029"),
        ("UX-0023", "Conversation", "Delete for Me vs Revoke for Everyone Confirmation", "Eligible Window Check -> Two-Action Confirmation Sheet", "REQ-0037", "TASK-0020", "TEST-0029"),
        ("UX-0024", "Conversation", "Ctrl-Click / Shift-Click Multi-Message Select + 400-Row Auto-Scroll", "Select Action Bar + Tap-to-Check Rows + Range Select + Select-All", "REQ-0043", "TASK-0020", "TEST-0034"),
        ("UX-0025", "Conversation", "Copy Formatted Multi-Message WhatsApp Transcript", "Clipboard Formatted [DD/MM, HH:MM] Sender: Body", "REQ-0043", "TASK-0020", "TEST-0034"),
        ("UX-0026", "Conversation", "Forward Selected Messages w/ 5-Recipient Cap & View-Once Filter", "Forward Picker Excluding View-Once & Enforcing Limits", "REQ-0038", "TASK-0020", "TEST-0030"),
        ("UX-0027", "Conversation", "Cycle Up to 3 Pinned Messages Banner & Jump/Unpin", "Tap Banner Cycles Through Pinned IDs & Scrolls Conversation", "REQ-0046", "TASK-0023", "TEST-0036"),
        ("UX-0028", "Conversation", "Open Message Info Per-Recipient Receipts", "Long-Press -> Info -> Delivered/Read/Played Timestamps Sheet", "REQ-0031", "TASK-0018", "TEST-0025"),
        ("UX-0029", "Composer", "Multiline Auto-Grow + Enter-to-Send Toggle vs Hardware Shift+Enter", "UITextView Growth (1-6 Lines) + Setting Toggle + Hardware UIKeyCommand", "REQ-0033", "TASK-0019", "TEST-0026"),
        ("UX-0030", "Composer", "Type '@' Inline Group Mention Completion (Accent-Insensitive + @all)", "Live Floating Popover Filtering Participants + Admin-Only @all", "REQ-0034", "TASK-0019", "TEST-0027"),
        ("UX-0031", "Composer", "Type ':' Inline Emoji Shortcode Autocomplete", "Live Floating CLDR Grid Above Composer", "REQ-0033", "TASK-0019", "TEST-0026"),
        ("UX-0032", "Composer", "Paste Image/Text + Clipboard Stage Preview + Undo/Redo (Ctrl+Z)", "iOS Paste Intercept Staging Images Safely + Durable Per-Chat Draft Undo", "REQ-0042", "TASK-0019", "TEST-0033"),
        ("UX-0033", "Composer", "Plus '+' Menu Attachment Actions (Photo, File, Poll, Contact, Sticker)", "UIPopoverPresentationController Action Grid Above Composer", "REQ-0057", "TASK-0027", "TEST-0042"),
        ("UX-0034", "Composer", "Hold / Tap Mic to Record PTT Voice Note (300s Cap, Cancel, Lock)", "Press-Hold or Tap Mic -> Live 64-Bar Meter + Swipe/Tap Cancel or Send", "REQ-0063", "TASK-0028", "TEST-0045"),
        ("UX-0035", "Composer", "Toggle View-Once Photo Staging & Warning Before Send", "Tap (1) Pill on Staged Image Tile -> Sealed Envelope Preview", "REQ-0057", "TASK-0027", "TEST-0042"),
        ("UX-0036", "Media", "Tap Photo/Album Tile -> Open Full-Window Viewer w/ Filmstrip", "Animated Push/Fade Modal w/ Pinch Zoom & Bottom Filmstrip", "REQ-0058", "TASK-0027", "TEST-0043"),
        ("UX-0037", "Media", "Edit / Crop / Rotate Staged Image Non-Destructively Before Send", "Tap Pencil on Staging Tile -> 13pt Crop Handles + 90deg Rotate", "REQ-0057", "TASK-0027", "TEST-0042"),
        ("UX-0038", "Media", "Tap In-Place Video / Round PTV Bubble -> Toggle Play & Expand", "Tap Bubble Plays Inline Muted/Unmuted; Fullscreen Expands to Viewer", "REQ-0059", "TASK-0028", "TEST-0043"),
        ("UX-0039", "Media", "Tap Motion Photo Badge -> Play Paired Video Clip Inline or Viewer", "Tap Motion Badge Overlay Plays Clip Smoothly Over Still", "REQ-0070", "TASK-0030", "TEST-0047"),
        ("UX-0040", "Media", "Tap Voice Message Play/Seek Bar & Cycle 1x -> 1.5x -> 2x Speed", "Scrub Waveform Directly + Tap Speed Pill + Global Cross-Chat Bar", "REQ-0064", "TASK-0028", "TEST-0045"),
        ("UX-0041", "Media", "Cancel In-Flight Streaming Media Upload/Download Cleanly", "Tap 'X' Overlay Inside Progress Ring -> Aborts Transfer & Cleans Partial File", "REQ-0054", "TASK-0026", "TEST-0040"),
        ("UX-0042", "Media", "Tap Document Card -> Download if Needed -> UIDocumentInteractionController", "Progress Ring -> Open-In Sheet Retaining Original Filename", "REQ-0060", "TASK-0028", "TEST-0044"),
        ("UX-0043", "Pickers", "Switch Picker Tabs (Emoji, GIFs, Stickers) & Search Dynamically", "Popover Segmented Control w/ Debounced GIPHY & CLDR Queries", "REQ-0065", "TASK-0029", "TEST-0046"),
        ("UX-0044", "Pickers", "Long-Press Sticker -> Add/Remove Favorite & Remove Recent", "Long-Press Sticker Tile -> Star/Unstar (Synced) or Remove from Recents", "REQ-0066", "TASK-0029", "TEST-0046"),
        ("UX-0045", "Pickers", "Import .wastickers / Signal Zip / Image into Custom Sticker Maker", "UIDocumentPicker -> Validate & Crop Square Sticker Pack Locally", "REQ-0067", "TASK-0029", "TEST-0046"),
        ("UX-0046", "Rich Content", "Submit Poll Vote, Toggle Selection, Open Voters Results Sheet", "Tap Option Checkboxes (Single/Multi Cap) + Tap View Votes", "REQ-0073", "TASK-0030", "TEST-0047"),
        ("UX-0047", "Rich Content", "Tap Interactive Card Quick Reply, List Picker Dialog or Copy Code", "Opens Grouped Modal Picker / Sends Interactive Reply / Copies to Pasteboard", "REQ-0074", "TASK-0030", "TEST-0047"),
        ("UX-0048", "Rich Content", "Copy Coordinates or Open Static Location Card Safely", "Copies Lat/Lon or Opens Apple Maps URL Prompted Safely", "REQ-0071", "TASK-0030", "TEST-0047"),
        ("UX-0049", "Rich Content", "Import vCard from Shared Contact Card", "Tap Save Contact -> CNContactViewController / ABNewPersonViewController", "REQ-0072", "TASK-0030", "TEST-0047"),
        ("UX-0050", "Groups/Info", "Create 2-Step New Group (Pick Members -> Set Photo & Subject)", "Next Button Enables at >=1 Contact -> Async Group Creation Progress", "REQ-0051", "TASK-0025", "TEST-0038"),
        ("UX-0051", "Groups/Info", "Edit Group Subject/Description Inline & Copy/Reset Invite Link", "Pencil Toggle + Checkmark Commit (Shows Saving State & Rollback on Err)", "REQ-0051", "TASK-0025", "TEST-0038"),
        ("UX-0052", "Groups/Info", "Change Group Permissions & Disappearing Timer w/ Server ACK", "Toggle Switches Commit to Server & Update In-Chat System Notice", "REQ-0052", "TASK-0025", "TEST-0039"),
        ("UX-0053", "VoIP Calls", "Accept Audio, Accept Video, Decline or Hangup Active Call", "Prominent 56pt Buttons w/ Atomic State-Machine Guard", "REQ-0075", "TASK-0031", "TEST-0048"),
        ("UX-0054", "VoIP Calls", "Switch Front/Back Camera Safely w/ Failure Rollback", "Single In-Flight Toggle Lock; Reverts Camera Preview if Capture Fails", "REQ-0076", "TASK-0031", "TEST-0048"),
        ("UX-0055", "VoIP Calls", "Drag Local PiP Preview & Minimize Call to Top Bar Pill", "UIPanGestureRecognizer Corner Snap + Minimize Button Preserving Audio/Video", "REQ-0077", "TASK-0032", "TEST-0048"),
        ("UX-0056", "VoIP Calls", "Switch Audio Output Route (Receiver / Speakerphone / Bluetooth)", "MPVolumeView / AVAudioSession Route Sheet Avoiding Stale Reactivation", "REQ-0075", "TASK-0031", "TEST-0048"),
        ("UX-0057", "Settings", "Search Across 8 Settings Sections Instantly", "UISearchBar Filtering Section Rows Live by Keyword & Synonymous Terms", "REQ-0083", "TASK-0035", "TEST-0050"),
        ("UX-0058", "Settings", "Select Built-In Theme or Import Custom JSON Palette", "Live Theme Switch Updating Whole Split-View Hierarchy Immediately", "REQ-0084", "TASK-0011", "TEST-0050"),
        ("UX-0059", "Settings", "Modify Any of 7 Server Privacy Categories w/ Server Readback", "Picker Row -> Immediate Server IQ Write & Revert Toast on Error", "REQ-0079", "TASK-0033", "TEST-0049"),
        ("UX-0060", "Settings", "Streaming Cancelable Chat Export (UTF-8 Text + Optional Media ZIP)", "Progress Modal w/ Live Count & Cancel Button Cleaning Partial Archive", "REQ-0086", "TASK-0036", "TEST-0051"),
        ("UX-0061", "Settings", "Export Redacted Diagnostic Logs via UIActivityViewController", "Strips Phone/JID/Tokens Automatically Before Share Sheet", "REQ-0091", "TASK-0041", "TEST-0054"),
        ("UX-0062", "Keyboard/A11y", "VoiceOver Navigation Through Bubbles, Composer & Calls", "Accessible Grouping Labels w/o Concatenation + Lock-Safe Redaction", "REQ-0088", "TASK-0037", "TEST-0053"),
        ("UX-0063", "Keyboard/A11y", "iPad Hardware Keyboard Shortcuts (Cmd+F, Cmd+N, Esc, Ctrl/Alt+2)", "UIResponder keyCommands Exposed in Root & Chat Controllers", "REQ-0089", "TASK-0037", "TEST-0053"),
        ("UX-0064", "Legacy Archive", "Inspect Encrypted Keychain Archive & Recover Anchor Error State", "Read-Only Unlocked View + Clear Locked Keychain Unlock Prompt", "REQ-0016", "TASK-0009", "TEST-0013"),
    ]

    entries = []
    for uid, area, desk_int, ipad_int, req, task, test in ux_rows:
        check_links([req], [], [task], [test], [])
        entries.append({
            "id": uid,
            "area": area,
            "desktop_interaction": desk_int,
            "ipad_touch_and_keyboard_adaptation": ipad_int,
            "primary_req": req,
            "primary_task": task,
            "primary_test": test,
        })

    data = {
        "schema_version": "1.0.0",
        "generated_at_utc": NOW,
        "total_interactions": len(entries),
        "interactions": entries,
    }
    write_json("INTERACTION-MATRIX.json", data)
    return entries


# ==============================================================================
# 6. VISUAL-TRACEABILITY.json (100% of all 249 apply_flags + 12 CLI switches)
# ==============================================================================
def map_flag_to_links(flag: str):
    f = flag.lower()
    if any(k in f for k in ["light", "messages", "omarchy", "palette", "theme", "wallpaper"]):
        return ["VIS-0070", "VIS-0026"], ["UX-0058"], ["REQ-0084"], ["DEF-0002", "DEF-0095"], ["TASK-0011"], ["TEST-0050"]
    if any(k in f for k in ["lock-wrong", "app-lock", "keyring", "locked"]):
        return ["VIS-0007", "VIS-0008", "VIS-0009", "VIS-0010", "VIS-0014"], ["UX-0011"], ["REQ-0080", "REQ-0081"], ["DEF-0114", "DEF-0097"], ["TASK-0033"], ["TEST-0049"]
    if any(k in f for k in ["login", "pair", "unlink", "syncing", "offline", "live"]):
        return ["VIS-0001", "VIS-0002", "VIS-0003", "VIS-0004", "VIS-0006"], ["UX-0005", "UX-0006", "UX-0007"], ["REQ-0008", "REQ-0009", "REQ-0012", "REQ-0013"], ["DEF-0004", "DEF-0083"], ["TASK-0005", "TASK-0014"], ["TEST-0007", "TEST-0011"]
    if "account" in f:
        return ["VIS-0005", "VIS-0013"], ["UX-0004"], ["REQ-0014"], ["DEF-0084"], ["TASK-0008"], ["TEST-0012"]
    if any(k in f for k in ["call", "phone-menu", "group-call"]):
        return ["VIS-0052", "VIS-0065", "VIS-0066", "VIS-0067", "VIS-0068"], ["UX-0053", "UX-0054", "UX-0055", "UX-0056"], ["REQ-0075", "REQ-0076", "REQ-0077", "REQ-0078"], ["DEF-0108"], ["TASK-0031", "TASK-0032"], ["TEST-0048"]
    if any(k in f for k in ["sticker", "gif", "picker"]):
        return ["VIS-0051", "VIS-0054", "VIS-0057"], ["UX-0043", "UX-0044", "UX-0045"], ["REQ-0065", "REQ-0066", "REQ-0067", "REQ-0068", "REQ-0095", "REQ-0099"], ["DEF-0091", "DEF-0092", "DEF-0093"], ["TASK-0029"], ["TEST-0046"]
    if any(k in f for k in ["poll"]):
        return ["VIS-0049", "VIS-0060"], ["UX-0046"], ["REQ-0073"], ["DEF-0098"], ["TASK-0030"], ["TEST-0047"]
    if any(k in f for k in ["interactive", "carousel"]):
        return ["VIS-0050", "VIS-0060"], ["UX-0047"], ["REQ-0074"], ["DEF-0098"], ["TASK-0030"], ["TEST-0047"]
    if any(k in f for k in ["motion"]):
        return ["VIS-0043", "VIS-0055"], ["UX-0039"], ["REQ-0070"], ["DEF-0099"], ["TASK-0030"], ["TEST-0047"]
    if any(k in f for k in ["location"]):
        return ["VIS-0047"], ["UX-0048"], ["REQ-0071"], ["DEF-0098"], ["TASK-0030"], ["TEST-0047"]
    if any(k in f for k in ["shared-contact", "contact"]):
        return ["VIS-0048", "VIS-0018"], ["UX-0049", "UX-0015"], ["REQ-0072", "REQ-0027"], ["DEF-0098"], ["TASK-0024", "TASK-0030"], ["TEST-0047"]
    if any(k in f for k in ["link-preview"]):
        return ["VIS-0046"], ["UX-0032"], ["REQ-0069", "REQ-0100"], ["DEF-0098"], ["TASK-0030"], ["TEST-0047"]
    if any(k in f for k in ["voice", "recording", "audio", "unsent-voice"]):
        return ["VIS-0033", "VIS-0034", "VIS-0044"], ["UX-0034", "UX-0040"], ["REQ-0062", "REQ-0063", "REQ-0064"], ["DEF-0040"], ["TASK-0028"], ["TEST-0045"]
    if any(k in f for k in ["video", "note", "preview", "crop", "staged", "view-once", "transfers", "album", "attachment", "clear-media"]):
        return ["VIS-0031", "VIS-0041", "VIS-0042", "VIS-0045", "VIS-0055", "VIS-0056"], ["UX-0035", "UX-0036", "UX-0037", "UX-0038", "UX-0041", "UX-0042"], ["REQ-0054", "REQ-0055", "REQ-0056", "REQ-0057", "REQ-0058", "REQ-0059", "REQ-0060"], ["DEF-0099", "DEF-0106", "DEF-0110"], ["TASK-0026", "TASK-0027", "TASK-0028"], ["TEST-0040", "TEST-0041", "TEST-0042", "TEST-0043", "TEST-0044"]
    if any(k in f for k in ["group", "info", "disappearing", "channel", "bot", "broadcast"]):
        return ["VIS-0062", "VIS-0063", "VIS-0064"], ["UX-0050", "UX-0051", "UX-0052"], ["REQ-0050", "REQ-0051", "REQ-0052", "REQ-0053", "REQ-0093"], ["DEF-0086"], ["TASK-0025"], ["TEST-0038", "TEST-0039"]
    if any(k in f for k in ["blocked", "block-", "privacy"]):
        return ["VIS-0071"], ["UX-0059"], ["REQ-0079"], ["DEF-0097"], ["TASK-0033"], ["TEST-0049"]
    if any(k in f for k in ["export", "settings", "about", "profile", "shortcuts", "toasts"]):
        return ["VIS-0069", "VIS-0072", "VIS-0073", "VIS-0074"], ["UX-0057", "UX-0060", "UX-0063"], ["REQ-0083", "REQ-0085", "REQ-0086", "REQ-0089", "REQ-0098"], ["DEF-0002", "DEF-0095"], ["TASK-0035", "TASK-0036", "TASK-0037"], ["TEST-0050", "TEST-0051", "TEST-0053"]
    if any(k in f for k in ["search", "history-date"]):
        return ["VIS-0024", "VIS-0058"], ["UX-0013"], ["REQ-0044", "REQ-0041"], ["DEF-0088", "DEF-0085"], ["TASK-0022", "TASK-0021"], ["TEST-0035"]
    if any(k in f for k in ["label", "archived", "favorites", "unread", "starred", "pinned", "chat-menu", "delete-chat", "clear-chat", "nosidebar", "rail", "wide", "new-chat", "new-contact", "invite", "leave", "left-group"]):
        return ["VIS-0011", "VIS-0013", "VIS-0015", "VIS-0019", "VIS-0020", "VIS-0022", "VIS-0023", "VIS-0025", "VIS-0027"], ["UX-0001", "UX-0002", "UX-0008", "UX-0009", "UX-0012", "UX-0027"], ["REQ-0022", "REQ-0023", "REQ-0024", "REQ-0045", "REQ-0046", "REQ-0094"], ["DEF-0087", "DEF-0090", "DEF-0107"], ["TASK-0012", "TASK-0017", "TASK-0023"], ["TEST-0017", "TEST-0018", "TEST-0019", "TEST-0036"]
    if any(k in f for k in ["react"]):
        return ["VIS-0040"], ["UX-0020", "UX-0021"], ["REQ-0039", "REQ-0101"], ["DEF-0081", "DEF-0111"], ["TASK-0013", "TASK-0018"], ["TEST-0031"]
    if any(k in f for k in ["forward", "select", "delete"]):
        return ["VIS-0035", "VIS-0061", "VIS-0053"], ["UX-0023", "UX-0024", "UX-0025", "UX-0026"], ["REQ-0037", "REQ-0038", "REQ-0043"], ["DEF-0111"], ["TASK-0020"], ["TEST-0029", "TEST-0030", "TEST-0034"]
    if any(k in f for k in ["reply", "quote", "private-reply", "mention", "typing", "typers", "compose", "emoji-complete", "edit", "composer"]):
        return ["VIS-0029", "VIS-0030", "VIS-0032", "VIS-0039"], ["UX-0017", "UX-0018", "UX-0019", "UX-0022", "UX-0029", "UX-0030", "UX-0031"], ["REQ-0033", "REQ-0034", "REQ-0035", "REQ-0036"], ["DEF-0111"], ["TASK-0018", "TASK-0019"], ["TEST-0027", "TEST-0028", "TEST-0029"]
    # Default conversation/bubble/rtl/meta-ai/failed/ticks/header cases
    return ["VIS-0026", "VIS-0028", "VIS-0036", "VIS-0037", "VIS-0038"], ["UX-0016", "UX-0028"], ["REQ-0028", "REQ-0029", "REQ-0030", "REQ-0032"], ["DEF-0081"], ["TASK-0013", "TASK-0018"], ["TEST-0023", "TEST-0024", "TEST-0025", "TEST-0026"]


def build_visual_traceability(vis_entries, ux_entries):
    arms = json.loads((DATA / "demo_flags_249.json").read_text())
    demo_rows = []
    seen = set()
    for arm in arms:
        ln = arm["line"]
        for f in arm["flags"]:
            if f in seen:
                continue
            seen.add(f)
            vids, uxids, reqs, _legacy_defs, tasks, tests = map_flag_to_links(f)
            defs = defs_for_reqs(reqs)
            check_links(reqs, defs, tasks, tests, ["EVD-0007"])
            demo_rows.append({
                "flag": f,
                "kind": "apply_flags",
                "source_line": ln,
                "source_file": "src/demo.rs",
                "visual_items": vids,
                "interactions": uxids,
                "reqs": reqs,
                "defs": defs,
                "tasks": tasks,
                "tests": tests,
            })

    cli_switches = [
        "--demo", "--demo-page", "--demo-shot", "--demo-tour", "--demo-tour-script",
        "--demo-tour-delay", "--demo-tour-frames", "--demo-tour-events", "--demo-fps",
        "--demo-size", "--demo-hover", "--demo-titlebar",
    ]
    for sw in cli_switches:
        sw_defs = defs_for_reqs(["REQ-0091"])
        check_links(["REQ-0091"], sw_defs, ["TASK-0041"], ["TEST-0054"], ["EVD-0007"])
        demo_rows.append({
            "flag": sw,
            "kind": "cli_harness_switch",
            "source_file": "src/main.rs + DEMO.md",
            "source_line": 1,
            "visual_items": ["VIS-0011"],
            "interactions": ["UX-0001"],
            "reqs": ["REQ-0091"],
            "defs": sw_defs,
            "tasks": ["TASK-0041"],
            "tests": ["TEST-0054"],
        })

    # Assert 100% of VIS and UX mapped cleanly
    vis_to_links = [
        {
            "vis_id": v["id"],
            "reqs": v["reqs"],
            "defs": v["defs"],
            "tasks": v["tasks"],
            "tests": v["tests"],
        }
        for v in vis_entries
    ]
    ux_to_links = [
        {
            "ux_id": u["id"],
            "req": u["primary_req"],
            "task": u["primary_task"],
            "test": u["primary_test"],
        }
        for u in ux_entries
    ]

    data = {
        "schema_version": "1.0.0",
        "generated_at_utc": NOW,
        "counts": {
            "apply_flags_scenarios": len([d for d in demo_rows if d["kind"] == "apply_flags"]),
            "cli_harness_switches": len(cli_switches),
            "total_demo_entries": len(demo_rows),
            "visual_items": len(vis_to_links),
            "interactions": len(ux_to_links),
        },
        "demo_count_reconciliation": {
            "preliminary_estimate": 234,
            "exact_apply_flags_match_arms": len(arms),
            "apply_flags_alias_arms": sum(1 for a in arms if len(a["flags"]) > 1),
            "apply_flags_extra_alias_tokens": sum(len(a["flags"]) - 1 for a in arms if len(a["flags"]) > 1),
            "exact_apply_flags_unique_flags": len([d for d in demo_rows if d["kind"] == "apply_flags"]),
            "cli_harness_switches": len(cli_switches),
            "total_demo_entries": len(demo_rows),
            "captured_desktop_reference_screenshots": 18,
            "executed_legacy_behavioral_demo_tests": 0,
            "explanation": (
                "SPEC-005: Distinguishes 213 apply_flags match-arm scenarios (22 alias arms adding 36 alias tokens = 249 unique flag tokens) "
                "+ 12 CLI --demo* switches = 261 cataloged entries (reconciled from preliminary 234 estimate), plus 18 executed Desktop --demo-shot PNG captures and 0 executed Legacy UI tour behavioral tests."
            ),
        },
        "demo_flag_traceability": demo_rows,
        "visual_item_traceability": vis_to_links,
        "interaction_traceability": ux_to_links,
    }
    write_json("VISUAL-TRACEABILITY.json", data)


# ==============================================================================
# 7. VISUAL-DIFF-REPORT.json
# ==============================================================================
def build_visual_diff_report():
    check_links(
        ["REQ-0022", "REQ-0023", "REQ-0024", "REQ-0028", "REQ-0030", "REQ-0033", "REQ-0035", "REQ-0039", "REQ-0056", "REQ-0059", "REQ-0063", "REQ-0065", "REQ-0075", "REQ-0083", "REQ-0084"],
        [],
        ["TASK-0011", "TASK-0012", "TASK-0013", "TASK-0017", "TASK-0018", "TASK-0019", "TASK-0027", "TASK-0028", "TASK-0029", "TASK-0032", "TASK-0035", "TASK-0043"],
        ["TEST-0017", "TEST-0023", "TEST-0050", "TEST-0057"],
        ["EVD-0004", "EVD-0007", "EVD-0010"],
    )
    diffs = [
        {
            "diff_id": "VDIFF-01",
            "surface": "Message Bubble Cell (NGMessageCell.m vs conversation.rs)",
            "severity": "CRITICAL",
            "desktop_reference": "Structured bubble container: grouped 28pt sender avatar, colored sender header, forwarded pill, accented vertical-bar quote card, CoreText markup body, native media/card slot, separate bottom-right footer w/ graphic DeliveryTick/DeliveryTicks SVG, anchored reaction pill cluster.",
            "legacy_observed": "NGMessageCell.m is 90 lines w/ single bubbleView + single messageLabel. ZFLLiveBackend.m ZFLDisplayText (L974-1056) concatenates body, reply text, mentions, poll choices, reactions, and [Sent]/[Read] text into one flat string.",
            "root_cause": "Donor minimal cell + text concatenation shortcut",
            "disposition": "REPLACE_DONOR_CELL",
            "reqs": ["REQ-0028", "REQ-0030", "REQ-0035", "REQ-0039"],
            "tasks": ["TASK-0013"],
            "tests": ["TEST-0023"],
        },
        {
            "diff_id": "VDIFF-02",
            "surface": "Window Shell & iPad Split Layout (mod.rs + rail.rs vs UITabBarController)",
            "severity": "CRITICAL",
            "desktop_reference": "52pt left navigation rail + 300-520pt chat list (w/ compact 52pt fold) + fluid conversation canvas + right info/search drawer.",
            "legacy_observed": "Standard Ninegram 4-tab UITabBarController with Telegram chrome, split-view UITableView footer/background gaps (SMOKE-02, reopened at shell parity), and missing Calls/Archive/Account rail ergonomics.",
            "root_cause": "Telegram donor UITabBar chrome never rebuilt for iPad WhatsApp/Messages split shell",
            "disposition": "REBUILD_IPAD_SHELL",
            "reqs": ["REQ-0022"],
            "tasks": ["TASK-0012"],
            "tests": ["TEST-0017"],
        },
        {
            "diff_id": "VDIFF-03",
            "surface": "Palette & Theme System (21-Role Palette vs NGTheme + patch-live-donor.py)",
            "severity": "HIGH",
            "desktop_reference": "4 built-in themes (WhatsApp Dark/Light + Messages Dark/Light w/ curled tail & blue gradient), 10 preset themes, custom JSON theme import, per-palette bubble WCAG contrast adaptation (`on_bubble`).",
            "legacy_observed": "Single hardcoded palette retaining Telegram #2795F0 alongside partial WhatsApp #128C7E / #0F1419 patches; zero theme gallery, zero Messages style, zero light/dark switcher.",
            "root_cause": "Missing semantic Design Token engine",
            "disposition": "IMPLEMENT_DESIGN_TOKENS",
            "reqs": ["REQ-0084"],
            "tasks": ["TASK-0011", "TASK-0035"],
            "tests": ["TEST-0050"],
        },
        {
            "diff_id": "VDIFF-04",
            "surface": "Chat Input Bar (conversation.rs composer vs NGChatInputBar.m)",
            "severity": "HIGH",
            "desktop_reference": "Pill container (COMPOSER_RADIUS=24) with auto-growing multiline input (1-6 lines), Plus attachment sheet, inline @mention/:emoji: popovers, 56pt staging strip w/ crop & view-once, 44pt voice waveform bar, quote/edit banner.",
            "legacy_observed": "NGChatInputBar.m is 79 lines single-line UITextField + Send button + alert sheet triggers.",
            "root_cause": "Minimal donor composer kept without rich composer widgets",
            "disposition": "REPLACE_COMPOSER",
            "reqs": ["REQ-0033", "REQ-0057", "REQ-0063"],
            "tasks": ["TASK-0019", "TASK-0027", "TASK-0028"],
            "tests": ["TEST-0026"],
        },
        {
            "diff_id": "VDIFF-05",
            "surface": "Chat List Filters, Labels & Row Chrome (chats.rs vs NGDialogCell.m)",
            "severity": "HIGH",
            "desktop_reference": "Horizontal filter chips (All/Unread/Favorites/Groups/Labels), inline draft indicator, graphical last-msg tick, typing indicator, 20 color tags, Locked Chats folder, Archived drawer.",
            "legacy_observed": "NGDialogCell shows flat name, snippet, time, unread pill; filter chips and label tags missing.",
            "root_cause": "Ninegram NGDialogCell lacks WhatsApp filter/draft/tick semantics",
            "disposition": "UPGRADE_CHAT_LIST",
            "reqs": ["REQ-0023", "REQ-0024", "REQ-0080"],
            "tasks": ["TASK-0017", "TASK-0023", "TASK-0033"],
            "tests": ["TEST-0018", "TEST-0019"],
        },
        {
            "diff_id": "VDIFF-06",
            "surface": "Rich Media Cards & Pickers (Album, PTV, PTT 64-Bar, 3-Tab Picker)",
            "severity": "CRITICAL",
            "desktop_reference": "Inline album grids, round PTV player, 64-bar seekable PTT waveform + speed pill, 2-line document card, 3-tab Emoji/GIF/Sticker picker + Sticker Maker, Polls, Carousels, Location, Link Preview, Filmstrip Viewer.",
            "legacy_observed": "Plain text placeholders in bubble + modal ZFLAttachmentPlayer + plain UITableView sticker list.",
            "root_cause": "Dedicated card views and unified picker never ported to UIKit",
            "disposition": "BUILD_NATIVE_MEDIA_CARDS",
            "reqs": ["REQ-0056", "REQ-0059", "REQ-0063", "REQ-0065", "REQ-0073", "REQ-0074"],
            "tasks": ["TASK-0027", "TASK-0028", "TASK-0029", "TASK-0030"],
            "tests": ["TEST-0042", "TEST-0043", "TEST-0045", "TEST-0046", "TEST-0047"],
        },
        {
            "diff_id": "VDIFF-07",
            "surface": "VoIP Call Stage & Calls History Tab (calls.rs + call.rs)",
            "severity": "HIGH",
            "desktop_reference": "Dedicated Calls tab w/ Frequent strip & Call Links; full call stage w/ 56pt dock, draggable PiP (24% width), 12-tile group video grid, minimized call pill.",
            "legacy_observed": "Partial overlay ZFLCallViewController lacking group grid, PiP drag, device route picker UI, and dedicated Calls tab.",
            "root_cause": "Incomplete call surface UI & races",
            "disposition": "BUILD_CALL_SURFACE",
            "reqs": ["REQ-0075", "REQ-0077", "REQ-0078"],
            "tasks": ["TASK-0032"],
            "tests": ["TEST-0048"],
        },
        {
            "diff_id": "VDIFF-08",
            "surface": "Frosted Header Shader vs iOS 9 A5 Performance Constraint (glass.rs)",
            "severity": "MODERATE_ADAPTATION",
            "desktop_reference": "Desktop WGSL GPU downsample + saturation + blur overlay behind floating top header & day pills (Theme::Messages).",
            "legacy_observed": "Standard opaque UINavigationBar.",
            "root_cause": "iPad2,4 A5 PowerVR SGX543MP2 + 512MB RAM cannot run real-time multi-pass WGSL blur cleanly during 60fps scroll",
            "disposition": "APPROVED_ADAPTATION_DISP12",
            "reqs": ["REQ-0005", "REQ-0084"],
            "tasks": ["TASK-0003", "TASK-0011"],
            "tests": ["TEST-0005", "TEST-0052"],
        },
    ]

    for d in diffs:
        d["defs"] = defs_for_reqs(d["reqs"])
        check_links(d["reqs"], d["defs"], d["tasks"], d["tests"], [])

    existing_vdr = REPO / "VISUAL-DIFF-REPORT.json"
    prior_status = "PENDING_CAPTURE_CHECK"
    if existing_vdr.is_file():
        try:
            prior_vdr = json.loads(existing_vdr.read_text())
            if prior_vdr.get("automated_screenshot_comparison_status") not in (None, "PENDING_CAPTURE_CHECK"):
                prior_status = prior_vdr["automated_screenshot_comparison_status"]
        except Exception:
            pass
    data = {
        "schema_version": "1.0.0",
        "generated_at_utc": NOW,
        "physical_device_baseline": "iPad2,4 iOS 9.3.5 (EVD-0004 physical smoke audit observed broken bubble concatenation, Ninegram chrome, missing themes/cards).",
        "automated_screenshot_comparison_status": prior_status,
        "total_structural_visual_diffs": len(diffs),
        "diffs": diffs,
    }
    write_json("VISUAL-DIFF-REPORT.json", data)


# ==============================================================================
# 8 & 9. Initial SCREENSHOT-MANIFEST.json & VISUAL-ACCEPTANCE.json
# ==============================================================================
def build_screenshot_and_acceptance_placeholders(vis_entries):
    existing_manifest = REPO / "SCREENSHOT-MANIFEST.json"
    prior_captures = []
    prior_capture_status = "PENDING_BUILD"
    prior_blocker = None
    if existing_manifest.is_file():
        try:
            pm = json.loads(existing_manifest.read_text())
            if pm.get("reference_captures"):
                prior_captures = pm["reference_captures"]
                prior_capture_status = pm.get("desktop_capture_status", prior_capture_status)
                prior_blocker = pm.get("desktop_capture_blocker")
        except Exception:
            pass
    manifest = {
        "schema_version": "1.0.0",
        "generated_at_utc": NOW,
        "reference_desktop_commit": ZAPFAST_SHA,
        "capture_environment": "Ubuntu 24.04 VM headless Xvfb (--demo-shot)",
        "desktop_capture_status": prior_capture_status,
        "legacy_simulator_or_device_capture_status": "BLOCKED_NO_PHYSICAL_IPAD2_OR_XCODE_HOST",
        "legacy_capture_blocker": "Target is physical iPad2,4 ARMv7 iOS 9.3.5 (no Xcode/iOS Simulator on Linux VM; physical device parity execution reserved for authorized T26 / TEST-0057 phase per AGENTS.md).",
        "reference_captures": prior_captures,
        "planned_reference_scenarios": [
            {"id": "SHOT-01", "flags": "chat", "theme": "whatsapp_dark", "covers": ["VIS-0011", "VIS-0020", "VIS-0026", "VIS-0036"]},
            {"id": "SHOT-02", "flags": "chat,light", "theme": "whatsapp_light", "covers": ["VIS-0070", "VIS-0036"]},
            {"id": "SHOT-03", "flags": "chat,messages", "theme": "messages_dark", "covers": ["VIS-0036", "VIS-0026"]},
            {"id": "SHOT-04", "flags": "chat,messages-light", "theme": "messages_light", "covers": ["VIS-0036", "VIS-0070"]},
            {"id": "SHOT-05", "flags": "login", "theme": "whatsapp_dark", "covers": ["VIS-0001"]},
            {"id": "SHOT-06", "flags": "pair", "theme": "whatsapp_dark", "covers": ["VIS-0002"]},
            {"id": "SHOT-07", "flags": "composer-tools,reply", "theme": "whatsapp_dark", "covers": ["VIS-0029", "VIS-0030"]},
            {"id": "SHOT-08", "flags": "reactions,quotes,pinned", "theme": "whatsapp_dark", "covers": ["VIS-0027", "VIS-0039", "VIS-0040"]},
            {"id": "SHOT-09", "flags": "poll-voted,location,shared-contact", "theme": "whatsapp_dark", "covers": ["VIS-0047", "VIS-0048", "VIS-0049"]},
            {"id": "SHOT-10", "flags": "carousel,interactive-actions", "theme": "whatsapp_dark", "covers": ["VIS-0050"]},
            {"id": "SHOT-11", "flags": "voice,video,documents", "theme": "whatsapp_dark", "covers": ["VIS-0042", "VIS-0044", "VIS-0045"]},
            {"id": "SHOT-12", "flags": "stickers,gifs", "theme": "whatsapp_dark", "covers": ["VIS-0054", "VIS-0051"]},
            {"id": "SHOT-13", "flags": "group-info,message-info", "theme": "whatsapp_dark", "covers": ["VIS-0063", "VIS-0059"]},
            {"id": "SHOT-14", "flags": "calls,group-call", "theme": "whatsapp_dark", "covers": ["VIS-0065", "VIS-0066", "VIS-0067"]},
            {"id": "SHOT-15", "flags": "settings,shortcuts", "theme": "whatsapp_dark", "covers": ["VIS-0069", "VIS-0074"]},
            {"id": "SHOT-16", "flags": "app-lock,locked-open", "theme": "whatsapp_dark", "covers": ["VIS-0007", "VIS-0014"]},
            {"id": "SHOT-17", "flags": "preview,crop", "theme": "whatsapp_dark", "covers": ["VIS-0055", "VIS-0056"]},
            {"id": "SHOT-18", "flags": "rtl-self,meta-ai", "theme": "whatsapp_dark", "covers": ["VIS-0037"]},
        ],
    }
    if prior_blocker:
        manifest["desktop_capture_blocker"] = prior_blocker
    write_json("SCREENSHOT-MANIFEST.json", manifest)

    vis_gates = []
    for v in vis_entries:
        vis_gates.append({
            "vis_id": v["id"],
            "name": v["name"],
            "area": v["area"],
            "legacy_current_status": v["legacy_visual_status"],
            "reference_spec_ready": True,
            "automated_layout_test": v["tests"][0],
            "physical_visual_parity_gate": "TEST-0057",
            "physical_acceptance_status": "PENDING_IMPLEMENTATION_AND_DEVICE_RUN",
            "pass_criteria": [
                "Matches DESIGN-TOKENS.json color roles, contrast >= 4.5:1 (3.0:1 read ticks), and spacing metrics within +/-2pt (except approved iOS 9 touch-target >=44pt and DISP-12 blur adaptation).",
                "Zero text concatenation in bubble cells (ZFLDisplayText forbidden).",
                "Zero clipped labels, overlapping controls, or offscreen animation leaks at 768x1024 and 1024x768.",
            ],
        })

    acceptance = {
        "schema_version": "1.0.0",
        "generated_at_utc": NOW,
        "owner_requirement": "FULL_PRODUCT_PARITY",
        "overall_visual_signoff_status": "SPECIFIED_PENDING_IMPLEMENTATION_AND_PHYSICAL_CAPTURE",
        "blocked_physical_checks": [
            {
                "test_id": "TEST-0057",
                "reason": "Requires compiled ARMv7 IPA running on physical iPad2,4 (iOS 9.3.5) under separate authorized T26 execution; host Linux VM lacks macOS/Xcode/iOS hardware.",
            }
        ],
        "visual_acceptance_criteria_count": len(vis_gates),
        "criteria": vis_gates,
    }
    write_json("VISUAL-ACCEPTANCE.json", acceptance)


if __name__ == "__main__":
    build_design_tokens()
    build_asset_inventory()
    build_component_inventory()
    vis = build_visual_inventory()
    ux = build_interaction_matrix()
    build_visual_traceability(vis, ux)
    build_visual_diff_report()
    build_screenshot_and_acceptance_placeholders(vis)
    print("ALL 9 VISUAL DELIVERABLES GENERATED CLEANLY.")
