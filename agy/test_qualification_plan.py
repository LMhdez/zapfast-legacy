import hashlib
import importlib.util
import pathlib
import tempfile
import unittest
import zipfile
import subprocess

ROOT=pathlib.Path(__file__).resolve().parents[1]
def load(name,path):
    spec=importlib.util.spec_from_file_location(name,ROOT/path)
    m=importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m
v=load("compiler","scripts/verify-qualified-compiler.py")
b=load("batch","agy/plan_qualification.py")

class Compiler(unittest.TestCase):
    def setUp(self):
        t=tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.path=pathlib.Path(t.name)/"compiler.zip"
    def make(self,extra=None,bad=False):
        a,b=b"synthetic stage1",b"synthetic library"
        with zipfile.ZipFile(self.path,"w") as z:
            z.writestr("stage1.tar.gz",a)
            z.writestr("library.tar.gz",b)
            z.writestr("out/compiler-artifacts.sha256",hashlib.sha256(a).hexdigest()+"  stage1.tar.gz\n"+hashlib.sha256(b if not bad else a).hexdigest()+"  library.tar.gz\n")
            if extra:z.writestr(extra,b"unexpected")
        return hashlib.sha256(self.path.read_bytes()).hexdigest()
    def test_exact(self):
        self.assertEqual(len(v.verify_zip(self.path,self.make())),2)
    def test_wrong_digest(self):
        self.make()
        with self.assertRaisesRegex(ValueError,"ZIP digest"):v.verify_zip(self.path,"0"*64)
    def test_bad_manifest(self):
        with self.assertRaisesRegex(ValueError,"internal hash"):v.verify_zip(self.path,self.make(bad=True))
    def test_extra_member(self):
        with self.assertRaisesRegex(ValueError,"unexpected"):v.verify_zip(self.path,self.make("../x"))
    def test_origin(self):
        run=dict(id=v.RUN,head_sha=v.HEAD,head_branch="main",status="completed",conclusion="success",path=".github/workflows/zapfast-p04.yml")
        art=dict(id=v.ARTIFACT,name=v.NAME,digest="sha256:"+v.DIGEST,expired=False,workflow_run=dict(id=v.RUN,head_sha=v.HEAD,head_branch="main"))
        v.validate_origin(run,art)
        for key,value in (("id",1),("expired",True),("digest","sha256:"+"0"*64)):
            with self.assertRaises(ValueError):v.validate_origin(run,dict(art,**{key:value}))
        with self.assertRaises(ValueError):v.validate_origin(dict(run,conclusion="failure"),art)
class Batch(unittest.TestCase):
    def test_trigger(self):
        self.assertTrue(b.matched(["native/ui/foo"]))
        self.assertTrue(b.matched(["scripts/host-checks/a.sh"]))
        self.assertFalse(b.matched(["docs/a.md"]))
    def test_real_git(self):
        t=tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        root=pathlib.Path(t.name)
        def git(*args):
            return subprocess.check_output(["git","-C",str(root),*args]).decode().strip()
        git("init","-q")
        git("config","user.email","fixture@example.invalid")
        git("config","user.name","Fixture")
        git("commit","--allow-empty","-qm","base")
        base=git("rev-parse","HEAD")
        (root/"scripts").mkdir()
        for f in ("preview-recovery-package.py","stage-p69-media.py","test-p69-media-package.py"):
            (root/"scripts"/f).write_text("pass\n")
            git("add",".")
            git("commit","-qm",f)
        out=b.plan(root,base,"HEAD")
        self.assertEqual(out["p43_trigger_matches_if_pushed_individually"],3)
        self.assertEqual(out["p43_trigger_matches_if_batched"],1)
        self.assertTrue(out["host_only"])
        self.assertTrue(out["final_exact_sha_build_required"])
    def test_unknown_not_host_only(self):
        self.assertNotIn("scripts/unknown.py",b.HOST_ONLY)

if __name__=="__main__":
    unittest.main()
