#!/usr/bin/env python3
"""Verify P0 VoIP call-state machine, refcounted callback safety, decoder pool isolation, and zero-aliasing Rust FFI."""
from pathlib import Path
import re
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]

C_TEST = r'''
#include "ZFLLifecycle.h"
#include <assert.h>
#include <stdio.h>
#include <string.h>

static int g_disposed_count = 0;
static uint32_t g_last_disposed_pid = 0;
static uintptr_t g_disposed_handles[8];

static void mock_dispose(ZFLVoipDecoderSlot *slot, void *ctx) {
    (void)ctx;
    assert(slot->vt_dec && g_disposed_count < 8);
    g_disposed_handles[g_disposed_count++] = (uintptr_t)slot->vt_dec;
    g_last_disposed_pid = slot->pid;
    slot->vt_dec = NULL;
    slot->fmt_desc = NULL;
}

static void assert_disposed(int begin, int end, uintptr_t handle) {
    int occurrences = 0;
    for (int i = begin; i < end; i++) occurrences += g_disposed_handles[i] == handle;
    assert(occurrences == 1);
}

static int g_audio_disposed_count = 0;
static uint64_t g_last_audio_disposed_key = 0;

static void mock_audio_dispose(ZFLVoipAudioDecoderSlot *slot, void *ctx) {
    (void)ctx;
    g_audio_disposed_count++;
    g_last_audio_disposed_key = slot->stream_key;
    slot->opus_dec = NULL;
}

int main(void) {
    // 1. Canonical VoIP state transition matrix
    assert(!zfl_voip_transition_valid(ZFL_VOIP_IDLE, ZFL_VOIP_ACTIVE));
    assert(zfl_voip_transition_valid(ZFL_VOIP_IDLE, ZFL_VOIP_RINGING));
    assert(zfl_voip_transition_valid(ZFL_VOIP_IDLE, ZFL_VOIP_DIALING));
    assert(zfl_voip_transition_valid(ZFL_VOIP_IDLE, ZFL_VOIP_CONNECTING));
    assert(zfl_voip_transition_valid(ZFL_VOIP_DIALING, ZFL_VOIP_CONNECTING));
    assert(zfl_voip_transition_valid(ZFL_VOIP_DIALING, ZFL_VOIP_RINGING));
    assert(!zfl_voip_transition_valid(ZFL_VOIP_DIALING, ZFL_VOIP_ACTIVE));
    assert(zfl_voip_transition_valid(ZFL_VOIP_RINGING, ZFL_VOIP_CONNECTING));
    assert(!zfl_voip_transition_valid(ZFL_VOIP_RINGING, ZFL_VOIP_ACTIVE));
    assert(zfl_voip_transition_valid(ZFL_VOIP_CONNECTING, ZFL_VOIP_ACTIVE));
    assert(!zfl_voip_transition_valid(ZFL_VOIP_ACTIVE, ZFL_VOIP_DIALING));
    assert(!zfl_voip_transition_valid(ZFL_VOIP_ACTIVE, ZFL_VOIP_RINGING));
    assert(!zfl_voip_transition_valid(ZFL_VOIP_ACTIVE, ZFL_VOIP_CONNECTING));
    assert(zfl_voip_transition_valid(ZFL_VOIP_ACTIVE, ZFL_VOIP_IDLE));

    assert(strcmp(zfl_voip_state_label_c(ZFL_VOIP_IDLE, false), "Ended") == 0);
    assert(strcmp(zfl_voip_state_label_c(ZFL_VOIP_RINGING, true), "Incoming call...") == 0);
    assert(strcmp(zfl_voip_state_label_c(ZFL_VOIP_RINGING, false), "Ringing...") == 0);
    assert(strcmp(zfl_voip_state_label_c(ZFL_VOIP_DIALING, false), "Dialing...") == 0);
    assert(strcmp(zfl_voip_state_label_c(ZFL_VOIP_CONNECTING, false), "Connecting...") == 0);
    assert(strcmp(zfl_voip_state_label_c(ZFL_VOIP_ACTIVE, false), "Connected") == 0);

    // 2. Per-participant decoder pool isolation & LRU eviction
    ZFLVoipDecoderPool pool;
    memset(&pool, 0, sizeof(pool));
    g_disposed_count = 0;

    ZFLVoipDecoderSlot *s1 = zfl_voip_decoder_pool_select(&pool, 10, 101, mock_dispose, NULL);
    ZFLVoipDecoderSlot *s2 = zfl_voip_decoder_pool_select(&pool, 10, 202, mock_dispose, NULL);
    ZFLVoipDecoderSlot *s3 = zfl_voip_decoder_pool_select(&pool, 10, 303, mock_dispose, NULL);
    ZFLVoipDecoderSlot *s4 = zfl_voip_decoder_pool_select(&pool, 10, 404, mock_dispose, NULL);
    assert(s1 && s2 && s3 && s4);
    assert(s1 != s2 && s2 != s3 && s3 != s4);

    const uint8_t sps1[] = {0x67, 0x42, 0xe0, 0x1e};
    const uint8_t pps1[] = {0x68, 0xce, 0x38, 0x80};
    const uint8_t sps2[] = {0x67, 0x42, 0xe0, 0x1f, 0xaa};
    const uint8_t pps2[] = {0x68, 0xce, 0x38, 0x81};
    bool chg = false;
    assert(zfl_voip_decoder_slot_update_params(s1, sps1, sizeof(sps1), pps1, sizeof(pps1), &chg) && chg);
    s1->vt_dec = (void *)0x1111;
    s1->fmt_desc = (void *)0x1112;
    s1->waiting_for_idr = false;

    assert(zfl_voip_decoder_slot_update_params(s2, sps2, sizeof(sps2), pps2, sizeof(pps2), &chg) && chg);
    s2->vt_dec = (void *)0x2221;
    s2->fmt_desc = (void *)0x2222;
    s2->waiting_for_idr = false;

    s3->vt_dec = (void *)0x3331;
    s4->vt_dec = (void *)0x4441;

    // Touch pid=101 so pid=202 becomes LRU
    assert(zfl_voip_decoder_pool_select(&pool, 10, 101, mock_dispose, NULL) == s1);
    // Changing pid=202 params does not disturb pid=101
    assert(zfl_voip_decoder_slot_update_params(s1, sps1, sizeof(sps1), pps1, sizeof(pps1), &chg) && !chg);
    assert(s1->waiting_for_idr == false);

    // A06-012: lookup_epoch finds live slot without eviction, and rejects stale epochs cleanly.
    uint64_t s1_epoch = s1->slot_epoch;
    uint64_t s2_epoch = s2->slot_epoch;
    assert(s1_epoch > 0 && s2_epoch > 0 && s1_epoch != s2_epoch);
    assert(zfl_voip_decoder_pool_lookup_epoch(&pool, 10, s1_epoch) == s1);
    assert(zfl_voip_decoder_pool_lookup_epoch(&pool, 9, s1_epoch) == NULL);

    // 5th participant evicts LRU (pid=202) and invokes mock_dispose
    ZFLVoipDecoderSlot *s5 = zfl_voip_decoder_pool_select(&pool, 10, 505, mock_dispose, NULL);
    assert(s5 == s2);
    assert(g_disposed_count == 1 && g_last_disposed_pid == 202);
    assert(s5->pid == 505 && s5->waiting_for_idr == true && s5->vt_dec == NULL);
    // Old epoch lookup for evicted slot must return NULL and NEVER evict active slots!
    assert(zfl_voip_decoder_pool_lookup_epoch(&pool, 10, s2_epoch) == NULL);
    assert(g_disposed_count == 1);
    // pid=101 remains intact
    assert(s1->pid == 101 && s1->vt_dec == (void *)0x1111 && !s1->waiting_for_idr);

    // A06-011: stream_key selection distinguishes collision-prone ids (0 vs 1 vs high bits)
    ZFLVoipDecoderSlot *k1 = zfl_voip_decoder_pool_select_key(&pool, 11, 1ULL, 0, mock_dispose, NULL);
    assert(g_disposed_count == 4);
    assert_disposed(0, 1, 0x2221);
    assert_disposed(1, 4, 0x1111);
    assert_disposed(1, 4, 0x3331);
    assert_disposed(1, 4, 0x4441);
    ZFLVoipDecoderSlot *k2 = zfl_voip_decoder_pool_select_key(&pool, 11, 0x100000001ULL, 0, mock_dispose, NULL);
    assert(k1 && k2 && k1 != k2 && k1->stream_key != k2->stream_key);
    k1->vt_dec = (void *)0x111B;
    k2->vt_dec = (void *)0x222B;

    // 3. Generation rollover disposes remaining active slots and resets waiting_for_idr
    ZFLVoipDecoderSlot *new_s1 = zfl_voip_decoder_pool_select(&pool, 12, 101, mock_dispose, NULL);
    assert(new_s1 != NULL);
    assert(new_s1->generation == 12 && new_s1->waiting_for_idr == true && new_s1->vt_dec == NULL);
    assert(g_disposed_count == 6);
    assert_disposed(4, 6, 0x111B);
    assert_disposed(4, 6, 0x222B);
    zfl_voip_decoder_pool_reset(&pool, mock_dispose, NULL);
    assert(g_disposed_count == 6);

    // 4. A06-005 & A06-006: Opus max frame samples (1920) & multi-stream audio decoder pool
    assert(ZFL_OPUS_MAX_FRAME_SAMPLES == 1920u);
    ZFLVoipAudioDecoderPool apool;
    memset(&apool, 0, sizeof(apool));
    g_audio_disposed_count = 0;
    ZFLVoipAudioDecoderSlot *a1 = zfl_voip_audio_pool_select(&apool, 5, 1ULL, mock_audio_dispose, NULL);
    ZFLVoipAudioDecoderSlot *a2 = zfl_voip_audio_pool_select(&apool, 5, 2ULL, mock_audio_dispose, NULL);
    ZFLVoipAudioDecoderSlot *a3 = zfl_voip_audio_pool_select(&apool, 5, 3ULL, mock_audio_dispose, NULL);
    ZFLVoipAudioDecoderSlot *a4 = zfl_voip_audio_pool_select(&apool, 5, 4ULL, mock_audio_dispose, NULL);
    assert(a1 && a2 && a3 && a4);
    a1->opus_dec = (void *)0xA1;
    a2->opus_dec = (void *)0xA2;
    a3->opus_dec = (void *)0xA3;
    a4->opus_dec = (void *)0xA4;
    assert(zfl_voip_audio_pool_select(&apool, 5, 1ULL, mock_audio_dispose, NULL) == a1);
    ZFLVoipAudioDecoderSlot *a5 = zfl_voip_audio_pool_select(&apool, 5, 5ULL, mock_audio_dispose, NULL);
    assert(a5 == a2 && g_audio_disposed_count == 1 && g_last_audio_disposed_key == 2ULL);
    assert(zfl_voip_audio_pool_select(&apool, 6, 6ULL, mock_audio_dispose, NULL));
    assert(g_audio_disposed_count == 4);
    zfl_voip_audio_pool_reset(&apool, mock_audio_dispose, NULL);
    assert(g_audio_disposed_count == 4);
    return 0;
}
'''


class VoipP0ContractsTest(unittest.TestCase):
    def run_decoder_contract(self, header=None):
        with tempfile.TemporaryDirectory(prefix="zfl-voip-p0-") as td:
            c_file = Path(td) / "test_voip.c"
            exe = Path(td) / "test_voip"
            c_file.write_text(C_TEST)
            if header is not None:
                (Path(td) / "ZFLLifecycle.h").write_text(header)
            subprocess.run(
                [
                    "cc",
                    "-std=c99",
                    "-Wall",
                    "-Wextra",
                    "-Werror",
                    "-I",
                    str(ROOT / "native/ui"),
                    str(c_file),
                    "-o",
                    str(exe),
                ],
                check=True,
            )
            return subprocess.run([str(exe)], cwd=td, capture_output=True, text=True)

    def test_c99_voip_state_and_decoder_pool(self):
        run = self.run_decoder_contract()
        self.assertEqual(run.returncode, 0, run.stderr)

    def test_generation_disposal_mutations_fail_at_ownership_assertions(self):
        header = (ROOT / "native/ui/ZFLLifecycle.h").read_text()
        for original, replacement, assertion in (
            ("zfl_voip_slot_clear(&pool->slots[i], dispose_fn, ctx);",
             "(void)dispose_fn; zfl_voip_slot_clear(&pool->slots[i], NULL, ctx);", "g_disposed_count == 4"),
            ("dispose_fn(slot, ctx);", "dispose_fn(slot, ctx); dispose_fn(slot, ctx);", "slot->vt_dec"),
        ):
            with self.subTest(assertion=assertion):
                self.assertIn(original, header)
                run = self.run_decoder_contract(header.replace(original, replacement, 1))
                self.assertNotEqual(run.returncode, 0)
                self.assertIn(assertion, run.stderr)

    def test_p01_p02_p03_source_invariants(self):
        rs = (ROOT / "native/abi/zfl_live.rs").read_text()
        m = (ROOT / "native/ui/ZFLLiveBackend.m").read_text()

        # P0-1: No conflated st==3 == Connected
        self.assertNotIn('if(st==3){_stateLbl.text=@"Connected"', m)
        self.assertIn("ZFL_VOIP_ACTIVE", m)
        self.assertIn("ZFL_VOIP_CONNECTING", m)
        self.assertIn("zfl_voip_transition_valid", m)
        self.assertIn("voip_transition_valid", rs)

        # P0-2: Refcounted bridge + zero raw self bridge + zero RT KVC + pool
        self.assertNotIn("(__bridge void*)self", m)
        self.assertIn("ZFLVoipMediaBridge", m)
        self.assertIn("zfl_voip_decoder_pool_select", m)
        out_cb = m[m.index("static void ZFLVoipOutCB") : m.index("static void ZFLVoipVTEncodeCB")]
        self.assertNotIn("valueForKey:", out_cb)
        self.assertNotIn("setValue:", out_cb)

        # P0-3: Zero h.as_mut() / ptr.as_mut() / h.as_ref() on any opaque FFI handle
        self.assertEqual(re.findall(r'\b(?:h|ptr)\.as_mut\(\)', rs), [])
        self.assertEqual(re.findall(r'\b(?:h|ptr)\.as_ref\(\)', rs), [])
        self.assertIn("fn live_borrow(", rs)
        self.assertIn("fn live_register(", rs)
        self.assertIn("fn archive_borrow(", rs)

        # F2: T02/T23 VoIP runtime events, PCM fallback, and call link preview
        for ev in (
            "call_busy_offer",
            "call_audio_codec_switched",
            "call_audio_codec_fixed",
            "call_audio_stalled",
            "call_audio_silent",
            "call_group_updated",
            "_usePCMOnly",
            "Preview Info",
        ):
            self.assertIn(ev, m, f"Missing F2 VoIP wiring: {ev}")

    def test_phase2_a03_a06_fixes_present(self):
        rs = (ROOT / "native/abi/zfl_live.rs").read_text()
        m = (ROOT / "native/ui/ZFLLiveBackend.m").read_text()
        ev = (ROOT / "agy/implementation-evidence.json").read_text()

        # A06-002..016 checks
        self.assertIn("call_offer_terminated", rs)
        self.assertIn("call_offer_terminated", m)
        self.assertIn("ZFLVoipAudioDecoderPool", m)
        self.assertIn("ZFL_OPUS_MAX_FRAME_SAMPLES", m)
        self.assertIn("CMBlockBufferCopyDataBytes", m)
        self.assertNotIn("AVAudioSessionModeVoiceChat AEC", ev)
        self.assertIn("AVAudioSessionInterruptionOptionShouldResume", m)
        self.assertIn("ZFLVoipDecodeFrameTag", m)
        self.assertIn("zfl_voip_decoder_pool_lookup_epoch", m)
        self.assertIn("ZFL_VOIP_MAX_DECODER_STREAMS", m)
        self.assertNotIn("ZFL_VOIP_MAX_VIDEO_SLOTS", m)
        self.assertIn("dispatch_get_specific(kZFLVoipDecodeQKey)", m)
        self.assertIn("upsertCallHistoryEntry:", m)

        # A03-001..006 checks
        bg_fn = m[m.index("- (void)background:") : m.index("- (void)endBackground")]
        self.assertNotIn("zfl_live_reconnect_gate(1,", bg_fn)
        disc_blk = m[m.index('}else if([kind isEqual:@"disconnected"]){') : m.index('}else if([kind isEqual:@"error"]){')]
        self.assertNotIn("zfl_live_reconnect_gate(2,", disc_blk)
        self.assertIn("enqueueEngineAction:", m)
        ln_blk = m[m.index('}else if([kind isEqual:@"local_notice"]){') : m.index('}else if([kind isEqual:@"account_control_result"]){')]
        self.assertIn("observeLocalNotice:", ln_blk)
        self.assertNotIn("presentLocalNotificationNow:", ln_blk)
        ac_blk = m[m.index('}else if([kind isEqual:@"account_control_result"]){') : m.index('}else if([kind hasPrefix:@"incoming_call"]')]
        self.assertIn('[event[@"logged_out"] boolValue]', ac_blk)
        self.assertIn("resetPerAccountTransientState:", m)
        self.assertIn("DeregistrationOutcome::Confirmed", rs)

        # A03-007 + Comment 18 SMOKE-04/05 checks
        self.assertIn("drain_auth_connected", rs)
        self.assertIn("code_epoch", rs)
        pair_stage_blk = m[m.index('if([kind isEqual:@"pairing_stage"]){') : m.index('}else if([kind isEqual:@"pairing_error"]||[kind isEqual:@"terminal_fault"]){')]
        self.assertIn('else if([stage isEqual:@"pair_code_refresh"]){', pair_stage_blk)
        self.assertIn("_code=nil;_codeExpiry=nil;", pair_stage_blk)
        self.assertNotIn('[stage isEqual:@"pair_code_refresh"]&&[event[@"force_manual"]', pair_stage_blk)
        code_blk = m[m.index('}else if([kind isEqual:@"code"]){') : m.index('}else if([kind isEqual:@"group_names"]){')]
        self.assertEqual(code_blk.count("!_terminal"), 2)
        stop_blk = m[m.index('}else if([kind isEqual:@"stopped"]){') : m.index('- (void)tick:(NSTimer*)timer')]
        self.assertIn("if(existingFault.length){", stop_blk)
        self.assertNotIn("if(existingFault.length&&![event[@\"clean\"] boolValue])", stop_blk)

    def test_phase3_a04_fixes_present(self):
        rs = (ROOT / "native/abi/zfl_live.rs").read_text()
        m = (ROOT / "native/ui/ZFLLiveBackend.m").read_text()

        # A04-001..005 Rust/ObjC invariants
        self.assertIn("ArchiveMutationLog", rs)
        self.assertIn("zfl_personal_archive_mutate", m)
        self.assertIn("summarize_participant_changes", rs)
        self.assertIn("group_action_result", m)
        self.assertIn("recipient_alt", rs)
        self.assertIn("_pendingAppStateOps", m)
        self.assertIn("_unknownPrivacyDialogs", m)

        # A04-006..013 Rust/ObjC invariants
        self.assertIn("evicted_restricted", rs)
        self.assertIn("_pendingSendOps", m)
        self.assertNotIn('@"default-account"', m[m.index("- (NSString*)archiveAccountKey") : m.index("- (void)requestNotificationPermission")])
        self.assertIn("next_before_seq", rs)
        self.assertIn("zfl_personal_archive_search_ex", m)
        self.assertIn("zfl-export-%@", m)
        self.assertIn("omitted_protected", rs)

    def test_phase4_a05_fixes_present(self):
        rs = (ROOT / "native" / "abi" / "zfl_live.rs").read_text()
        m = (ROOT / "native" / "ui" / "ZFLLiveBackend.m").read_text()

        # A05-001..004: archive schema (ptv/gif/media keys), 128 MiB limit, disk headroom & reserved output, enrich mutlog
        for snippet in ("valid_archive_media", '"ptv"', '"gif_playback"', '"export_plan"', "available_disk_bytes_for_path", '"enrich"', "enriched_media"):
            self.assertIn(snippet, rs, f"Missing A05 Rust invariant: {snippet}")
        self.assertNotIn("32ULL*1024*1024", m)
        for snippet in (
            "128ULL*1024*1024",
            "_mediaReservedBytes",
            "expandEst",
            "cleanArchiveMediaFrom:",
            '@"op":@"enrich"',
        ):
            self.assertIn(snippet, m, f"Missing A05 ObjC media/archive invariant: {snippet}")

        # A05-005..006: Lottie placeholder parity + real VP8X chunk validation
        self.assertIn("unsupported_lottie_placeholder", m)
        self.assertIn("lottie_fallback_placeholder", m)
        self.assertIn('b"ANMF"', rs)

        # A05-007..008: Voice WAV chunk parser, duration limit, interruption/background cancel, waveform tail
        self.assertIn("ZFLParseWavPcm16", m)
        self.assertIn("cancelActiveVoiceCapture", m)
        self.assertIn("recordForDuration:zfl_voice_record_duration_seconds()", m)
        self.assertIn("AVAudioSessionInterruptionNotification", m)
        self.assertNotIn("wavData.bytes+44", m)

        # A05-009..012: Batch op_id correlation + valid cancel op 2, SHA-256 per-account stickers, Open-In cleanup, link_preview desc/thumb
        self.assertIn("ZFLBatchUploadTerminalNotification", m)
        self.assertIn("zfl_cancel_batch_job((uint32_t)k,zfl_live_batch_state_op)", m)
        self.assertNotIn("zfl_live_batch_state_op(5,", m)
        self.assertIn("ZFLSha256HexBytes", m)
        self.assertIn("documentInteractionControllerDidDismissOpenInMenu:", m)
        self.assertIn("didEndSendingToApplication:", m)
        self.assertIn('_mediaPreview.name=_mediaDisplayName', m)
        self.assertIn('event[@"rich"][@"thumb"]', m)

    def test_phase5_a07_fixes_present(self):
        rs = (ROOT / "native" / "abi" / "zfl_live.rs").read_text()
        db = (ROOT / "native" / "archive" / "zfl_archive_db.rs").read_text()
        m = (ROOT / "native" / "ui" / "ZFLLiveBackend.m").read_text()
        patch = (ROOT / "native" / "ui" / "patch-live-donor.py").read_text()
        bench = (ROOT / "scripts" / "t24-synthetic-benchmark.py").read_text()

        # A05-007/011 extension: cleanup_temp sweeps zfl-voice-* and zapfast-export-*
        self.assertIn('"zfl-voice-"', rs)
        self.assertIn('"zapfast-export-"', rs)

        # A07-001: loose index scan recursive CTE in dialogs()
        self.assertIn("WITH RECURSIVE routes(rt)", db)

        # A07-002 / A07-005: scoped changedDialog notifications, donor filtering, O(M+S) fetchDialogsWithCompletion, bounded TTL/cap _presenceByDialog
        self.assertIn("changedDialog:", m)
        self.assertIn("latestByDialog", m)
        self.assertIn("zfl_presence_expired(nowUptime,", m)
        self.assertIn("_presenceByDialog.count>=64", m)
        self.assertIn('![changedDlg isEqual:self.dialog.identifier]', patch)
        self.assertIn('[ck isEqual:@"presence"]', patch)

        # A07-003: offloaded coalesced diagnostics plist writes
        self.assertIn("_diagQueue", m)
        self.assertIn("flushDiagnostics", m)
        self.assertIn("_diagFlushScheduled", m)

        # A07-004: post-exec Linux VmHWM + repeated samples in T24 benchmark
        self.assertIn("/proc/self/status:VmHWM", bench)
        self.assertIn("baseline_max_rss", bench)

    def test_phase6_a09_runbook_fixes_present(self):
        import os

        rb = (ROOT / "docs" / "ssh-acceptance-runbook.md").read_text()

        # A09-001: extract exact zfl_check_no_sidecars function from runbook and test in /bin/sh and bash
        m = re.search(
            r"(zfl_check_no_sidecars\(\)\s*\{.*?\n   \})",
            rb,
            re.DOTALL,
        )
        self.assertIsNotNone(m, "Runbook missing zfl_check_no_sidecars POSIX helper")
        fn_body = m.group(1)

        def run_guard(shell_bin, data_expr):
            script = f"set -eu\n{fn_body}\nzfl_check_no_sidecars {data_expr}\n"
            return subprocess.run(
                [shell_bin, "-c", script],
                capture_output=True,
                text=True,
            )

        with tempfile.TemporaryDirectory() as tmp:
            clean_dir = Path(tmp) / "clean"
            clean_dir.mkdir()
            (clean_dir / "archive.sqlite").write_bytes(b"ok")

            wal_dir = Path(tmp) / "with_wal"
            wal_dir.mkdir()
            (wal_dir / "archive.sqlite-wal").write_bytes(b"wal")

            shm_dir = Path(tmp) / "with_shm"
            shm_dir.mkdir()
            (shm_dir / "zfl-session.sqlite-shm").write_bytes(b"shm")

            perm_dir = Path(tmp) / "perm_err"
            perm_sub = perm_dir / "sub"
            perm_sub.mkdir(parents=True)
            perm_sub.chmod(0o000)
            try:
                missing_dir = Path(tmp) / "does_not_exist"
                for sh in ("/bin/sh", "bash"):
                    self.assertEqual(run_guard(sh, f'"{clean_dir}"').returncode, 0, f"{sh} clean_dir")
                    self.assertNotEqual(run_guard(sh, f'"{wal_dir}"').returncode, 0, f"{sh} wal_dir")
                    self.assertNotEqual(run_guard(sh, f'"{shm_dir}"').returncode, 0, f"{sh} shm_dir")
                    self.assertNotEqual(run_guard(sh, f'"{missing_dir}"').returncode, 0, f"{sh} missing_dir")
                    self.assertNotEqual(run_guard(sh, '"$UNSET_DATA_DIR"').returncode, 0, f"{sh} unset")
                    self.assertNotEqual(run_guard(sh, '"relative/path"').returncode, 0, f"{sh} relative")
                    if os.geteuid() != 0:
                        self.assertNotEqual(run_guard(sh, f'"{perm_dir}"').returncode, 0, f"{sh} find perm_err")
            finally:
                perm_sub.chmod(0o700)

        # A09-002: exact container/Keychain paths and prohibition on uninstalling personal container
        self.assertIn("Library/Application Support/ZapFastArchiveV1/", rb)
        self.assertIn("Library/Application Support/.zfl-archive-anchor-v3/anchor-v4-<hex8>.bin", rb)
        self.assertIn("Library/Application Support/ZapFastSession/", rb)
        self.assertIn("NSURLIsExcludedFromBackupKey", rb)
        self.assertIn("kSecAttrAccessibleWhenUnlockedThisDeviceOnly", rb)
        self.assertNotIn("Documents/ZapFastArchiveV1", rb)
        self.assertIn("NEVER uninstall a personal installation", rb)
        self.assertIn("RECOVERY_BLOCKED", rb)

        # A09-003: cold-start order, p7-ssh-status.py CLI invocation, and separate RSS report
        self.assertIn("scripts/p7-ssh-status.py prepare", rb)
        self.assertIn("scripts/p7-ssh-status.py verify", rb)
        self.assertIn("BEFORE cold-launching", rb)
        self.assertIn("zfl-preview-report.plist", rb)


if __name__ == "__main__":
    unittest.main()
