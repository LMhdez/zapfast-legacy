#!/usr/bin/env python3
"""Wave 1 behavioral & structural tests for native/core, C99 FFI, ZFLKit design tokens & UIKit fixes."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from zfl_core_test_support import build_core

sys.dont_write_bytecode = True

ROOT = Path(__file__).resolve().parents[1]
CORE_DIR = ROOT / "native" / "core"
KIT_DIR = ROOT / "native" / "ui" / "zfl_kit"



class ZFLCoreAndKitTests(unittest.TestCase):
    def test_cargo_unit_tests_and_c99_ffi_behavior(self):
        with tempfile.TemporaryDirectory(prefix="zfl-ffi-test-") as td:
            cc, lib = build_core(CORE_DIR, Path(td), unit_tests=True)
            exe = Path(td) / "test_zfl_core_ffi"
            subprocess.run(
                [
                    cc,
                    "-std=c99",
                    "-Wall",
                    "-Wextra",
                    "-Werror",
                    "-I",
                    str(CORE_DIR / "include"),
                    str(CORE_DIR / "tests" / "test_zfl_core_ffi.c"),
                    str(lib),
                    "-lpthread",
                    "-ldl",
                    "-lm",
                    "-o",
                    str(exe),
                ],
                check=True,
            )
            res = subprocess.run([str(exe)], check=True, capture_output=True, text=True)
            self.assertIn("PASS: zfl_core C99 FFI", res.stdout)
            print("PASS: parity Rust unit tests and C99 core ABI", flush=True)

    def test_design_tokens_match_specification_hex_values(self):
        spec = json.loads((ROOT / "DESIGN-TOKENS.json").read_text())
        src = (KIT_DIR / "ZFLDesignTokens.m").read_text()
        for palette_key in ("whatsapp_dark", "whatsapp_light", "messages_dark", "messages_light"):
            colors = spec["built_in_palettes"][palette_key]["colors"]
            for role in ("window", "panel", "surface", "accent", "text", "bubble_in", "bubble_out", "read"):
                self.assertIn(colors[role], src, f"Missing {palette_key}.{role} hex {colors[role]} in ZFLDesignTokens.m")
        for preset in (
            "Catppuccin Latte",
            "Rose Pine Dawn",
            "Tokyo Night",
            "Gruvbox Dark",
            "Nord",
            "Dracula",
            "One Dark",
            "Kanagawa",
            "Everforest",
            "Solarized Dark",
        ):
            self.assertIn(preset, src)

    def test_zfl_kit_components_and_backend_fixes_present(self):
        required_files = [
            "ZFLDesignTokens.h",
            "ZFLDesignTokens.m",
            "ZFLIcons.h",
            "ZFLIcons.m",
            "ZFLNavigationRailView.h",
            "ZFLNavigationRailView.m",
            "ZFLSplitViewController.h",
            "ZFLSplitViewController.m",
            "ZFLMessageBubbleCell.h",
            "ZFLMessageBubbleCell.m",
            "ZFLRichComposerView.h",
            "ZFLRichComposerView.m",
            "ZFLLoginLinkingViewController.h",
            "ZFLLoginLinkingViewController.m",
            "ZFLAccountSwitcherPopover.h",
            "ZFLAccountSwitcherPopover.m",
            "ZFLMediaPickerViewController.h",
            "ZFLMediaPickerViewController.m",
            "ZFLCallsStageViewController.h",
            "ZFLCallsStageViewController.m",
            "ZFLSettingsSplitViewController.h",
            "ZFLSettingsSplitViewController.m",
            "ZFLSettingsDetailViewController.h",
            "ZFLSettingsDetailViewController.m",
            "ZFLCallsListController.h",
            "ZFLCallsListController.m",
            "ZFLAccountDetailViewController.h",
            "ZFLAccountDetailViewController.m",
            "ZFLStatePlaceholderView.h",
            "ZFLStatePlaceholderView.m",
            "ZFLCoreBridge.h",
            "ZFLCoreBridge.m",
            "ZFLChatFilterBar.h",
            "ZFLChatFilterBar.m",
            "ZFLLabelsViewController.h",
            "ZFLLabelsViewController.m",
            "ZFLPinBannerView.h",
            "ZFLPinBannerView.m",
            "ZFLConversationInfoController.h",
            "ZFLConversationInfoController.m",
            "ZFLRichMessageCards.h",
            "ZFLRichMessageCards.m",
            "ZFLVoiceBarView.h",
            "ZFLVoiceBarView.m",
            "ZFLStagingStripView.h",
            "ZFLStagingStripView.m",
            "ZFLImageCropEditorController.h",
            "ZFLImageCropEditorController.m",
            "ZFLMediaViewerController.h",
            "ZFLMediaViewerController.m",
            "ZFLCallBannerView.h",
            "ZFLCallBannerView.m",
            "ZFLStickerImporter.h",
            "ZFLStickerImporter.m",
        ]
        import re
        for fname in required_files:
            p = KIT_DIR / fname
            self.assertTrue(p.is_file(), f"Missing ZFLKit component: {fname}")
            text = p.read_text()
            self.assertNotIn("01.01.70", text.replace('isEqualToString:@"01.01.70"', ""))
            for forbidden in ("NSNotificationName", "UIGraphicsImageRenderer", "safeAreaInsets", "prefersLargeTitles"):
                self.assertNotIn(forbidden, text, f"iOS 10+ API {forbidden} found in {fname}")
            self.assertIsNone(re.search(r"applyThemeToCell:[^;\]]*\]", text.replace("grouped:", "__GROUPED__")) if "applyThemeToCell:" in text and "grouped:" not in text.split("applyThemeToCell:")[1].split("]")[0] else None)
            for call in re.findall(r"applyThemeToCell:[^\]]+\]", text):
                self.assertIn("grouped:", call, f"Missing grouped: parameter in {fname}: {call}")

        backend = (ROOT / "native" / "ui" / "ZFLLiveBackend.m").read_text()
        self.assertIn('btn[@"title"]', backend)
        self.assertNotIn("s.st_size*12ULL", backend)
        self.assertIn('[s isEqual:@"Own played event"])return 2;', backend)
        self.assertIn("NSNull null", backend)
        iface_pos = backend.find("@interface ZFLLiveBackend")
        self.assertGreater(iface_pos, 0)
        self.assertNotIn("ZFLLiveBackend", backend[:iface_pos], "ZFLLiveBackend referenced before @interface ZFLLiveBackend")

        zfl_live = (ROOT / "native" / "abi" / "zfl_live.rs").read_text()
        self.assertIn('"title": label, "label": label', zfl_live)

    def test_backend_core_ffi_externs_match_header_and_rust_exports(self):
        import re
        header = (CORE_DIR / "include" / "zfl_core.h").read_text()
        backend = (ROOT / "native" / "ui" / "ZFLLiveBackend.m").read_text()
        zfl_live = (ROOT / "native" / "abi" / "zfl_live.rs").read_text()
        declared = set(re.findall(r"\b(zfl_core_[a-z0-9_]+)\s*\(", header))
        used = set(re.findall(r"\b(zfl_core_[a-z0-9_]+)\s*\(", backend))
        self.assertTrue(used, "backend never calls zfl_core")
        self.assertFalse(used - declared, f"backend calls undeclared zfl_core symbols: {used - declared}")
        # Every public core C symbol is retained for the linker in the production engine (IMP-001/002).
        self.assertIn("ZFL_CORE_RETAINED_FFI_SYMBOLS", zfl_live)
        for sym in declared:
            self.assertIn(sym, zfl_live, f"{sym} not retained by zfl_live.rs")
        # Production wiring script exists and is applied by the ARMv7 workflow.
        wf = (ROOT / ".github" / "workflows" / "zapfast-p43.yml").read_text()
        self.assertIn("wire_zfl_core.py", wf)
        self.assertIn("implementation/full-product-parity", wf)

    def test_objc_rust_ffi_contract_parity(self):
        import re
        backend = (ROOT / "native" / "ui" / "ZFLLiveBackend.m").read_text()
        cards = (ROOT / "native" / "ui" / "zfl_kit" / "ZFLRichMessageCards.m").read_text()
        zfl_live = (ROOT / "native" / "abi" / "zfl_live.rs").read_text()

        # A15-001: roster reconciliation input & output keys match AccountRosterSlot / RosterReconcileResult
        roster_start = backend.index("- (void)loadAccountRosterAndConfigureSession")
        roster_end = backend.index("- (void)saveAccountRoster", roster_start)
        roster_fn = backend[roster_start:roster_end]
        for required_key in (
            '@"slot"',
            '@"label"',
            '@"active"',
            '@"session_status"',
            '@"direct_consent"',
            '@"auto_connect_authorized"',
            '@"unlinked_confirmed"',
            '@"subtitle"',
            'rec[@"active_slot"]',
            'rec[@"healed_from_empty_slot"]',
        ):
            self.assertIn(required_key, roster_fn, f"Missing {required_key} in loadAccountRosterAndConfigureSession")
        for forbidden_key in ('@"has_session":', '@"server_unlinked":', '@"identity":', 'rec[@"selected_slot"]', 'rec[@"fallback_from_empty_slot"]'):
            self.assertNotIn(forbidden_key, roster_fn, f"Legacy mismatched key {forbidden_key} still present")

        # A15-002: cold-start evaluation input & output keys match ColdStartInput / ColdStartDecision
        cs_start = backend.index("- (NSDictionary*)evaluateColdStartDecision")
        cs_end = backend.index("- (void)setStatus:", cs_start)
        cs_fn = backend[cs_start:cs_end]
        for required_key in (
            '@"app_locked"',
            '@"session_status"',
            '@"server_unlinked"',
            '@"network_unavailable"',
            '@"reconnecting"',
            '@"auto_connect_authorized"',
            '@"direct_consent"',
            'dec[@"status_text"]',
        ):
            self.assertIn(required_key, cs_fn, f"Missing {required_key} in evaluateColdStartDecision/Restore")
        for forbidden_key in ('@"auto_connect_policy"', '@"network_available"', '@"had_linked_session"', 'dec[@"status_label"]'):
            self.assertNotIn(forbidden_key, cs_fn, f"Legacy mismatched key {forbidden_key} still present")

        # A15-003: finalizeSwitchToSlot validates target paths before closing archive or mutating active slot/plist
        sw_start = backend.index("- (BOOL)finalizeSwitchToSlot:")
        sw_end = backend.index("- (BOOL)switchAccountToSlot:", sw_start)
        sw_fn = backend[sw_start:sw_end]
        cfg_pos = sw_fn.index("[self configurePathsForSlot:slotId]")
        close_pos = sw_fn.index("[self closePersonalArchive]")
        save_pos = sw_fn.index("[self saveAccountRoster]")
        self.assertLess(cfg_pos, close_pos, "configurePathsForSlot: must execute before closePersonalArchive")
        self.assertLess(cfg_pos, save_pos, "configurePathsForSlot: must execute before saveAccountRoster")
        self.assertIn("[self configurePathsForSlot:prevSlot]", sw_fn)

        # A15-004: all probeSessionAtPath: consumers read probe[@"account"]
        for m in re.finditer(r"NSDictionary\s*\*probe\s*=\s*\[self probeSessionAtPath:[^\]]+\];.{0,220}", backend, re.DOTALL):
            self.assertIn('probe[@"account"]', m.group(0), f"probeSessionAtPath consumer missing probe[@\"account\"]: {m.group(0)}")
        probe_start = zfl_live.index("fn zfl_live_session_probe_json")
        probe_block = zfl_live[probe_start:probe_start + 1200]
        self.assertIn('"status": st as i32', probe_block)
        self.assertIn('"account": account', probe_block)

        # A15-005: poll option DTO + tally hash lookup + online privacy toggle
        self.assertIn('ZFLPollOptionSha256Hex', cards)
        self.assertIn('od[@"sha256_hex"]', cards)
        self.assertIn('PollCreationDto::build(&title, &opts, selectable, None)', zfl_live)
        self.assertIn('_privacyOnline=[value isEqualToString:@"all"]', backend)

        # Differential execution: feed synthesized ObjC-shaped payloads into compiled libzfl_core.a
        with tempfile.TemporaryDirectory(prefix="zfl-objc-rust-contract-") as td:
            cc, lib = build_core(CORE_DIR, Path(td), unit_tests=False)
            c_src = Path(td) / "contract_probe.c"
            exe = Path(td) / "contract_probe"
            c_src.write_text(
                '#include <stdint.h>\n'
                '#include <stdio.h>\n'
                '#include <string.h>\n'
                '#include "zfl_core.h"\n'
                'static int call_fn(int32_t (*fn)(const uint8_t*, uint32_t, uint8_t*, uint32_t, uint32_t*), const char *in) {\n'
                '  uint8_t out[8192]; uint32_t n = 0;\n'
                '  int32_t rc = fn((const uint8_t*)in, (uint32_t)strlen(in), out, sizeof(out), &n);\n'
                '  if (rc != 0) { fprintf(stderr, "rc=%d for %s\\n", rc, in); return rc; }\n'
                '  fwrite(out, 1, n, stdout); putchar(\'\\n\'); return 0;\n'
                '}\n'
                'int main(int argc, char **argv) {\n'
                '  if (argc != 3) return 99;\n'
                '  if (strcmp(argv[1], "roster") == 0) return call_fn(zfl_core_reconcile_accounts_json, argv[2]);\n'
                '  if (strcmp(argv[1], "cold_start") == 0) return call_fn(zfl_core_evaluate_cold_start_json, argv[2]);\n'
                '  if (strcmp(argv[1], "poll") == 0) return call_fn(zfl_core_poll_creation_json, argv[2]);\n'
                '  if (strcmp(argv[1], "privacy") == 0) return call_fn(zfl_core_privacy_snapshot_json, argv[2]);\n'
                '  return 98;\n'
                '}\n'
            )
            subprocess.run(
                [cc, "-std=c99", "-Wall", "-Wextra", "-Werror", "-I", str(CORE_DIR / "include"),
                 str(c_src), str(lib), "-lpthread", "-ldl", "-lm", "-o", str(exe)],
                check=True,
            )
            roster_payload = json.dumps([
                {
                    "slot": "primary", "label": "Primary Account", "active": False,
                    "session_status": 1, "direct_consent": True, "auto_connect_authorized": True,
                    "unlinked_confirmed": False, "subtitle": "15550001234@s.whatsapp.net",
                },
                {
                    "slot": "slot-2", "label": "Account 2", "active": True,
                    "session_status": 0, "direct_consent": False, "auto_connect_authorized": False,
                    "unlinked_confirmed": False,
                },
            ])
            r_out = json.loads(subprocess.check_output([str(exe), "roster", roster_payload], text=True))
            self.assertEqual(r_out["active_slot"], "primary")
            self.assertTrue(r_out["healed_from_empty_slot"])

            cs_payload = json.dumps({
                "app_locked": False, "session_status": 1, "server_unlinked": False,
                "network_unavailable": False, "reconnecting": False,
                "auto_connect_authorized": True, "direct_consent": True,
            })
            c_out = json.loads(subprocess.check_output([str(exe), "cold_start", cs_payload], text=True))
            self.assertEqual(c_out["state"], "stored_linked")
            self.assertTrue(c_out["auto_connect"])
            self.assertTrue(c_out["allow_direct"])
            self.assertIn("status_text", c_out)

            poll_out = json.loads(subprocess.check_output(
                [str(exe), "poll", json.dumps({"title": "Lunch?", "options": ["Tacos", "Soup"], "selectable_count": 1})],
                text=True,
            ))
            import hashlib
            self.assertEqual(poll_out["options"][0]["sha256_hex"], hashlib.sha256(b"Tacos").hexdigest())

            priv_out = json.loads(subprocess.check_output(
                [str(exe), "privacy", json.dumps({"op": "apply_fetch", "fetched": {"online": "match_last_seen"}, "failed": False})],
                text=True,
            ))
            online_cat = [c for c in priv_out["categories"] if c["wire"] == "online"][0]
            self.assertEqual(online_cat["value_wire"], "match_last_seen")
            self.assertEqual([ch["wire"] for ch in online_cat["choices"]], ["all", "match_last_seen"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
