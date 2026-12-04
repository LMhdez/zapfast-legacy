import copy,json,unittest
from pathlib import Path
from validate_backlog import validate
ROOT=Path(__file__).resolve().parents[1]
class Backlog(unittest.TestCase):
    def setUp(self): self.data=json.loads((ROOT/"agy/backlog.json").read_text())
    def test_complete(self): self.assertEqual(validate(self.data),(31,88))
    def test_missing_trace(self):
        self.data["tasks"][0]["trace"].pop()
        with self.assertRaises(ValueError): validate(self.data)
    def test_changed_criterion(self):
        self.data["rows"]["MED-02"]["acceptance"]="skip"
        with self.assertRaises(ValueError): validate(self.data)
    def test_forward_dependency(self):
        self.data["tasks"][0]["depends"]=["T26"]
        with self.assertRaises(ValueError): validate(self.data)
    def test_fake_pass(self):
        self.data["tasks"][0]["state"]="PASS"
        with self.assertRaises(ValueError): validate(self.data)
    def test_hardening_early(self):
        self.data["tasks"][-5]["depends"]=["T01"]
        with self.assertRaises(ValueError): validate(self.data)
    def test_missing_call_feasibility(self):
        t=next(x for x in self.data["tasks"] if x["id"]=="T23")
        t["depends"].remove("T02")
        with self.assertRaises(ValueError): validate(self.data)
    def test_pin_changed(self):
        self.data["upstreams"]["engine"]["sha"]="0"*40
        with self.assertRaises(ValueError): validate(self.data)
