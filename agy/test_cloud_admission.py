"""R3 integration fixtures: real private receipt, journal, replay and quota boundaries."""
import json
from pathlib import Path
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch
from datetime import datetime,timezone,timedelta
import checkpoint as c
import cloud_budget as b

class Admission(unittest.TestCase):
    def setUp(self):
        t=tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.d=Path(t.name)
        self.go="c"*40
        self.tip=c.head()  # actual local git object for the unmocked ancestry predicate
        self.control={"branch":"implementation/agy-oneshot","model":"fixture","effort":"high"}
        self.backlog=c.read_json(c.ROOT/"agy/backlog.json")
        self.state=dict(schema=1,launch=self.tip,go_ref=self.go,
                        backlog_sha256=c.digest(c.canonical(self.backlog)),records=[],tip=self.tip)
        c.write_state(self.d,self.state)
        self.now=datetime.now(timezone.utc)
        self.obs=dict(schema=1,observed_at=self.now.isoformat(),model="fixture",effort="high",
                      source="cloud-ui",window_remaining_seconds=9000,weekly_available=True,
                      window_available=True,reserve_seconds=2400,reserve_basis="fixture",
                      quota_reserve_confirmed=True)
        self.receipt=b.admission_path(self.d,self.go,self.tip,"T01")
        for name,value in (("head",self.tip),("ancestor",True)):
            p=patch.object(c,name,return_value=value);p.start();self.addCleanup(p.stop)
        p=patch.object(c.cloud,"task_context",return_value={});p.start();self.addCleanup(p.stop)
    def quota(self):
        path=self.d/"quota.json"
        if path.exists():path.unlink()
        c.write_new(path,c.canonical(self.obs))
    def action(self,name):
        return c.run_action(SimpleNamespace(action=name,go_ref=self.go,hardening_authorized=False,
                            record=self.d/"record.json",test=None),self.d,self.tip,self.backlog,self.control,{})
    def blocked_record(self):
        log=self.d/"failure.log"
        c.write_new(log,b"synthetic failure")
        info=dict(file=log.name,sha256=c.digest(log.read_bytes()),commit=self.tip,
                  kind="blocker",exit_code=1,command="fixture")
        rec=dict(task="T01",status="BLOCKED",commit=self.tip,previous=self.tip,
                 at=self.now.isoformat(),red=None,fast=None,evidence={"blocker":info},
                 reason="fixture failure",attempts=1,hardening=False)
        c.write_new(self.d/"record.json",c.canonical(rec))
    def test_record_without_admission(self):
        self.blocked_record()
        with self.assertRaises(OSError):self.action("record")
        self.assertEqual(c.read_json(self.d/"journal.json"),self.state)
    def test_denial_creates_no_receipt(self):
        self.obs["weekly_available"]=False;self.quota()
        self.assertEqual(self.action("next"),0)
        self.assertFalse(self.receipt.exists())
        self.blocked_record()
        with self.assertRaises(OSError):self.action("record")
    def test_stale_creates_no_receipt(self):
        self.obs["observed_at"]=(self.now-timedelta(seconds=301)).isoformat();self.quota()
        with self.assertRaisesRegex(ValueError,"stale"):self.action("next")
        self.assertFalse(self.receipt.exists())
    def test_repeated_next_and_handoff_without_current_quota(self):
        self.quota();self.action("next")
        original=self.receipt.read_bytes()
        self.action("next")
        self.assertEqual(self.receipt.read_bytes(),original)
        (self.d/"quota.json").unlink()
        self.blocked_record();self.action("record")
        state=c.read_json(self.d/"journal.json")
        self.assertEqual(len(state["records"]),1)
        self.assertEqual(c.validate_journal(state,self.backlog,self.tip,self.go,self.d,
                         lambda *a:True,branch=self.control["branch"],control=self.control),{"T01":"BLOCKED"})
        self.receipt.unlink()
        with self.assertRaises(OSError):
            c.validate_journal(state,self.backlog,self.tip,self.go,self.d,
                               lambda *a:True,branch=self.control["branch"],control=self.control)
    def test_wrong_identity_rejected(self):
        self.quota();self.action("next")
        d=c.read_json(self.receipt);d["task"]="T02"
        self.receipt.write_text(json.dumps(d))
        self.blocked_record()
        with self.assertRaisesRegex(ValueError,"identity"):self.action("record")
    def test_denied_historical_observation_rejected(self):
        self.quota();self.action("next")
        d=c.read_json(self.receipt);d["observation"]["quota_reserve_confirmed"]=False
        self.receipt.write_text(json.dumps(d))
        self.blocked_record()
        with self.assertRaisesRegex(ValueError,"no valid quota"):self.action("record")
