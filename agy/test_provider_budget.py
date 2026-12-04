"""Provider-enforced mode: fixed owner policy, not synthetic current quota."""
import copy
from datetime import datetime,timezone,timedelta
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import cloud_budget as b
import checkpoint as c
import test_cloud_admission as fixtures

class ProviderPolicy(unittest.TestCase):
    def setUp(self):
        self.now=datetime(2026,12,4,14,tzinfo=timezone.utc)
        self.d=dict(mode="provider-enforced",source="cloud-ui",observed_at=self.now.isoformat(),
                    window_reset_at=(self.now+timedelta(hours=5)).isoformat(),
                    weekly_reset_at=(self.now+timedelta(days=2)).isoformat(),
                    deadline=(self.now+timedelta(hours=4)).isoformat(),
                    window_remaining_percent=98,weekly_remaining_percent=90,overages="never",
                    reserve_seconds=2400,reserve_basis="fixture measured retry and handoff",
                    initial_quota_sufficient=True)
        self.control=dict(schema=2,model="fixture",effort="high",budget_policy=self.d)
    def test_initial_and_after_five_minutes(self):
        b.initial_check(self.control,self.now)
        out=b.assess(self.d,self.control,self.now+timedelta(seconds=301))
        self.assertTrue(out["allow_new_task"])
        self.assertEqual(out["current_quota"],"UNKNOWN")
    def test_stale_init(self):
        with self.assertRaisesRegex(ValueError,"stale"): b.initial_check(self.control,self.now+timedelta(seconds=301))
    def test_deadline_and_reserve(self):
        boundary=self.now+timedelta(hours=4,seconds=-2400)
        self.assertTrue(b.assess(self.d,self.control,boundary-timedelta(seconds=1))["allow_new_task"])
        self.assertFalse(b.assess(self.d,self.control,boundary)["allow_new_task"])
        self.assertFalse(b.assess(self.d,self.control,self.now+timedelta(days=3))["allow_new_task"])
    def test_invalid_initial_policy(self):
        for key,value in (("overages","always"),("weekly_remaining_percent",0),("window_remaining_percent",True),
                          ("initial_quota_sufficient",None),("deadline",(self.now+timedelta(hours=6)).isoformat()),
                          ("weekly_reset_at",(self.now+timedelta(hours=1)).isoformat()),("reserve_seconds",14400),
                          ("source","inferred"),("window_reset_at",(self.now+timedelta(hours=6)).isoformat())):
            with self.subTest(key=key):
                ctl=copy.deepcopy(self.control);ctl["budget_policy"][key]=value
                with self.assertRaises(ValueError): b.provider_policy(ctl)
    def test_policy_cannot_be_substituted(self):
        other=dict(self.d,deadline=(self.now+timedelta(hours=4,minutes=30)).isoformat())
        with self.assertRaisesRegex(ValueError,"immutable"): b.assess(other,self.control,self.now)
    def test_future_and_implicit_policy(self):
        with self.assertRaises(ValueError): b.assess(self.d,self.control,self.now-timedelta(seconds=1))
        with self.assertRaises(ValueError): b.provider_policy(dict(self.control,schema=1))
        with self.assertRaises(ValueError): b.provider_policy(dict(self.control,schema=3))
    def test_receipt_replay_and_no_quota_file(self):
        with tempfile.TemporaryDirectory() as t:
            p=Path(t);go="a"*40;tip="b"*40
            b.admit(p,self.control,go,tip,"T01",False,c.write_new,self.now)
            receipt=b.read_admission(p,self.control,go,tip,"T01",False,self.now+timedelta(days=1))
            self.assertTrue(receipt.exists())
            self.assertFalse((p/"quota.json").exists())
            denied=b.admit(p,self.control,go,tip,"T02",False,c.write_new,self.now+timedelta(days=1))
            self.assertFalse(denied["allow_new_task"])
            self.assertFalse(b.admission_path(p,go,tip,"T02").exists())
            raw=c.read_json(receipt);raw["observation"]["deadline"]=(self.now+timedelta(hours=4,minutes=1)).isoformat()
            receipt.write_bytes(c.canonical(raw))
            with self.assertRaisesRegex(ValueError,"immutable"): b.read_admission(p,self.control,go,tip,"T01",False,self.now+timedelta(days=1))

class ProviderIntegration(unittest.TestCase):
    def test_actual_next_record_replay_after_expiry(self):
        # Reuse actual integration fixture setup without importing its test suite twice.
        f=fixtures.Admission("test_record_without_admission")
        try:
            f.setUp()
            now=f.now
            f.control.update(schema=2,budget_policy=dict(mode="provider-enforced",source="operator-verified",
                observed_at=(now-timedelta(minutes=10)).isoformat(),window_reset_at=(now+timedelta(hours=4)).isoformat(),
                weekly_reset_at=(now+timedelta(days=1)).isoformat(),deadline=(now+timedelta(hours=3)).isoformat(),
                window_remaining_percent=98,weekly_remaining_percent=80,overages="never",
                initial_quota_sufficient=True,reserve_seconds=2400,reserve_basis="fixture"))
            # Admission after initialization has no fresh observation requirement.
            f.action("next");self.assertTrue(f.receipt.exists())
            # A mutable quota file cannot extend the pinned policy.
            f.quota()
            future=now+timedelta(hours=4)
            with patch.object(b,"datetime") as clock:
                clock.now.return_value=future
                f.action("next")
                f.blocked_record();f.action("record")
                state=c.read_json(f.d/"journal.json")
                self.assertEqual(c.validate_journal(state,f.backlog,f.tip,f.go,f.d,
                    lambda *a:True,branch=f.control["branch"],control=f.control),{"T01":"BLOCKED"})
        finally: f.doCleanups()
