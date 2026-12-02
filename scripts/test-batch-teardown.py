#!/usr/bin/env python3
"""Exercise the actual batch headless try/finally using only local stubs."""
import ast
import contextlib
import io
import json
from pathlib import Path
import shlex
import sys
from types import SimpleNamespace
import unittest

SOURCE = Path(__file__).with_name("batch-canary.py")
TREE = ast.parse(SOURCE.read_text(), filename=str(SOURCE))
HEADLESS, = [n for n in TREE.body if isinstance(n, ast.If)
             and ast.unparse(n.test) == "a.headless"]
TEARDOWN, = [n for n in HEADLESS.body if isinstance(n, ast.Try)]
CODE = compile(ast.Module(body=[TEARDOWN], type_ignores=[]), str(SOURCE), "exec")

class OriginalError(Exception):
    pass

class SleepError(Exception):
    pass

class BatchTeardown(unittest.TestCase):
    def exercise(self, phase=None, sleep_fails=False):
        calls = []
        reports = iter([None, {"started_at": 100, "launch_pid": 123,
            "active": True, "presentation_contract": True, "connected": 0,
            "submitted": 0, "inbound_text": 0, "inbound_media": 0}])
        def verify(*args):
            if phase == "before": raise OriginalError("before")
        def remote(command, **kwargs):
            if command.startswith("uiopen "):
                calls.append("launch")
                if phase == "launch": raise OriginalError("launch")
            elif command.startswith("kill -0 "):
                calls.append("process")
            else:
                raise AssertionError("Unexpected remote action")
        def report(path):
            value = next(reports)
            if value and phase == "report": raise OriginalError("report")
            return value
        def sleep(binary):
            self.assertEqual(binary, b"fixture")
            calls.append("sleep")
            if sleep_fails: raise SleepError("cleanup")
        def require(ok, msg):
            if not ok: raise AssertionError(msg)
        env = dict(candidates=[("ZapFastPreview", "fixture", b"", "sha")],
            inventory=lambda: {"fixture": []}, verify_installed=verify,
            data_root=lambda bid: "/fixture", safe_report=report,
            read_remote=lambda *a: b"100", remote=remote, require=require,
            q=shlex.quote, SCHEMES={"ZapFastPreview": "fixture"},
            time=SimpleNamespace(monotonic=lambda: 0, sleep=lambda _: None),
            sys=sys, json=json, ns={"sleep_display": sleep},
            sleep_binary=b"fixture", attempted=False)
        error = None
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            try:
                exec(CODE, env)
            except (OriginalError, SleepError) as exc:
                error = exc
        return calls, error

    def test_success(self):
        calls, error = self.exercise()
        self.assertEqual(calls, ["launch", "process", "sleep"])
        self.assertIsNone(error)

    def test_prelaunch_failure(self):
        calls, error = self.exercise("before")
        self.assertEqual(calls, [])
        self.assertIsInstance(error, OriginalError)

    def test_launch_failure(self):
        calls, error = self.exercise("launch")
        self.assertEqual(calls, ["launch", "sleep"])
        self.assertIsInstance(error, OriginalError)

    def test_report_failure(self):
        calls, error = self.exercise("report")
        self.assertEqual(calls, ["launch", "sleep"])
        self.assertIsInstance(error, OriginalError)

    def test_cleanup_failure(self):
        calls, error = self.exercise(sleep_fails=True)
        self.assertEqual(calls, ["launch", "process", "sleep"])
        self.assertIsInstance(error, SleepError)

    def test_original_error_preserved(self):
        calls, error = self.exercise("launch", sleep_fails=True)
        self.assertEqual(calls, ["launch", "sleep"])
        self.assertIsInstance(error, OriginalError)

    def test_preparation_before_launch(self):
        prepare = [i for i,n in enumerate(HEADLESS.body)
                   if isinstance(n, ast.Assign)
                   and any(isinstance(t, ast.Name) and t.id == "sleep_binary"
                           for t in n.targets)]
        self.assertEqual(len(prepare), 1)
        self.assertLess(prepare[0], HEADLESS.body.index(TEARDOWN))
        self.assertIn("existing Preview session", ast.unparse(HEADLESS))
        self.assertTrue(TEARDOWN.finalbody)

if __name__ == "__main__":
    unittest.main(verbosity=2)
