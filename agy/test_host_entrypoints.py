"""Runner contracts; tests use synthetic files and never contact services."""
import importlib.util
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("host_regression", ROOT / "scripts/host-regression.py")
h = importlib.util.module_from_spec(spec)
spec.loader.exec_module(h)

class HostEntry(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        (self.root / "scripts").mkdir()
        for name in h.CURRENT_REQUIRED:
            (self.root / "scripts" / name).write_text("pass\n")
    def test_inventory_all_and_new(self):
        (self.root / "scripts/test-new.py").write_text("pass\n")
        self.assertEqual(len(h.inventory(self.root)), 14)
        self.assertEqual([p.name for p in h.inventory(self.root)], sorted((*h.CURRENT_REQUIRED, "test-new.py")))
    def test_required_missing(self):
        (self.root / "scripts/test-p69-media-package.py").unlink()
        with self.assertRaisesRegex(RuntimeError, "missing required tests"):
            h.inventory(self.root)
    def test_each_p7_required(self):
        for name in set(h.CURRENT_REQUIRED) - set(h.REQUIRED):
            with self.subTest(name=name):
                path = self.root / "scripts" / name
                path.unlink()
                with self.assertRaisesRegex(RuntimeError, "missing required tests"):
                    h.inventory(self.root)
                path.write_text("pass\n")
    def test_historical_syntax_inventory_does_not_require_future_p7(self):
        for name in set(h.CURRENT_REQUIRED) - set(h.REQUIRED):
            (self.root / "scripts" / name).unlink()
        for name in ("batch-canary.py", "display-sleep.py", "ui-launch-retry.py", "preview-recovery-example.py"):
            (self.root / "scripts" / name).write_text("pass\n")
        self.assertTrue(h.syntax_paths(self.root, baseline=True))
        with self.assertRaisesRegex(RuntimeError, "missing syntax inventory"):
            h.syntax_paths(self.root)
    def test_baseline_requires_exact_sha(self):
        with patch.object(h, "revision", return_value="b"*40):
            with self.assertRaisesRegex(RuntimeError, "exact baseline"):
                h.inventory(self.root, True)
    def test_baseline_audit_only(self):
        (self.root / "scripts/test-p69-media-package.py").unlink()
        for name in set(h.CURRENT_REQUIRED) - set(h.REQUIRED):
            (self.root / "scripts" / name).unlink()
        with patch.object(h, "revision", return_value=h.BASELINE), patch.object(h, "run") as run:
            self.assertEqual(len(h.inventory(self.root, True)), 7)
            self.assertEqual(run.call_count, 2)
    def test_symlink_rejected(self):
        (self.root / "scripts/test-new.py").symlink_to(self.root / "scripts/test-archive-sql.py")
        with self.assertRaisesRegex(RuntimeError, "invalid test path"):
            h.inventory(self.root)
    def test_failure_propagates(self):
        (self.root / "scripts/test-failing.py").write_text("raise SystemExit(7)\n")
        with self.assertRaises(h.subprocess.CalledProcessError):
            h.run([h.sys.executable, self.root / "scripts/test-failing.py"], self.root)
    def test_workflow_block_unique(self):
        text = "      - name: example\n        run: |\n          echo test\n      - run: echo another\n"
        self.assertEqual(h.block(text, "example"), "echo test\n")
        with self.assertRaisesRegex(RuntimeError, "ambiguous"):
            h.block(text + text, "example")
    def test_no_missing_workflow_step(self):
        with self.assertRaises(RuntimeError):
            h.block("      - name: example\n      - run: echo another\n", "example")
    def test_exact_equivalence_on_prep_baseline(self):
        h.verify_equivalence(ROOT)
    def test_changed_command_rejected(self):
        workflow = self.root / h.WORKFLOW
        workflow.parent.mkdir(parents=True)
        workflow.write_text((ROOT / h.WORKFLOW).read_text().replace("--nocapture", "--ignored", 1))
        with self.assertRaisesRegex(RuntimeError, "differs from existing workflow"):
            h.verify_equivalence(self.root)

if __name__ == "__main__":
    unittest.main()
