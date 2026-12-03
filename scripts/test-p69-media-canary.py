#!/usr/bin/env python3
"""Offline provenance tests for physical canary. Never SSH or invoke runner."""
import ast
import copy
import re
import unittest
from pathlib import Path

path = Path(__file__).with_name("device-canary.py")
tree = ast.parse(path.read_text())
defs = [n for n in tree.body if isinstance(n, ast.FunctionDef) and n.name == "media_candidate"]
assert len(defs) == 1
scope = {"re": re}
exec(compile(ast.Module(body=defs,type_ignores=[]),str(path),"exec"),scope)
check = scope["media_candidate"]

class CandidateContract(unittest.TestCase):
    def setUp(self):
        self.head = "a"*40
        self.digest = "sha256:"+"b"*64
        common = dict(head_sha=self.head, head_branch="qualification/p69-archive-identity",
                      event="push", status="completed", conclusion="success")
        self.r = dict(common,id=11,path=".github/workflows/zapfast-p43.yml")
        self.reg = dict(common,id=12,path=".github/workflows/zapfast-p69-identity.yml")
        def jobs(names):
            return [dict(name=n,status="completed",conclusion="success") for n in names]
        self.jobs = jobs(("gate","rust-armv7"))
        self.regjobs = jobs(("identity","codecs","upstream-media"))
        self.art = dict(id=13,name="zapfast-p43-evidence",digest=self.digest,expired=False,
                        workflow_run=dict(id=11,head_sha=self.head))
    def accept(self):
        return check(self.r,self.jobs,self.reg,self.regjobs,self.art,11,self.head,13,self.digest)
    def test_exact(self):
        self.assertTrue(self.accept())
    def test_provenance(self):
        for obj,key,value in (
            (self.r,"head_sha","c"*40),(self.r,"event","pull_request"),
            (self.r,"head_branch","main"),(self.r,"status","in_progress"),
            (self.reg,"head_sha","c"*40"),(self.reg,"conclusion","failure"),
            (self.art,"digest","sha256:"+"c"*64),(self.art,"expired",True),
            (self.art,"id",14),(self.art,"workflow_run",dict(id=12,head_sha=self.head))
        ):
            previous=copy.deepcopy(obj[key])
            obj[key]=value
            self.assertFalse(self.accept(),key)
            obj[key]=previous
    def test_missing_skipped_duplicate(self):
        for rows in (self.jobs,self.regjobs):
            row=rows.pop()
            self.assertFalse(self.accept())
            rows.append(row)
            row["conclusion"]="skipped"
            self.assertFalse(self.accept())
            row["conclusion"]="success"
            rows.append(row.copy())
            self.assertFalse(self.accept())
            rows.pop()
            self.assertTrue(self.accept())

if __name__=="__main__":
    unittest.main(verbosity=2)
