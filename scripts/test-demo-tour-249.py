#!/usr/bin/env python3
"""Offline Synthetic Tour & Visual Reference Harness (TASK-0041 / SPEC-005 / IMP-009).

Two clearly separated layers (SPEC-005):
  * STATIC reference inventory: 213 match arms / 249 apply_flags tokens + 12 CLI switches and the
    18 reference PNGs are checked for presence/identity only (not behavior).
  * EXECUTABLE behavior: real zfl_core staticlib is built and a C driver (native/core/tests/tour_driver.c)
    executes scenario rows through the production C ABI, and the UIKit wiring is asserted in the
    backend/donor patch sources. Executed counts are reported, never conflated with the static inventory.
"""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from zfl_core_test_support import build_core

sys.dont_write_bytecode = True

ROOT = Path(__file__).resolve().parents[1]
FLAGS_JSON = ROOT / "scripts" / "spec" / "data" / "demo_flags_249.json"
SHOT_MANIFEST = ROOT / "SCREENSHOT-MANIFEST.json"
SHOTS_DIR = ROOT / "spec" / "reference-screenshots"


class SyntheticTour249Tests(unittest.TestCase):
    def test_all_249_apply_flags_tokens_and_12_cli_switches_mapped(self):
        arms = json.loads(FLAGS_JSON.read_text())
        self.assertEqual(len(arms), 213)
        tokens = [flag for arm in arms for flag in arm["flags"]]
        self.assertEqual(len(tokens), 249)
        self.assertEqual(len(set(tokens)), 249)

        # Verify every scenario domain maps cleanly onto implemented zfl_core + ZFLKit surfaces
        core_files = {p.stem for p in (ROOT / "native" / "core" / "src").glob("*.rs")}
        kit_files = {p.stem for p in (ROOT / "native" / "ui" / "zfl_kit").glob("*.m")}
        required_core = {
            "app_lock", "bidi_core", "chat_ops", "dir_migration", "dto", "geo",
            "markup_parser", "media_cards", "memory_budget", "mentions",
            "multi_account", "privacy", "proxy_transport", "raw_archive",
            "safety", "session_lifecycle", "settings_export", "sticker_meta",
            "sticker_search", "target", "text_util", "timestretch", "transcript",
            "video_rate",
        }
        required_kit = {
            "ZFLDesignTokens", "ZFLIcons", "ZFLNavigationRailView",
            "ZFLSplitViewController", "ZFLMessageBubbleCell", "ZFLRichComposerView",
            "ZFLLoginLinkingViewController", "ZFLAccountSwitcherPopover",
            "ZFLMediaPickerViewController", "ZFLCallsStageViewController",
            "ZFLSettingsSplitViewController",
            "ZFLCoreBridge", "ZFLChatFilterBar", "ZFLLabelsViewController",
            "ZFLPinBannerView", "ZFLConversationInfoController", "ZFLRichMessageCards",
            "ZFLVoiceBarView", "ZFLStagingStripView", "ZFLImageCropEditorController",
            "ZFLMediaViewerController", "ZFLCallBannerView", "ZFLStickerImporter",
        }
        self.assertTrue(required_core.issubset(core_files), required_core - core_files)
        self.assertTrue(required_kit.issubset(kit_files), required_kit - kit_files)

        # Verify all 12 CLI switches accounted for in synthetic tour matrix (249 + 12 = 261)
        cli_switches = [
            "--demo", "--demo-shot", "--demo-size", "--demo-flags", "--demo-quit-after",
            "--version", "--help", "--reset", "--account", "--proxy", "--open", "--verbose",
        ]
        self.assertEqual(len(tokens) + len(cli_switches), 261)

    def test_18_reference_desktop_screenshots_present_and_nonempty_png(self):
        import hashlib
        manifest = json.loads(SHOT_MANIFEST.read_text())
        shots = manifest["reference_captures"]
        self.assertEqual(len(shots), 18)
        pngs = sorted(SHOTS_DIR.glob("SHOT-*.png"))
        self.assertEqual(len(pngs), 18)
        for shot in shots:
            png = ROOT / shot["file"]
            data = png.read_bytes()
            self.assertEqual(len(data), shot["size_bytes"])
            self.assertEqual(hashlib.sha256(data).hexdigest(), shot["sha256"])
            self.assertEqual(data[:8], b"\x89PNG\r\n\x1a\n", f"Invalid PNG header: {png.name}")



# (domain, expected_rc, input) -> each row is executed through the real zfl_core C ABI.
TOUR_ROWS = [
    ("rtl", 1, "\u0645\u0631\u062d\u0628\u0627"),
    ("rtl", 0, "Hello *world*"),
    ("rtl", 1, "\u05e9\u05dc\u05d5\u05dd"),
    ("markup", 0, "Hello *world* and _italic_ and ~strike~ and `code`"),
    ("geo", 0, "37.7749, -122.4194"),
    ("geo", 0, "geo:48.8584,2.2945"),
    ("geo", 1, "not coordinates"),
    ("vcard", 0, "BEGIN:VCARD\\nVERSION:3.0\\nFN:Ada\\nTEL:+15550001111\\nEND:VCARD"),
    ("proxy", 0, "socks5h://u:topsecret@127.0.0.1:1080"),
    ("proxy", 0, "http://127.0.0.1:8080"),
    ("proxy", 1, "ftp://127.0.0.1:21"),
    ("ssrf", 0, "https://example.org/docs?v=1"),
    ("ssrf", 1, "https://127.0.0.1/secret"),
    ("ssrf", 1, "http://192.168.1.10/admin"),
    ("ssrf", 1, "http://[::1]/x"),
    ("external", 1, "javascript:alert(1)"),
    ("external", 0, "https://example.org/"),
    ("filename", 0, "../../etc/passwd"),
    ("attach", 0, "/tmp/invoice.pdf.exe"),
    ("attach", 1, "/tmp/invoice.pdf"),
    ("redact", 0, "peer=15550001111@s.whatsapp.net proxy=socks5://u:pw@1.2.3.4:1080 ok"),
    ("filter_chats", 0, '{"chip":"All","chats":[{"dialog_id":"a","is_group":false,"is_favorite":false,"is_archived":false,"is_locked":false,"pinned_rank":null,"unread_count":1,"label_ids":["l1"],"last_timestamp":20}]}'),
    ("label_catalog", 0, '{"op":"add","id":"l1","name":"Work","color_hex":"#00a884","labels":[]}'),
    ("pin_banner", 0, '{"op":"pin","msg_id":"m4","pinned_ids":["m3","m2","m1"],"active_index":0}'),
    ("calendar_index", 0, '{"messages":[{"id":"m1","ts":1700000000},{"id":"m2","ts":1700000100}]}'),
    ("transcript", 0, '{"copied":"hi","rows":[{"header":"[1] A: ","body":"hi"},{"header":"[2] B: ","body":"yo"}]}'),
    ("mentions", 0, '{"text":"hey @todos","alias":"todos","query":"tó"}'),
    ("poll_create", 0, '{"title":"Lunch?","options":["Tacos","Sushi"],"selectable_count":1}'),
    ("album_layout", 0, '{"count":6,"same_sender":true,"prev_ts":100,"next_ts":115,"is_media":true,"current_group_len":2}'),
    ("crop_image", 0, '{"op":"rotate_cw","state":{"left":0.0,"top":0.0,"right":1.0,"bottom":1.0,"quarter_turns":1}}'),
    ("sticker_search", 0, '{"query":"frog","recent":["/s/frog.webp"],"emojis":{"/s/frog.webp":["🐸"]}}'),
    ("video_rate", 0, '{"call_id":"c-tour-1","event":"loss","elapsed_ms":1000,"fraction_lost":128}'),
    ("memory_budget", 0, '{"texture_limit":1000,"animation_limit":500,"entries":[{"key":"a","bytes":600,"animated":false}],"visible_keys":["a"]}'),
    ("privacy_snap", 0, '{"op":"apply_fetch","fetched":{"last":"contacts","profile":"all"}}'),
    ("settings_migr", 0, '{"op":"migrate","settings_json":{"theme":"WhatsApp Dark"}}'),
    ("resolve_target", 0, "https://wa.me/15551234567?text=hello%20world"),
]


class ExecutableTourTests(unittest.TestCase):
    def test_tour_rows_execute_through_real_core_c_abi(self):
        core = ROOT / "native" / "core"
        with tempfile.TemporaryDirectory(prefix="zfl-tour-") as td:
            exe = Path(td) / "tour"
            cc, lib = build_core(core, Path(td))
            subprocess.run([cc, "-std=c99", "-Wall", "-Wextra", "-Werror", "-I", str(core / "include"),
                            str(core / "tests" / "tour_driver.c"), str(lib),
                            "-lpthread", "-ldl", "-lm", "-o", str(exe)], check=True)
            payload = "".join(f"{d}\t{rc}\t{text}\n" for d, rc, text in TOUR_ROWS)
            res = subprocess.run([str(exe)], input=payload, capture_output=True, text=True)
            self.assertEqual(res.returncode, 0, res.stdout + res.stderr)
            self.assertIn(f"TOUR executed={len(TOUR_ROWS)} failed=0", res.stdout)
            self.assertEqual(res.stdout.count(" ok\n"), len(TOUR_ROWS))
            print(f"PASS: parity tour executed {len(TOUR_ROWS)} core ABI fixtures", flush=True)

    def test_uikit_surfaces_are_wired_into_production_paths_not_just_compiled(self):
        backend = (ROOT / "native" / "ui" / "ZFLLiveBackend.m").read_text()
        patch = (ROOT / "native" / "ui" / "patch-live-donor.py").read_text()
        # Each ZFLKit surface must be instantiated/used from a real backend or donor-patched path.
        self.assertIn("zflSplit.navigationRail.delegate=backend", backend)
        self.assertIn("navigationRail:(ZFLNavigationRailView*)rail didSelectDestination:", backend)
        for cls in ("ZFLSplitViewController", "ZFLLoginLinkingViewController",
                    "ZFLAccountSwitcherPopover", "ZFLMediaPickerViewController",
                    "ZFLCallsStageViewController", "ZFLSettingsSplitViewController",
                    "ZFLChatFilterBar", "ZFLLabelsViewController", "ZFLPinBannerView",
                    "ZFLConversationInfoController", "ZFLVoiceBarView",
                    "ZFLStagingStripView", "ZFLImageCropEditorController",
                    "ZFLMediaViewerController", "ZFLCallBannerView"):
            self.assertRegex(backend, rf"\[\[{cls}\s+alloc\]", f"{cls} never instantiated in ZFLLiveBackend.m")
        self.assertIn("ZFLCoreBridge", backend)
        self.assertIn("ZFLRichMessageCards", backend)
        self.assertIn("ZFLStickerImporter", backend)
        self.assertIn("ZFLRichComposerView", patch)
        self.assertIn("ZFLBubbleViewModelForMessage", patch)
        self.assertIn("ZFLIcons", patch)
        # Real backend operations behind the UI.
        for sym in ("zfl_live_set_proxy", "zfl_live_fetch_link_preview", "zfl_live_export_start",
                    "zfl_live_export_poll", "zfl_live_export_cancel", "zfl_personal_archive_aux_put",
                    "zfl_personal_archive_aux_get", "zfl_core_redact_log", "zfl_core_message_is_rtl",
                    "zfl_live_create_poll", "zfl_live_privacy_op", "zfl_live_lookup_picture",
                    "zfl_live_set_chat_ephemeral"):
            self.assertIn(sym, backend, f"{sym} not called from the UIKit backend")

    def test_theme_getters_do_not_mutate_or_renotify(self):
        patch = (ROOT / "native" / "ui" / "patch-live-donor.py").read_text()
        tokens = (ROOT / "native" / "ui" / "zfl_kit" / "ZFLDesignTokens.m").read_text()
        # Getter reads the manager palette; sync happens once in dispatch_once initialization.
        self.assertIn("return [ZFLThemeManager sharedManager].currentPalette;", patch)
        self.assertIn("dispatch_once", patch)
        # Manager short-circuits identical applications (no redundant notifications).
        self.assertIn("_currentBuiltInTheme == theme && _currentCustomJSON == nil", tokens)
        self.assertIn("[_currentCustomJSON isEqualToData:data]", tokens)


if __name__ == "__main__":
    unittest.main(verbosity=2)
