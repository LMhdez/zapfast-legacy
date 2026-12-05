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

static void mock_dispose(ZFLVoipDecoderSlot *slot, void *ctx) {
    (void)ctx;
    g_disposed_count++;
    g_last_disposed_pid = slot->pid;
    slot->vt_dec = NULL;
    slot->fmt_desc = NULL;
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

    // 5th participant evicts LRU (pid=202) and invokes mock_dispose
    ZFLVoipDecoderSlot *s5 = zfl_voip_decoder_pool_select(&pool, 10, 505, mock_dispose, NULL);
    assert(s5 == s2);
    assert(g_disposed_count == 1 && g_last_disposed_pid == 202);
    assert(s5->pid == 505 && s5->waiting_for_idr == true && s5->vt_dec == NULL);
    // pid=101 remains intact
    assert(s1->pid == 101 && s1->vt_dec == (void *)0x1111 && !s1->waiting_for_idr);

    // 3. Generation rollover disposes remaining active slots and resets waiting_for_idr
    g_disposed_count = 0;
    ZFLVoipDecoderSlot *new_s1 = zfl_voip_decoder_pool_select(&pool, 11, 101, mock_dispose, NULL);
    assert(new_s1 != NULL);
    assert(g_disposed_count == 3); // s1(101), s3(303), s4(404) had non-null handles
    assert(new_s1->generation == 11 && new_s1->waiting_for_idr == true && new_s1->vt_dec == NULL);

    zfl_voip_decoder_pool_reset(&pool, mock_dispose, NULL);
    return 0;
}
'''


class VoipP0ContractsTest(unittest.TestCase):
    def test_c99_voip_state_and_decoder_pool(self):
        with tempfile.TemporaryDirectory(prefix="zfl-voip-p0-") as td:
            c_file = Path(td) / "test_voip.c"
            exe = Path(td) / "test_voip"
            c_file.write_text(C_TEST)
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
            subprocess.run([str(exe)], check=True)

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


if __name__ == "__main__":
    unittest.main()
