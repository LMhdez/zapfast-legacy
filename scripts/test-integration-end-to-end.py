#!/usr/bin/env python3
"""Static C/Rust/ObjC FFI symbol & donor-wiring contract test (not behavioral runtime proof)."""
import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]


class IntegrationWiringTests(unittest.TestCase):
    """Static FFI/ObjC/CI wiring assertions; runtime behavior is tested in Rust/C/ObjC unit suites."""
    def test_all_new_rust_ffi_exports_called_by_objc_and_checked_in_p43(self):
        rust = (ROOT / "native/abi/zfl_live.rs").read_text()
        codecs = (ROOT / "native/media/zfl_codecs.c").read_text()
        objc = (ROOT / "native/ui/ZFLLiveBackend.m").read_text()
        p43 = (ROOT / ".github/workflows/zapfast-p43.yml").read_text()

        expected_ffi = [
            "zfl_live_session_status",
            "zfl_live_mark_read",
            "zfl_live_save_contact",
            "zfl_live_group_action",
            "zfl_live_create_group",
            "zfl_live_message_action_ex",
            "zfl_live_send_with_context",
            "zfl_live_app_state_action_ex",
            "zfl_live_vote_poll",
            "zfl_live_forward_text_ex",
            "zfl_live_send_file_with_context",
            "zfl_live_set_presence_prefs",
            "zfl_live_send_chatstate",
            "zfl_live_account_control",
            "zfl_live_draft_set",
            "zfl_live_draft_get",
            "zfl_personal_archive_mutate",
            "zfl_personal_archive_search_ex",
            "zfl_live_classify_image_route",
            "zfl_live_motion_photo_route",
            "zfl_live_pcm16_waveform",
            "zfl_live_sticker_collection_op",
            "zfl_live_batch_send_preflight",
            "zfl_live_batch_state_op",
            "zfl_live_media_cache_op",
            "zfl_live_cleanup_temp",
            "zfl_live_export_start",
            "zfl_live_export_poll",
            "zfl_live_export_cancel",
            "zfl_live_reconnect_gate",
            "zfl_live_voice_recorder_op",
            "zfl_live_call_start",
            "zfl_live_call_action_ex",
            "zfl_live_call_link_op",
            "zfl_live_call_state",
            "zfl_live_call_history",
            "zfl_live_voip_push_pcm",
            "zfl_live_voip_pull_pcm",
            "zfl_live_voip_push_opus",
            "zfl_live_voip_pull_opus_ex",
            "zfl_live_voip_push_video",
            "zfl_live_voip_push_video_ex",
            "zfl_live_voip_pull_video_v2",
        ]
        for sym in expected_ffi:
            self.assertIn(f"fn {sym}(", rust, sym)
            self.assertGreaterEqual(objc.count(sym), 2, f"{sym} not called in ZFLLiveBackend.m")
            self.assertIn(sym, p43, f"{sym} not audited in zapfast-p43.yml")

        for compat_sym in (
            "zfl_live_export_chat",
            "zfl_live_message_action",
            "zfl_live_app_state_action",
            "zfl_live_forward_text",
            "zfl_personal_archive_search",
            "zfl_live_call_action",
            "zfl_live_voip_pull_opus",
            "zfl_live_voip_pull_video",
            "zfl_live_voip_pull_video_ex",
        ):
            self.assertIn(f"fn {compat_sym}(", rust, compat_sym)
            self.assertIn(compat_sym, objc, f"{compat_sym} missing extern in ZFLLiveBackend.m")
            self.assertIn(compat_sym, p43, f"{compat_sym} not audited in zapfast-p43.yml")

        for csym in (
            "zfl_voip_opus_encoder_create",
            "zfl_voip_opus_encode",
            "zfl_voip_opus_decoder_create",
            "zfl_voip_opus_decode",
            "zfl_voip_opus_destroy",
            "zfl_pcm16_to_ogg_opus",
            "zfl_h264_annexb_to_avcc",
            "zfl_avcc_to_annexb",
        ):
            self.assertIn(csym, codecs)
            self.assertGreaterEqual(objc.count(csym), 2, f"{csym} not called in ZFLLiveBackend.m")
            self.assertIn(csym, p43)

    def test_donor_hooks_and_permissions_wired(self):
        patch_src = (ROOT / "native/ui/patch-live-donor.py").read_text()
        objc = (ROOT / "native/ui/ZFLLiveBackend.m").read_text()
        p43 = (ROOT / ".github/workflows/zapfast-p43.yml").read_text()

        for hook in (
            "ZFLPersonalOpenMedia",
            "ZFLPersonalLongPressMessage",
            "ZFLPersonalDialogMenu",
            "ZFLPersonalChatsMenu",
            "ZFLPersonalToggleVoice",
            "ZFLPersonalIsRecording",
            "ZFLPersonalOpenStickers",
            "ZFLPersonalLoadDraft",
            "ZFLPersonalSaveDraft",
            "ZFLPersonalTypingChanged",
            "ZFLPersonalOpenSearch",
            "ZFLPersonalOpenControls",
            "ZFLBackendModeSummary",
        ):
            self.assertIn(hook, patch_src)
            self.assertIn(hook, objc)

        self.assertIn("NSMicrophoneUsageDescription", p43)
        self.assertIn("NSCameraUsageDescription", p43)
        self.assertIn("ZFLCallViewController", objc)
        self.assertIn("ZFLStickerViewController", objc)
        self.assertIn("ZFLBatchComposerController", objc)
        self.assertIn("ZFLControlsViewController", objc)
        self.assertIn("ZFLSearchArchiveController", objc)
        self.assertNotIn("while(zfl_live_voip_pull_video", objc)
        for voip_sym in (
            "VTDecompressionSessionCreate",
            "CMVideoFormatDescriptionCreateFromH264ParameterSets",
            "CMSampleBufferCreateReady",
            "AVAudioSessionModeVoiceChat",
            "AVAudioSessionInterruptionNotification",
            "switchCamera",
            "toggleSpeaker",
        ):
            self.assertIn(voip_sym, objc)


if __name__ == "__main__":
    unittest.main()
