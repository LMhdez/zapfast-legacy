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


if __name__ == "__main__":
    unittest.main(verbosity=2)
