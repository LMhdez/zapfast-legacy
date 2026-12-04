import copy,json,unittest
from pathlib import Path
from validate_residual import validate
ROOT=Path(__file__).resolve().parents[1]
class Residual(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.seed=json.loads((ROOT/"agy/residual.json").read_text())
        cls.backlog=json.loads((ROOT/"agy/backlog.json").read_text())
    def setUp(self): self.d=copy.deepcopy(self.seed)
    def reject(self):
        with self.assertRaises(ValueError): validate(self.d,self.backlog)
    def test_exact(self): self.assertEqual(validate(self.d,self.backlog),(88,31))
    def test_go_backlog_tampered(self):
        if self.backlog["launch_sha"] is None: self.skipTest("candidate has no GO pin")
        changed=copy.deepcopy(self.backlog); changed["tasks"][0]["action"]+=" unauthorized"
        with self.assertRaises(ValueError): validate(self.d,changed)
    def test_go_backlog_wrong_pin(self):
        if self.backlog["launch_sha"] is None: self.skipTest("candidate has no GO pin")
        changed=copy.deepcopy(self.backlog); changed["launch_sha"]="0"*40
        with self.assertRaises(ValueError): validate(self.d,changed)
    def test_missing_row(self): del self.d["rows"]["MED-02"]; self.reject()
    def test_criterion(self): self.d["rows"]["MED-02"]["criterion"]["acceptance"]="skip"; self.reject()
    def test_line(self): self.d["rows"]["MED-02"]["criterion"]["line"]+=1; self.reject()
    def test_source_blob(self): self.d["rows"]["MED-02"]["source_refs"][0]["blob"]="0"*40; self.reject()
    def test_scope(self): self.d["rows"]["EXTRA-11"]["scope"]="F"; self.reject()
    def test_fake_pass(self): self.d["rows"]["P0-01"]["acceptance_status"]="PASS"; self.reject()
    def test_fake_fallback(self): self.d["rows"]["EXTRA-08"]["state"]="IMPLEMENTED_SCOPED"; self.reject()
    def test_call_disposition(self): self.d["tasks"][1]["disposition"]="VERIFY_EXISTING"; self.reject()
    def test_task_dependency(self): self.d["tasks"][22]["depends"].remove("T02"); self.reject()
    def test_hardening(self): self.d["rows"]["P8-FINAL-04"]["state"]="DEFERRED_MANDATORY"; self.reject()
    def test_missing_adr(self): next(t for t in self.d["tasks"] if t["id"]=="T20")["constraints"]=[]; self.reject()
    def test_evidence_promotion(self): self.d["rows"]["P0-01"]["evidence"][0]["role"]="FINAL_ACCEPTANCE"; self.reject()
    def test_unknown_evidence(self): self.d["rows"]["P0-01"]["evidence"][0]["key"]="invented"; self.reject()
    def test_unscoped_proposal(self): self.d["rows"]["P0-01"]["evidence"][0]["key"]="adr6"; self.reject()
    def test_wrong_task(self): self.d["rows"]["P0-01"]["task"]="T02"; self.reject()
