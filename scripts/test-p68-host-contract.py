#!/usr/bin/env python3
"""Offline contract tests. Never execute runner top-level code or SSH."""
import ast, math, re, runpy, unittest
from pathlib import Path
BASE=Path(__file__).parent
FILES=("preview-update-preflight-p68.py","preview-install-p68.py","preview-diagnostic-p68.py")
for name in FILES:
    compile((BASE/name).read_bytes(),name,"exec")
tree=ast.parse((BASE/FILES[2]).read_text())
names={"require","exact_int","correlated","passed","normal_fixture","parse_metadata","mobile_uid","lifecycle_ok"}
defs=[n for n in tree.body if isinstance(n,ast.FunctionDef) and n.name in names]
assert len(defs)==len(names)
ns={"math":math,"re":re}
exec(compile(ast.Module(body=defs,type_ignores=[]),FILES[2],"exec"),ns)
correlated=ns["correlated"]
passed=ns["passed"]
normal_fixture=ns["normal_fixture"]

class Contract(unittest.TestCase):
    def setUp(self):
        self.agg={"launch_pid":9,"started_at":100.0}
        self.create={"schema":1,"launch_pid":9,"started_at":100.1,"finished_at":101.0,
            "request_nonce":"a"*32,"mode":"persist-create","result":"PASS","stage":"retained_for_reopen",
            "created":True,"cleanup":False,"verified_rows":8,"key_status":0,"native_status":0}
    def test_create(self):
        self.assertTrue(correlated(self.create,self.agg,"persist-create"))
        self.assertTrue(passed(self.create,"persist-create"))
        for k,v in (("cleanup",True),("created",False),("verified_rows",7),("key_status",False),("native_status",1),("stage","complete")):
            with self.subTest(k=k):self.assertFalse(passed(dict(self.create,**{k:v}),"persist-create"))
    def test_correlation(self):
        for k,v in (("schema",True),("launch_pid",8),("request_nonce","x"*32),("mode","persist-recover"),("finished_at",99),("started_at",float("nan"))):
            with self.subTest(k=k):self.assertFalse(correlated(dict(self.create,**{k:v}),self.agg,"persist-create"))
        self.assertFalse(correlated(None,self.agg,"persist-create"))
        self.assertFalse(correlated(self.create,{"launch_pid":9,"started_at":"bad"},"persist-create"))
    def test_reopen(self):
        d=dict(self.create,mode="persist-reopen",stage="complete",created=False,cleanup=True,delete_status=0,after_delete_status=-25300)
        self.assertTrue(passed(d,"persist-reopen"))
        for k,v in (("created",True),("delete_status",-25300),("after_delete_status",0),("cleanup",False)):
            with self.subTest(k=k):self.assertFalse(passed(dict(d,**{k:v}),"persist-reopen"))
    def test_recover(self):
        for status in (0,-25300):
            d=dict(self.create,mode="persist-recover",stage="complete",cleanup=True,delete_status=status,after_delete_status=-25300)
            self.assertTrue(passed(d,"persist-recover"))
            self.assertFalse(passed(dict(d,after_delete_status=0),"persist-recover"))
            self.assertFalse(passed(dict(d,delete_status=False),"persist-recover"))
    def test_inventory(self):
        self.assertTrue(normal_fixture({"archive-id":32,"fixture.sqlite":42}))
        for inv in (None,{},{"archive-id":32,"fixture.sqlite":0},{"archive-id":32,"fixture.sqlite":1048577},{"archive-id":32,"fixture.sqlite":42,"fixture.sqlite-journal":0}):
            self.assertFalse(normal_fixture(inv))
    def test_numeric_metadata(self):
        parse=ns["parse_metadata"]
        self.assertEqual(parse(b"drwx------ 2 501 501 96 Dec 3 06:00 fixture\n"),("d",0o700,2,501,96))
        self.assertEqual(parse(b"-rw-------@ 1 501 501 32 Dec 3 06:00 archive-id\n"),("-",0o600,1,501,32))
        self.assertEqual(parse(b"-rw-r--r-- 1 501 501 1200 Dec 3 06:00 report with spaces.plist\n"),("-",0o644,1,501,1200))
        for row in (b"lrwxrwxrwx 1 501 501 32 Dec 3 06:00 symlink\n",b"-rws------ 1 501 501 32 Dec 3 06:00 file\n",b"-rw------- 1 mobile 501 32 Dec 3 06:00 file\n",b"-rw------- 0 501 501 32 Dec 3 06:00 file\n",b"-rw------- 1 501 501 -32 Dec 3 06:00 file\n",b"bad\n",b"drwx------ 2 501 501 96 Dec 3 06:00 fixture\nextra\n"):
            with self.subTest(row=row),self.assertRaises(RuntimeError):parse(row)
        self.assertFalse(normal_fixture({"archive-id":31,"fixture.sqlite":42}))
    def test_mobile_uid(self):
        uid=ns["mobile_uid"]
        self.assertEqual(uid(b"501\n"),501)
        for raw in (b"",b"0\n",b"mobile\n",b"501\n501\n",b"-1\n",b"2147483648\n"):
            with self.subTest(raw=raw),self.assertRaises(RuntimeError):uid(raw)
    def test_terminal_lifecycle(self):
        check=ns["lifecycle_ok"]
        counters=("connected","submitted","inbound_text","inbound_media","server_ack","server_nack","receipt_events","errors")
        agg=dict(self.agg,active=True,presentation_contract=1,**dict.fromkeys(counters,0))
        def valid(a=agg,d=self.create,p=None,nonce="a"*32,previous=7,started=100):
            return check(a,d,"persist-create",nonce,started,previous,[{"pid":9,"state":"Ss"}] if p is None else p)
        self.assertTrue(valid())
        self.assertTrue(valid(dict(agg,active=False)))
        self.assertTrue(valid(dict(agg,active=False),p=[]))
        self.assertFalse(valid(p=[]))
        self.assertFalse(valid(dict(agg,active=0)))
        self.assertFalse(valid(dict(agg,connected=1)))
        self.assertFalse(valid(dict(agg,presentation_contract=0)))
        self.assertFalse(valid(dict(agg,active=False),p=[{"pid":10}]))
        self.assertFalse(valid(p=[{"pid":9},{"pid":10}]))
        self.assertFalse(valid(p=[{"pid":True}]))
        self.assertFalse(valid(nonce="b"*32))
        self.assertFalse(valid(previous=9))
        self.assertFalse(valid(started=102))
        self.assertFalse(valid(d=dict(self.create,finished_at=99)))
        self.assertFalse(check(agg,self.create,"persist-create","a"*32,100,7,None))
    def test_signature(self):
        runpy.run_path(str(BASE/FILES[0]))["self_test"]()

if __name__=="__main__":
    unittest.main(verbosity=2)
