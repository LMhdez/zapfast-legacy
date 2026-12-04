#!/usr/bin/env python3
"""Offline status request/response correlation and local-file policy regression."""
import os,runpy,tempfile,unittest
from pathlib import Path
m=runpy.run_path(str(Path(__file__).with_name("p7-ssh-status.py")))
class Status(unittest.TestCase):
    def setUp(self):
        self.req=m["new_request"](1000)
        self.res=dict(schema=1,mode="status",nonce=self.req["nonce"],launch_pid=7,
            observed_at=1005.5,result="PASS",engine_active=False,session_present=False,build=m["BUILD"])
    def test_valid(self):
        self.assertEqual(m["verify"](self.req,self.res,7,1004,1006)["result"],"PASS")
    def test_response_rejects(self):
        for k,v in (("schema",True),("mode","resume"),("nonce","a"*32),("launch_pid",8),
                    ("launch_pid",True),("observed_at",1003),("observed_at",1061),
                    ("observed_at",float("nan")),("result","FAIL"),("engine_active",0),
                    ("session_present",True),("build","normal")):
            with self.subTest(key=k),self.assertRaises(ValueError):
                m["verify"](self.req,{**self.res,k:v},7,1004,1006)
        with self.assertRaises(ValueError):m["verify"](self.req,{**self.res,"extra":1},7,1004,1006)
        with self.assertRaises(ValueError):m["verify"](self.req,self.res,7,1004,1100)
        with self.assertRaises(ValueError):m["verify"](self.req,self.res,7,999,1006)
    def test_request_rejects(self):
        for k,v in (("schema",True),("mode","link"),("nonce","bad"),("issued_at",True),("issued_at",float("inf"))):
            with self.subTest(key=k),self.assertRaises(ValueError):m["request"]({**self.req,k:v})
    def test_files(self):
        with tempfile.TemporaryDirectory() as d:
            p=Path(d)/"request"
            m["save_private"](p,self.req)
            self.assertEqual(m["load_private"](p),self.req)
            with self.assertRaises(FileExistsError):m["save_private"](p,self.req)
            p.chmod(0o644)
            with self.assertRaises(ValueError):m["load_private"](p)
            p.chmod(0o600)
            link=Path(d)/"link";link.symlink_to(p)
            with self.assertRaises(OSError):m["load_private"](link)
            with self.assertRaises(FileExistsError):m["save_private"](link,self.req)
            link.unlink();os.link(p,link)
            with self.assertRaises(ValueError):m["load_private"](p)
if __name__=="__main__":unittest.main(verbosity=2)
