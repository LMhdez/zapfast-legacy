#!/usr/bin/env python3
"""T24 deterministic synthetic host workload harness (no fabricated A5 physical metrics)."""
import json
import resource
import subprocess
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

SYNTHETIC_WORKLOAD_C = r'''
#include "ZFLLifecycle.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static void noop_dispose(ZFLVoipDecoderSlot *s, void *ctx) {
    (void)ctx;
    s->vt_dec = NULL;
    s->fmt_desc = NULL;
}

int main(void) {
    ZFLVoipDecoderPool pool;
    memset(&pool, 0, sizeof(pool));
    uint8_t sps[32] = {0x67, 0x42, 0xe0, 0x1e};
    uint8_t pps[16] = {0x68, 0xce, 0x38, 0x80};
    bool changed = false;
    for (uint32_t i = 0; i < 10000; i++) {
        uint32_t pid = (i % 6) + 1;
        ZFLVoipDecoderSlot *slot = zfl_voip_decoder_pool_select(&pool, 1, pid, noop_dispose, NULL);
        if (!slot) return 1;
        zfl_voip_decoder_slot_update_params(slot, sps, sizeof(sps), pps, sizeof(pps), &changed);
        if (!zfl_voip_transition_valid(ZFL_VOIP_CONNECTING, ZFL_VOIP_ACTIVE)) return 2;
    }
    zfl_voip_decoder_pool_reset(&pool, noop_dispose, NULL);
    return 0;
}
'''


def main():
    t0 = time.monotonic()
    with tempfile.TemporaryDirectory(prefix="zfl-t24-bench-") as td:
        src = Path(td) / "bench.c"
        exe = Path(td) / "bench"
        src.write_text(SYNTHETIC_WORKLOAD_C)
        subprocess.run(
            ["cc", "-O2", "-std=c99", "-I", str(ROOT / "native/ui"), str(src), "-o", str(exe)],
            check=True,
        )
        t_run0 = time.monotonic()
        subprocess.run([str(exe)], check=True)
        c_elapsed_ms = round((time.monotonic() - t_run0) * 1000.0, 3)

    ru = resource.getrusage(resource.RUSAGE_CHILDREN)
    report = {
        "schema": 1,
        "scope": "synthetic_host_x86_64_only",
        "c_voip_pool_10k_iterations_ms": c_elapsed_ms,
        "child_max_rss_kib": int(ru.ru_maxrss),
        "total_elapsed_ms": round((time.monotonic() - t0) * 1000.0, 3),
        "ipad2_a5_physical_metrics": {
            "status": "pending_physical_t26",
            "startup_rss_bytes": None,
            "connected_rss_bytes": None,
            "voip_call_rss_bytes": None,
            "h264_fps_observed": None,
            "cpu_percent_sustained": None,
            "collection_method": "ZFLDemoRSS() in Docs/zfl-preview-report.plist + read-only SSH collector",
        },
    }
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
