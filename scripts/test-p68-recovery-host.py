#!/usr/bin/env python3
"""Offline tests for recovery runner contracts; no import of runner top-level."""
import ast, math, re, runpy, unittest
from pathlib import Path
BASE=Path(__file__).parent
FILES=("preview-recovery-package.py","preview-recovery-update.py","preview-recovery-diagnostic.py")
for name in FILES:compile((BASE/name).read_bytes(),name,"exec")
tree=ast.parse((BASE/FILES[2]).read_text())
names={"exact_int","correlated","lifecycle_ok","passed","normal_fixture","expected_fixture"}
defs=[n for n in tree.body if isinstance(n,ast.FunctionDef) and n.name in names]
assert len(defs)==len(names)
scenarios=("identity","key","archive","key-absent")
modes=tuple("recover-test-"+s+suffix for s in scenarios for suffix in ("","-cleanup"))
ns={"math":math,"re":re,"MODES":modes}
exec(compile(ast.Module(body=defs,type_ignores=[]),FILES[2],"exec"),ns)

class Contract(unittest.TestCase):
    def test_scenarios(self):
        for scenario,stage,created,rows,key in (
            ("identity","after_identity",False,0,-25300),
            ("key","after_key",True,0,0),
            ("archive","after_archive",True,8,0),
            ("key-absent","after_key_delete",True,8,0)):
            mode="recover-test-"+scenario
            d=dict(result="INJECTED",stage=stage,created=created,cleanup=False,verified_rows=rows,key_status=key)
            if rows:d["native_status"]=0
            if scenario=="key-absent":d.update(delete_status=0,after_delete_status=-25300)
            self.assertTrue(ns["passed"](d,mode))
            for k,value in (("stage","wrong"),("cleanup",True),("created",not created),("verified_rows",False),("key_status",1),("result","PASS")):
                self.assertFalse(ns["passed"](dict(d,**{k:value}),mode))
            self.assertFalse(ns["passed"](d,"persist-create"))
            if rows:self.assertFalse(ns["passed"](dict(d,native_status=False),mode))
            if scenario=="key-absent":self.assertFalse(ns["passed"](dict(d,after_delete_status=0),mode))
            elif not rows:self.assertFalse(ns["passed"](dict(d,native_status=0),mode))
            status=-25300 if scenario in ("identity","key-absent") else 0
            clean=dict(result="PASS",stage="complete",cleanup=True,delete_status=status,after_delete_status=-25300)
            self.assertTrue(ns["passed"](clean,mode+"-cleanup"))
            self.assertFalse(ns["passed"](dict(clean,delete_status=0 if status==-25300 else -25300),mode+"-cleanup"))
            self.assertFalse(ns["passed"](dict(clean,after_delete_status=0),mode+"-cleanup"))
            self.assertFalse(ns["passed"](dict(clean,cleanup=False),mode+"-cleanup"))
    def test_fixture(self):
        for s in scenarios:
            good={"archive-id":32} if s in ("identity","key") else {"archive-id":32,"fixture.sqlite":28672}
            self.assertTrue(ns["expected_fixture"](good,s))
            for bad in (None,{},dict(good,unknown=0),dict(good,**{"archive-id":31})):
                self.assertFalse(ns["expected_fixture"](bad,s))
        self.assertFalse(ns["expected_fixture"]({"archive-id":32,"fixture.sqlite":0},"archive"))
        self.assertFalse(ns["expected_fixture"]({"archive-id":32,"fixture.sqlite":42},"identity"))
    def test_lifecycle(self):
        mode="recover-test-identity"
        counters=("connected","submitted","inbound_text","inbound_media","server_ack","server_nack","receipt_events","errors")
        agg=dict(active=False,presentation_contract=1,launch_pid=9,started_at=100,**dict.fromkeys(counters,0))
        d=dict(schema=1,mode=mode,request_nonce="a"*32,launch_pid=9,started_at=100.1,finished_at=100.2,result="INJECTED")
        check=ns["lifecycle_ok"]
        self.assertTrue(check(agg,d,mode,"a"*32,100,7,[{"pid":9}]))
        self.assertTrue(check(agg,d,mode,"a"*32,100,7,[]))
        self.assertFalse(check(agg,d,mode,"b"*32,100,7,[{"pid":9}]))
        self.assertFalse(check(agg,d,mode,"a"*32,100,9,[{"pid":9}]))
        self.assertFalse(check(agg,d,mode,"a"*32,100,7,[{"pid":10}]))
        self.assertFalse(check(dict(agg,active=True),d,mode,"a"*32,100,7,[]))
        self.assertFalse(check(dict(agg,submitted=1),d,mode,"a"*32,100,7,[{"pid":9}]))
    def test_package(self):
        v=runpy.run_path(str(BASE/FILES[0]))
        v["self_test"]()
        self.assertEqual(v["recovery_pin"](1,"sha256:"+"a"*64)[:2],(47057283634,"e67b2916d6a7b2711207622e3e23a25c883c81d1"))
        for a,b in ((0,"sha256:"+"a"*64),(True,"sha256:"+"a"*64),(1,"bad")):
            with self.assertRaises(RuntimeError):v["recovery_pin"](a,b)
if __name__=="__main__":unittest.main(verbosity=2)
