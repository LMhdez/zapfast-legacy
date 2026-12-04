import hashlib
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
import zipfile

ROOT=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location("restore",ROOT/"scripts/restore-qualified-compiler.py")
m=importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)

class Restore(unittest.TestCase):
    def setUp(self):
        t=tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.root=Path(t.name)
        self.dest=self.root/"dest"
        self.dest.mkdir()
        self.run=dict(id=m.RUN,head_sha=m.HEAD,head_branch="prep/agy-oneshot",path=".github/workflows/agy-compiler-preservation.yml",event="push",status="completed",conclusion="success")
        self.art=dict(id=m.ARTIFACT,name=m.NAME,digest="sha256:"+m.DIGEST,expired=False,workflow_run=dict(id=m.RUN,head_sha=m.HEAD,head_branch="prep/agy-oneshot"))
    def wrapper(self,extra=False,bad_origin=False):
        o=m.original
        inner=self.root/"inner.zip"
        stage,lib=b"stage",b"library"
        with zipfile.ZipFile(inner,"w") as z:
            z.writestr("stage1.tar.gz",stage)
            z.writestr("library.tar.gz",lib)
            z.writestr("out/compiler-artifacts.sha256",hashlib.sha256(stage).hexdigest()+"  stage1.tar.gz\n"+hashlib.sha256(lib).hexdigest()+"  library.tar.gz\n")
        p=self.root/"wrapper.zip"
        with zipfile.ZipFile(p,"w") as z:
            z.write(inner,"original-compiler.zip")
            z.writestr("original-run.json",json.dumps(dict(id=o.RUN,head_sha=o.HEAD,head_branch="main",status="completed",conclusion="success",path=".github/workflows/zapfast-p04.yml")))
            z.writestr("original-artifact.json",json.dumps(dict(id=o.ARTIFACT,name=o.NAME,digest="sha256:"+o.DIGEST,expired=bad_origin,workflow_run=dict(id=o.RUN,head_sha=o.HEAD,head_branch="main"))))
            if extra:z.writestr("../x",b"bad")
        return p,hashlib.sha256(p.read_bytes()).hexdigest(),hashlib.sha256(inner.read_bytes()).hexdigest()
    def test_metadata(self):
        m.validate(self.run,self.art)
        for key,value in (("id",1),("expired",True),("digest","sha256:"+"0"*64)):
            with self.assertRaises(ValueError):m.validate(self.run,dict(self.art,**{key:value}))
        for key,value in (("event","pull_request"),("head_sha","bad"),("conclusion","failure")):
            with self.assertRaises(ValueError):m.validate(dict(self.run,**{key:value}),self.art)
    def test_restore(self):
        p,d,i=self.wrapper()
        m.restore(p,self.dest,d,i)
        self.assertEqual((self.dest/"stage1.tar.gz").read_bytes(),b"stage")
        self.assertEqual({str(x.relative_to(self.dest)) for x in self.dest.rglob("*") if x.is_file()},m.original.FILES)
    def test_outer_digest(self):
        p,d,i=self.wrapper()
        with self.assertRaisesRegex(ValueError,"preserved ZIP digest"):m.restore(p,self.dest,"0"*64,i)
    def test_inner_digest(self):
        p,d,i=self.wrapper()
        with self.assertRaisesRegex(ValueError,"original ZIP digest"):m.restore(p,self.dest,d,"0"*64)
    def test_extra(self):
        p,d,i=self.wrapper(extra=True)
        with self.assertRaisesRegex(ValueError,"unexpected preserved members"):m.restore(p,self.dest,d,i)
    def test_original_metadata(self):
        p,d,i=self.wrapper(bad_origin=True)
        with self.assertRaisesRegex(ValueError,"original artifact metadata"):m.restore(p,self.dest,d,i)
    def test_nonempty(self):
        p,d,i=self.wrapper()
        (self.dest/"existing").write_text("keep")
        with self.assertRaisesRegex(ValueError,"destination must be empty"):m.restore(p,self.dest,d,i)

if __name__=="__main__":
    unittest.main()
