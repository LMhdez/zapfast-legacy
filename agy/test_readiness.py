"""Offline guard tests; no GitHub, device, or account operations."""
import copy
import unittest
from validate_readiness import IDS, META, PREFIX, load, transition, validate

BASE = "a" * 40
REF = PREFIX + "blob/" + BASE + "/docs/evidence.md"
def lookup(sha, path=None):
    return sha == BASE and path in (None, "docs/evidence.md")

def state(n=3):
    return dict(META, baseline=BASE, decision="NO-GO",
                next_step=IDS[n] if n < len(IDS) else None,
                observed_blockers=[],
                steps=[dict(id=k, status="PASS" if i < n else "PENDING",
                            evidence=[REF] if i < n else []) for i, k in enumerate(IDS)])

class Guard(unittest.TestCase):
    def test_valid(self):
        self.assertEqual(validate(state(), lookup), "G0.4")
    def test_order(self):
        s = state()
        s["steps"][4].update(status="PASS", evidence=[REF])
        with self.assertRaises(ValueError): validate(s, lookup)
    def test_missing_evidence(self):
        s = state()
        s["steps"][0]["evidence"] = []
        with self.assertRaises(ValueError): validate(s, lookup)
    def test_floating_or_nonexistent_evidence(self):
        for ref in (PREFIX+"blob/main/docs/evidence.md", PREFIX+"actions/runs/123",
                    PREFIX+"blob/"+BASE+"/docs/missing.md", PREFIX+"commit/"+"b"*40):
            s = state()
            s["steps"][0]["evidence"] = [ref]
            with self.subTest(ref=ref), self.assertRaises(ValueError): validate(s, lookup)
    def test_next(self):
        s = state()
        s["next_step"] = "G1.1"
        with self.assertRaises(ValueError): validate(s, lookup)
    def test_inventory(self):
        for mutate in (lambda s: s["steps"].pop(), lambda s: s["steps"].reverse(),
                       lambda s: s["steps"].append(s["steps"][0])):
            s = state()
            mutate(s)
            with self.assertRaises(ValueError): validate(s, lookup)
    def test_invalid_go(self):
        s = state()
        s["decision"] = "GO"
        with self.assertRaises(ValueError): validate(s, lookup)
    def test_terminal_go(self):
        s = state(len(IDS))
        s["decision"] = "GO"
        self.assertIsNone(validate(s, lookup))
        s["observed_blockers"] = ["unresolved"]
        with self.assertRaises(ValueError): validate(s, lookup)
    def test_one_step_transition(self):
        self.assertEqual(transition(state(), state(4), lookup), "G1.1")
    def test_two_step_transition(self):
        with self.assertRaises(ValueError): transition(state(), state(5), lookup)
    def test_rewrite_pass(self):
        s = state(4)
        s["steps"][0]["evidence"] += [PREFIX+"pull/3"]
        with self.assertRaises(ValueError): transition(state(), s, lookup)
    def test_baseline(self):
        s = state(4)
        s["baseline"] = "b"*40
        with self.assertRaises(ValueError): transition(state(), s, lambda *args: True)
    def test_blocker(self):
        s = state()
        s["steps"][3].update(status="BLOCKED", reason="missing test output")
        self.assertEqual(transition(state(), s, lookup), "G0.4")
        with self.assertRaises(ValueError): transition(s, state(), lookup)
        s["steps"][3]["reason"] = ""
        with self.assertRaises(ValueError): validate(s, lookup)
    def test_duplicate_json_key(self):
        with self.assertRaises(ValueError): load('{"decision":"NO-GO","decision":"GO"}')
    def test_noop(self):
        self.assertEqual(transition(state(), copy.deepcopy(state()), lookup), "G0.4")
    def test_no_future_blocker(self):
        s = state()
        s["steps"][4].update(status="BLOCKED", reason="future")
        with self.assertRaises(ValueError): validate(s, lookup)
    def test_repo_offline_engineering_evidence_has_no_duplicate_keys(self):
        from pathlib import Path
        root = Path(__file__).resolve().parents[1]
        data = load((root / "agy" / "offline-engineering-evidence.json").read_text())
        self.assertIn("starting_commit", data)

if __name__ == "__main__":
    unittest.main()
