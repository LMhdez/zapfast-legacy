#!/usr/bin/env python3
import runpy, unittest
from pathlib import Path
p=Path(__file__).with_name("stage-p69-identity.py")
compile(p.read_bytes(),str(p),"exec")
v=runpy.run_path(str(p))
class StageContract(unittest.TestCase):
    def test_evidence(self):
        mode=v["MODES"][0];pid=v["PIDS"][0];nonce=v["NONCES"][0]
        manifest={"test":True};raw=b"synthetic report"
        d=dict(schema=1,mode=mode,launch_pid=pid,request_nonce=nonce,started_at=1,finished_at=2)
        ev=dict(schema=1,candidate=manifest,mode=mode,pid=pid,nonce=nonce,stopped=True,report_sha256=v["sha"](raw))
        def check(e=ev,report=d,data=raw,passed=True):
            return v["accepted"](e,report,mode,pid,nonce,manifest,data,lambda *_:passed)
        self.assertTrue(check())
        for field,value in (("pid",pid+1),("nonce","wrong"),("stopped",False),("candidate",{}),("report_sha256","bad")):
            self.assertFalse(check(dict(ev,**{field:value})))
        self.assertFalse(check(report=dict(d,finished_at=0)))
        self.assertFalse(check(data=b"tampered"))
        self.assertFalse(check(passed=False))
    def test_wrong_zip(self):
        with self.assertRaisesRegex(RuntimeError,"ZIP checksum mismatch"):
            v["verify_archive"](b"not qualified",{})
    def test_no_repeated_modes(self):
        self.assertEqual(len(set(v["MODES"])),8)
        self.assertEqual(len(set(v["PIDS"])),8)
        self.assertEqual(len(set(v["NONCES"])),8)
class InstallContract(unittest.TestCase):
    def test_exact_record(self):
        p=Path(__file__).with_name("install-p69-identity.py")
        compile(p.read_bytes(),str(p),"exec")
        i=runpy.run_path(str(p))
        c={"candidate":"fixture"}
        r=dict(schema=1,candidate=c,rollback_ipa_sha256="old",rollback_executable_sha256="bin",prior_sha256=i["PRIOR"],previous_stage=i["PREVIOUS"],device_changed=False)
        self.assertTrue(i["valid_stage"](r,c,"old","bin"))
        for k,bad in (("device_changed",True),("prior_sha256",{}),("candidate",{}),("previous_stage","/tmp/other")):
            self.assertFalse(i["valid_stage"](dict(r,**{k:bad}),c,"old","bin"))
        self.assertEqual(len(i["PRIOR"]),21)
        with self.assertRaises(RuntimeError):i["check_evidence"]({})
if __name__=="__main__":unittest.main(verbosity=2)
