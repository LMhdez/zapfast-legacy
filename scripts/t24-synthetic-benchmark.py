#!/usr/bin/env python3
"""T24 synthetic Linux host workload with post-exec resident accounting."""
import json
import platform
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

SYNTHETIC_WORKLOAD_C = r'''
#define _POSIX_C_SOURCE 200809L
#include "ZFLLifecycle.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

static int read_rss(long *rss, long *peak) {
    FILE *status = fopen("/proc/self/status", "r");
    if (!status) return 0;
    char line[256];
    *rss = *peak = -1;
    while (fgets(line, sizeof(line), status)) {
        if (sscanf(line, "VmRSS: %ld kB", rss) == 1) continue;
        if (sscanf(line, "VmHWM: %ld kB", peak) == 1) continue;
    }
    fclose(status);
    return *rss >= 0 && *peak >= *rss;
}

static void noop_dispose(ZFLVoipDecoderSlot *s, void *ctx) {
    (void)ctx;
    s->vt_dec = NULL;
    s->fmt_desc = NULL;
}

int main(int argc, char **argv) {
    (void)argv;
    long before_rss, before_peak, after_rss, peak;
    struct timespec start, end;
    if (!read_rss(&before_rss, &before_peak) || clock_gettime(CLOCK_MONOTONIC, &start)) return 3;
    unsigned char *allocation = NULL;
    if (argc > 1) {
        long page = sysconf(_SC_PAGESIZE);
        size_t bytes = 8 * 1024 * 1024;
        allocation = malloc(bytes);
        if (!allocation || page <= 0) return 4;
        volatile unsigned char *resident = allocation;
        for (size_t offset = 0; offset < bytes; offset += (size_t)page) resident[offset] = 1;
    } else {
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
    }
    if (clock_gettime(CLOCK_MONOTONIC, &end) || !read_rss(&after_rss, &peak)) return 5;
    double ms = (end.tv_sec - start.tv_sec) * 1000.0 + (end.tv_nsec - start.tv_nsec) / 1000000.0;
    printf("%.3f %ld %ld %ld %ld\n", ms, before_rss, before_peak, after_rss, peak);
    free(allocation);
    return 0;
}
'''


def main():
    if sys.platform != "linux":
        raise SystemExit("T24 host resident accounting requires Linux /proc")
    t0 = time.monotonic()
    with tempfile.TemporaryDirectory(prefix="zfl-t24-bench-") as td:
        src = Path(td) / "bench.c"
        exe = Path(td) / "bench"
        src.write_text(SYNTHETIC_WORKLOAD_C)
        subprocess.run(
            ["cc", "-O2", "-std=c99", "-I", str(ROOT / "native/ui"), str(src), "-o", str(exe)],
            check=True,
        )
        samples = [measure([exe]) for _ in range(5)]
        light = measure([exe, "--allocation-control"])
        heavy = measure([
            sys.executable, "-c",
            "import subprocess, sys\nresident = b'x' * (32 * 1024 * 1024)\n"
            "subprocess.run(sys.argv[1:], check=True)\nassert resident[-1] == 120",
            exe, "--allocation-control",
        ])
    for control in (light, heavy):
        if control["after_rss_kib"] - control["before_rss_kib"] < 6144:
            raise RuntimeError(f"8 MiB allocation was not observed: {control}")
    if abs(heavy["peak_kib"] - light["peak_kib"]) >= 4096:
        raise RuntimeError(f"workload peak reflects launcher RSS: {light}, {heavy}")

    samples_ms = [sample["elapsed_ms"] for sample in samples]
    rss_samples = [sample["peak_kib"] for sample in samples]
    median_ms = round(statistics.median(samples_ms), 3)
    report = {
        "schema": 2,
        "scope": "synthetic_linux_host_only",
        "platform": platform.platform(),
        "rss_unit": "KiB",
        "rss_source": "/proc/self/status:VmHWM",
        "c_voip_pool_10k_iterations_ms": median_ms,
        "samples_ms": samples_ms,
        "baseline_max_rss": int(statistics.median(sample["before_peak_kib"] for sample in samples)),
        "workload_max_rss_samples": rss_samples,
        "workload_max_rss_median": int(statistics.median(rss_samples)),
        "workload_samples": samples,
        "launcher_controls": [light, heavy],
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


def measure(command):
    elapsed, before_rss, before_peak, after_rss, peak = subprocess.check_output(command, text=True).split()
    return {
        "elapsed_ms": float(elapsed),
        "before_rss_kib": int(before_rss),
        "before_peak_kib": int(before_peak),
        "after_rss_kib": int(after_rss),
        "peak_kib": int(peak),
    }


if __name__ == "__main__":
    main()
