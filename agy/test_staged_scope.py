"""Scope guards for staged code/CI-only launch; synthetic fixtures only."""
import contextlib,io,json,tempfile,unittest
from datetime import datetime,timezone,timedelta
from pathlib import Path
from unittest.mock import patch
import cloud_budget as b
import checkpoint as c
import test_cloud_admission as fixtures

def control(now):
    return dict(schema=3,execution_scope="code-ci-only",permission_preset="default",
                model="fixture",effort="high",branch="implementation/agy-oneshot",
                budget_policy=dict(mode="provider-enforced",source="operator-verified",
                    observed_at=now.isoformat(),window_reset_at=(now+timedelta(hours=4)).isoformat(),
                    weekly_reset_at=(now+timedelta(days=2)).isoformat(),deadline=(now+timedelta(hours=3)).isoformat(),
                    window_remaining_percent=95,weekly_remaining_percent=72,overages="never",
                    reserve_seconds=2400,reserve_basis="fixture",initial_quota_sufficient=True))
class Staged(unittest.TestCase):
    def setUp(self):
        self.now=datetime.now(timezone.utc);self.control=control(self.now)
    def test_exact_scope(self):
        self.assertEqual(b.execution_scope(self.control),"code-ci-only")
        self.assertTrue(b.assess(self.control["budget_policy"],self.control,self.now)["allow_new_task"])
        for task in ("T01","T02","T23","T24","T25"):
            self.assertTrue(b.permitted_task(self.control,task,False))
    def test_unknown_preset_and_scope(self):
        for key,value in (("permission_preset","unknown"),("execution_scope","full"),("schema",2)):
            with self.subTest(key=key),self.assertRaises(ValueError):
                b.provider_policy(dict(self.control,**{key:value}))
    def test_explicit_turbo_preserves_scope(self):
        ctl=dict(self.control,permission_preset="turbo")
        self.assertEqual(b.execution_scope(ctl),"code-ci-only")
        self.assertTrue(b.assess(ctl["budget_policy"],ctl,self.now)["allow_new_task"])
        self.assertFalse(b.permitted_task(ctl,"T26",False))
        self.assertFalse(b.permitted_task(ctl,"H01",True))
    def test_denies_admission_and_replay(self):
        with tempfile.TemporaryDirectory() as name:
            d=Path(name);go="a"*40;tip="b"*40
            for tid,hard in (("T26",False),("H01",True),("H05",False),("T01",True)):
                with self.subTest(tid=tid,hard=hard):
                    with self.assertRaisesRegex(ValueError,"scope"):
                        b.admit(d,self.control,go,tip,tid,hard,c.write_new,self.now)
                    self.assertFalse(b.admission_path(d,go,tip,tid).exists())
                    with self.assertRaisesRegex(ValueError,"scope"):
                        b.read_admission(d,self.control,go,tip,tid,hard,self.now)
    def test_actual_next_handoff(self):
        f=fixtures.Admission("test_record_without_admission")
        try:
            f.setUp();f.control.update(control(f.now))
            with patch.object(c,"choose",return_value="T26"),contextlib.redirect_stdout(io.StringIO()) as out:
                self.assertEqual(f.action("next"),0)
            report=json.loads(out.getvalue());self.assertEqual(report["stop"],"PHYSICAL_HANDOFF_REQUIRED")
            self.assertFalse(report["final_implementation_accepted"])
            self.assertFalse(b.admission_path(f.d,f.go,f.tip,"T26").exists())
            self.assertEqual(c.read_json(f.d/"journal.json"),f.state)
        finally:f.doCleanups()
    def test_actual_next_code_admitted(self):
        f=fixtures.Admission("test_record_without_admission")
        try:
            f.setUp();f.control.update(control(f.now));f.action("next")
            self.assertTrue(f.receipt.exists())
        finally:f.doCleanups()
