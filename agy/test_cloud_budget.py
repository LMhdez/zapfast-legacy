import unittest
from datetime import datetime,timezone,timedelta
from cloud_budget import assess
class Budget(unittest.TestCase):
    def setUp(self):
        self.now=datetime(2026,12,4,12,tzinfo=timezone.utc)
        self.control={"model":"qualified","effort":"high"}
        self.d=dict(schema=1,observed_at=self.now.isoformat(),model="qualified",effort="high",source="cloud-ui",window_remaining_seconds=9000,weekly_available=True,window_available=True,reserve_seconds=2400,reserve_basis="measured global/build/handoff plus retry",quota_reserve_confirmed=True)
    def test_available(self): self.assertTrue(assess(self.d,self.control,self.now)["allow_new_task"])
    def test_reserve(self):
        self.d["window_remaining_seconds"]=2400
        self.assertFalse(assess(self.d,self.control,self.now)["allow_new_task"])
    def test_weekly(self):
        self.d["weekly_available"]=False
        self.assertFalse(assess(self.d,self.control,self.now)["allow_new_task"])
    def test_unknown(self):
        self.d["quota_reserve_confirmed"]=None
        with self.assertRaises(ValueError): assess(self.d,self.control,self.now)
    def test_stale(self):
        with self.assertRaises(ValueError): assess(self.d,self.control,self.now+timedelta(seconds=301))
    def test_model(self):
        self.d["model"]="other"
        with self.assertRaises(ValueError): assess(self.d,self.control,self.now)
    def test_elapsed(self):
        self.d["window_remaining_seconds"]=2500
        self.assertFalse(assess(self.d,self.control,self.now+timedelta(seconds=101))["allow_new_task"])
