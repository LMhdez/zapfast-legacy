#!/usr/bin/env python3
"""Offline T05 backend lifecycle, generation/backpressure and UI shell checks."""
import sys
sys.dont_write_bytecode = True
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BACKEND_M = ROOT / "native" / "ui" / "ZFLLiveBackend.m"
PATCH_PY = ROOT / "native" / "ui" / "patch-live-donor.py"
ZFL_LIVE = ROOT / "native" / "abi" / "zfl_live.rs"
IDENTITY_SH = ROOT / "scripts" / "host-checks" / "identity.sh"
WORKFLOW_P69 = ROOT / ".github" / "workflows" / "zapfast-p69-identity.yml"
WORKFLOW_P43 = ROOT / ".github" / "workflows" / "zapfast-p43.yml"


class BackendLifecycleTests(unittest.TestCase):
    """P3-02: main-thread delivery, backpressure, stale generation, stop/destroy."""

    def test_objective_c_backend_generation_and_queue_guards(self):
        m = BACKEND_M.read_text()
        for snippet in (
            'dispatch_queue_create("com.lmhdez.zapfast-legacy.history",DISPATCH_QUEUE_SERIAL)',
            "if(self->_archiveGeneration!=generation)return;",
            "if(_archivePending>=32)",
            "dispatch_async(dispatch_get_main_queue(),",
            "int32_t rc=zfl_live_destroy(&_engine);",
            "if(rc==2)return;",
            "zfl_lifecycle_destroyed(&_lifecycle,rc==0);",
        ):
            self.assertIn(snippet, m, f"Missing lifecycle/generation guard: {snippet}")

    def test_startup_presentation_does_not_reenter_backend_singleton(self):
        # ZFL-STARTUP-01: symbolicated iOS 9 watchdog on ead9daf.
        # This is a source contract, not execution of UIKit on the host.
        m = BACKEND_M.read_text()
        vm = m.split("ZFLMessageBubbleViewModel *ZFLBubbleViewModelForMessage(NGMessage *message) {", 1)[1]
        vm = vm.split("\n@interface ZFLRailListController", 1)[0]
        self.assertNotIn("ZFLApplicationBackend(", vm)
        self.assertNotIn("[ZFLLiveBackend shared]", vm)
        self.assertIn("id<ZFLRichCardActionDelegate> cardDel = ZFLPublishedRichCardDelegate;", vm)
        self.assertIn("static __weak id<ZFLRichCardActionDelegate> ZFLPublishedRichCardDelegate;", m)
        shared = m.split("+ (instancetype)shared {", 1)[1]
        shared = shared.split("\n- (NSString*)sessionDirectoryForSlot:", 1)[0]
        self.assertIn("dispatch_once(&once,", shared)
        self.assertIn("b=[[self alloc]init];", shared)
        self.assertIn("ZFLPublishedRichCardDelegate=(id<ZFLRichCardActionDelegate>)b;", shared)
        self.assertLess(shared.index("b=[[self alloc]init];"),
                        shared.index("ZFLPublishedRichCardDelegate="))
        self.assertEqual(m.count("ZFLPublishedRichCardDelegate="), 1)
        # Keep the real startup presentation check wired; do not make it pass by omission.
        self.assertIn("@(PresentationContract()&&ZFLArchiveKeyPolicyContract()", m)

    def test_mutation_matching_accepts_absent_history(self):
        # ZFL-RECONNECT-01: source guard plus native offline fixture wiring.
        m = BACKEND_M.read_text()
        matcher = m.split("- (NSArray<ZFLLiveMessage*>*)matchingMessagesDialog:", 2)[-1]
        matcher = matcher.split("\n- (ZFLLiveMessage*)findByDialog:", 1)[0]
        self.assertIn("@[_messages ?: @[],_olderRows ?: @[]]", matcher)
        self.assertNotIn("@[_messages,_olderRows]", matcher)
        self.assertIn("_olderRows?[_olderRows indexOfObjectIdenticalTo:m]:NSNotFound", m)
        fixture = m.split("- (BOOL)offlineRoutingStoreContract {", 1)[1]
        fixture = fixture.split("\n- (void)event:", 1)[0]
        for snippet in (
            "NSMutableArray<ZFLLiveMessage*> *savedOlderRows=_olderRows;",
            "NSArray *liveHits=[self matchingMessagesDialog:",
            "NSArray *olderHits=[self matchingMessagesDialog:",
            "NSArray *allHits=[self matchingMessagesDialog:",
            "NSArray *closedHits=[self matchingMessagesDialog:",
            "_olderRows=savedOlderRows;",
            "ok=ok&&mutationOK;",
        ):
            self.assertIn(snippet, fixture)
        self.assertGreaterEqual(fixture.count("_olderRows=nil;"), 2)
        self.assertIn("[self offlineRoutingStoreContract]", m)

    def test_live_lifecycle_contract_wired(self):
        live = ZFL_LIVE.read_text()
        self.assertIn("pub(crate) fn offline_live_lifecycle_contract() -> bool", live)
        for path, label in ((IDENTITY_SH, "identity.sh"), (WORKFLOW_P69, "zapfast-p69-identity.yml")):
            text = path.read_text()
            self.assertIn("offline_live_lifecycle_contract()", text, label)
            self.assertIn("live_lifecycle", text, label)
        subprocess.run(
            ["python3", "scripts/host-regression.py", "verify-equivalence"],
            cwd=ROOT,
            check=True,
        )


class DonorShellTests(unittest.TestCase):
    """P4-01: Ninegram donor patch, independent bundle, English UI, iOS 9.3 flags."""

    def test_patch_live_donor_compiles_and_targets_expected_files(self):
        src = PATCH_PY.read_text()
        compile(src, str(PATCH_PY), "exec")
        for target in (
            "Core/Services/NGServiceContainer.m",
            "App/NGAppCoordinator.m",
            "UI/Chats/NGChatsViewController.m",
            "UI/Chat/NGChatViewController.m",
            "UI/Chat/NGChatInputBar.h",
            "UI/Chat/NGChatInputBar.m",
            "UI/Chat/NGMessageCell.m",
            "UI/Settings/NGSettingsViewController.m",
            "UI/Common/NGTheme.m",
            "reloadGeneration",
            "Connect to send",
            "ZFLInstallProductShell",
            "Manage in Account",
        ):
            self.assertIn(target, src, f"Missing donor integration target/anchor: {target}")
        self.assertEqual(src.count("ZFLInstallProductShell"), 2)
        self.assertNotIn("ZFLAttachAccount(self.tabBarController)", src)
        backend_src = (ROOT / "native" / "ui" / "ZFLLiveBackend.m").read_text()
        for a14_sym in (
            "ZFLInstallProductShell",
            "ZFLAccountDetailViewController",
            "ZFLCallsListController",
            "ZFLSettingsDetailViewController",
            "ZFLStatePlaceholderView",
            "zfl_live_session_probe_json",
            "zfl_core_evaluate_cold_start_json",
            "zfl_core_reconcile_accounts_json",
            "finalizeSwitchToSlot:",
            "beginTransactionalAddAccountFrom:",
        ):
            self.assertIn(a14_sym, backend_src, f"Missing A14 wiring in ZFLLiveBackend.m: {a14_sym}")

    def test_p43_independent_bundle_and_ios9_flags(self):
        p43 = WORKFLOW_P43.read_text()
        for snippet in (
            'CFBundleIdentifier="com.lmhdez.zapfast-legacy.preview"',
            'CFBundleDisplayName="ZapFast Preview"',
            'MinimumOSVersion="9.3"',
            "UIDeviceFamily=[1,2]",
            "-Werror=unguarded-availability",
            "TARGET := iphone:clang:9.3:9.3",
        ):
            self.assertIn(snippet, p43, f"Missing iOS 9.3 preview shell guard: {snippet}")


if __name__ == "__main__":
    unittest.main(verbosity=2)
