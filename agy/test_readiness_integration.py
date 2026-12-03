"""Exercise the actual CLI and Git object/criteria checks in isolated repositories."""
import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from validate_readiness import ROOT, PROTECTED, STATE, PLAN, IDS, META, PREFIX

class RealGitGuard(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.git("init", "-q")
        self.git("config", "user.name", "Synthetic guard fixture")
        self.git("config", "user.email", "fixture@example.invalid")
        for name in PROTECTED:
            destination = self.root / name
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / name, destination)
        self.base = self.commit("fixture baseline")
        self.ref = PREFIX + "blob/" + self.base + "/" + PLAN
        self.state = dict(META, baseline=self.base, decision="NO-GO",
                          next_step=IDS[3], observed_blockers=[],
                          steps=[dict(id=k, status="PASS" if i < 3 else "PENDING",
                                      evidence=[self.ref] if i < 3 else [])
                                 for i, k in enumerate(IDS)])
        self.save()
        self.previous = self.commit("fixture previous ledger")
    def git(self, *args):
        return subprocess.check_output(["git", *args], cwd=self.root, text=True,
                                       stderr=subprocess.STDOUT).strip()
    def commit(self, msg):
        self.git("add", ".")
        self.git("commit", "-qm", msg)
        return self.git("rev-parse", "HEAD")
    def save(self):
        (self.root / STATE).write_text(json.dumps(self.state) + "\n")
    def guard(self):
        return subprocess.run([sys.executable, str(self.root / "agy/validate_readiness.py"),
                               "--previous", self.previous], cwd=self.root,
                              text=True, capture_output=True, check=False)
    def test_real_valid_advance(self):
        self.state["steps"][3].update(status="PASS", evidence=[self.ref])
        self.state["next_step"] = IDS[4]
        self.save()
        self.commit("advance exactly one step")
        result = self.guard()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("next=G1.1", result.stdout)
    def test_real_changed_criteria(self):
        with (self.root / PLAN).open("a") as f:
            f.write("\nUnauthorized alteration of acceptance criteria.\n")
        self.commit("alter plan")
        result = self.guard()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("protected file changed: " + PLAN, result.stdout)
    def test_real_changed_guard_tests(self):
        name = "agy/test_readiness.py"
        with (self.root / name).open("a") as f:
            f.write("\n# unauthorized alteration\n")
        self.commit("alter protected test")
        result = self.guard()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("protected file changed: " + name, result.stdout)
    def test_real_missing_blob(self):
        self.state["steps"][3].update(status="PASS",
            evidence=[PREFIX + "blob/" + self.base + "/nonexistent.md"])
        self.state["next_step"] = IDS[4]
        self.save()
        self.commit("claim nonexistent evidence")
        result = self.guard()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("FAIL: readiness guard", result.stdout)

if __name__ == "__main__":
    unittest.main()
