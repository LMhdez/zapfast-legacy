"""Provider-managed mode has no artificial timestamp/deadline gate; scope is unchanged."""
import unittest,tempfile
from datetime import datetime,timezone,timedelta
from pathlib import Path
import cloud_budget as b
import checkpoint as c
import test_cloud_admission as fixtures
from test_staged_scope import control
def managed(now):
    x=control(now)
    x.update(schema=4,permission_preset="turbo",budget_policy={"mode":"provider-managed","overages":"never"})
    return x
class Managed(unittest.TestCase):
    def test_no_clock_gate(self):
        now=datetime.now(timezone.utc);ctl=managed(now)
        for t in (now,now+timedelta(days=365)):
            b.initial_check(ctl,t)
            self.assertTrue(b.assess(ctl["budget_policy"],ctl,t)["allow_new_task"])
    def test_overages_and_exact_policy(self):
        now=datetime.now(timezone.utc)
        for p in ({"mode":"provider-managed","overages":"always"},{"mode":"provider-managed","overages":"never","deadline":now.isoformat()}):
            ctl=managed(now);ctl["budget_policy"]=p
            with self.assertRaises(ValueError): b.initial_check(ctl,now)
    def test_receipt_replay_no_clock_gate(self):
        now=datetime.now(timezone.utc);ctl=managed(now)
        with tempfile.TemporaryDirectory() as name:
            d=Path(name);go="a"*40;tip="b"*40
            b.admit(d,ctl,go,tip,"T01",False,c.write_new,now)
            b.read_admission(d,ctl,go,tip,"T01",False,now+timedelta(days=30))
            for tid,h in (("T26",False),("H01",True),("T01",True)):
                with self.assertRaises(ValueError):b.admit(d,ctl,go,tip,tid,h,c.write_new,now)
            self.assertFalse((d/"quota.json").exists())
    def test_actual_next(self):
        f=fixtures.Admission("test_record_without_admission")
        try:
            f.setUp();f.control.update(managed(f.now));f.action("next")
            self.assertTrue(f.receipt.exists())
        finally:f.doCleanups()
