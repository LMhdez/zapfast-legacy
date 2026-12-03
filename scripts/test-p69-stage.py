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
class IdentityDiagnosticContract(unittest.TestCase):
    def test_native_contract_and_fixture(self):
        import ast, math, re
        path=Path(__file__).with_name("run-p69-identity.py")
        raw=path.read_bytes()
        compile(raw,str(path),"exec")
        tree=ast.parse(raw)
        names={"normal_fixture","exact_int","passed","correlated","lifecycle_ok"}
        defs=[n for n in tree.body if isinstance(n,ast.FunctionDef) and n.name in names]
        self.assertEqual(len(defs),len(names))
        modes=("identity-lab-create","identity-lab-resume")
        ns=dict(MODES=modes,math=math,re=re)
        exec(compile(ast.Module(body=defs,type_ignores=[]),str(path),"exec"),ns)
        create=dict(result="PASS",stage="complete",cleanup=False,created=True,read_only=False,key_status=0,key_readback_status=0,native_status=0)
        resume=dict(result="PASS",stage="complete",cleanup=False,created=False,read_only=True,key_status=0,native_status=0,wrong_key_status=-4)
        self.assertTrue(ns["passed"](create,modes[0]))
        self.assertTrue(ns["passed"](resume,modes[1]))
        self.assertTrue(ns["passed"](dict(create,read_only=0),modes[0]))
        self.assertTrue(ns["passed"](dict(resume,read_only=1),modes[1]))
        for bad in (None,0.0,1.0,"0","1",2,-1):
            self.assertFalse(ns["passed"](dict(create,read_only=bad),modes[0]))
            self.assertFalse(ns["passed"](dict(resume,read_only=bad),modes[1]))
        self.assertFalse(ns["passed"](dict(create,read_only=1),modes[0]))
        self.assertFalse(ns["passed"](dict(resume,read_only=0),modes[1]))
        for field,bad in (("read_only",False),("wrong_key_status",0),("created",True),("key_status",False),("cleanup",True)):
            self.assertFalse(ns["passed"](dict(resume,**{field:bad}),modes[1]))
        self.assertFalse(ns["passed"](dict(create,key_readback_status=-25300),modes[0]))
        fixture={"archive-id":{"bytes":32,"sha256":"a"*64},"archive.sqlite":{"bytes":28672,"sha256":"b"*64}}
        self.assertTrue(ns["normal_fixture"](fixture))
        self.assertFalse(ns["normal_fixture"](dict(fixture,extra={})))
        self.assertFalse(ns["normal_fixture"]({"archive-id":fixture["archive-id"],"archive.sqlite":{"bytes":1048577,"sha256":"b"*64}}))
        self.assertFalse(ns["normal_fixture"](None))
        nonce="a"*32
        detail=dict(resume,schema=1,mode=modes[1],launch_pid=2,request_nonce=nonce,started_at=101,finished_at=102)
        agg=dict(active=False,launch_pid=2,started_at=100,presentation_contract=True,**{k:0 for k in ("connected","submitted","inbound_text","inbound_media","server_ack","server_nack","receipt_events","errors")})
        self.assertTrue(ns["lifecycle_ok"](agg,detail,modes[1],nonce,100,1,[]))
        self.assertFalse(ns["lifecycle_ok"](agg,detail,modes[1],nonce,100,2,[]))
        self.assertFalse(ns["lifecycle_ok"](dict(agg,active=True),detail,modes[1],nonce,100,1,[]))
if __name__=="__main__":unittest.main(verbosity=2)
