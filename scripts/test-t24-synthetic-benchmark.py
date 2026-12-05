#!/usr/bin/env python3
"""Verify that T24 observes resident allocations inside the workload process."""
import json
from pathlib import Path
import subprocess
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]


class SyntheticRSS(unittest.TestCase):
    def test_post_exec_measurement_and_allocation_control(self):
        report = json.loads(subprocess.check_output(
            [sys.executable, ROOT / "scripts/t24-synthetic-benchmark.py"], text=True
        ))
        self.assertEqual(report["rss_source"], "/proc/self/status:VmHWM")
        self.assertEqual(len(report["workload_max_rss_samples"]), 5)
        light, heavy = report["launcher_controls"]
        for sample in (light, heavy):
            self.assertGreaterEqual(sample["peak_kib"], sample["before_rss_kib"])
            self.assertGreaterEqual(sample["after_rss_kib"] - sample["before_rss_kib"], 6144)
        self.assertLess(abs(heavy["peak_kib"] - light["peak_kib"]), 4096)
        self.assertEqual(report["ipad2_a5_physical_metrics"]["status"], "pending_physical_t26")


if __name__ == "__main__":
    unittest.main()
