import json,os,tempfile,unittest
from pathlib import Path
from unittest.mock import patch
import checkpoint as c
import cloud_evidence as e
class CloudEvidence(unittest.TestCase):
    def setUp(self):
        t=tempfile.TemporaryDirectory();self.addCleanup(t.cleanup);self.d=Path(t.name)
        self.sha="a"*40
    def test_private_mode(self):
        p=self.d/"x";p.write_text("x");p.chmod(0o644)
        with self.assertRaises(ValueError):e.private(p)
        p.chmod(0o600);e.private(p)
    def test_private_hardlink(self):
        p=self.d/"x";p.write_text("x");p.chmod(0o600);os.link(p,self.d/"y")
        with self.assertRaises(ValueError):e.private(p)
    def test_writer_lock(self):
        with e.locked(self.d):
            with self.assertRaisesRegex(ValueError,"writer"):
                with e.locked(self.d):pass
    def test_capture_manifest(self):
        info={"file":"case.log","kind":"existing","commit":self.sha,"sha256":"d"*64,"exit_code":0,"command":"python3 scripts/test-x.py"}
        c.write_new(self.d/"case.log",b"actual")
        with self.assertRaises(OSError):e.actual_capture(self.d,info)
        c.write_new(self.d/"case.json",c.canonical(info))
        e.actual_capture(self.d,info)
        info["commit"]="b"*40
        with self.assertRaises(ValueError):e.actual_capture(self.d,info)
    def test_capture_actual_exit(self):
        root=self.d/"repo";root.mkdir();(root/"scripts").mkdir()
        (root/"scripts/test-pass.py").write_text("print('executed fixture')\n")
        (root/"scripts/test-fail.py").write_text("raise SystemExit(7)\n")
        with patch.object(c,"ROOT",root),patch.object(c,"clean"),patch.object(c,"head",return_value=self.sha),patch.object(c,"git",return_value="blob"):
            self.assertEqual(c.capture(self.d,"existing","test-pass.py"),0)
            self.assertEqual(c.capture(self.d,"red","test-fail.py"),7)
        manifests=[json.loads(p.read_text()) for p in self.d.glob("host-*.json")]
        self.assertEqual({x["exit_code"] for x in manifests},{0,7})
        for x in manifests:e.actual_capture(self.d,x)
    def test_no_arbitrary_command(self):
        for name in ("../test-x.py","bash -c true","preview-launch-p7.py"):
            with self.assertRaises(ValueError):e.command_for_test(self.d,lambda *a:"blob",name)
    def test_row_no_checks(self):
        raw=c.canonical(dict(schema=1,commit=self.sha,kind="row",row="P0-01",level="IMPLEMENTED",observation="fixture",checks=[]))
        with self.assertRaises(ValueError):e.row_report(self.d,raw,self.sha,"P0-01",False,lambda *a:b"")
    def test_row_stale(self):
        raw=c.canonical(dict(schema=1,commit="b"*40,kind="row",row="P0-01",level="IMPLEMENTED",observation="fixture",checks=[]))
        with self.assertRaises(ValueError):e.row_report(self.d,raw,self.sha,"P0-01",False,lambda *a:b"")
    def test_no_physical_placeholder(self):
        record={"commit":self.sha,"evidence":{"target":{},"authorization":{},"physical":{}}}
        with self.assertRaises(ValueError):e.final_reports(self.d,record,lambda *a:b"{}")
    def test_physical_bound(self):
        target={"artifact":{"id":13},"executable_sha256":"e"*64}
        auth=dict(schema=1,commit=self.sha,kind="authorization",operator_evidence={},authorized_at="2026-12-04T00:00:00Z",operations=sorted(e.PHYSICAL_CASES),artifact=13,executable_sha256="e"*64)
        physical=dict(schema=1,commit=self.sha,kind="physical",device={"product":"iPad2,4","os":"9.3.5","arch":"armv7"},artifact=13,executable_sha256="e"*64,observed_at="2026-12-04T00:01:00Z",cases={k:dict(status="PASS",observation="synthetic test",transcript={}) for k in e.PHYSICAL_CASES},authorization_sha256="d"*64)
        record={"commit":self.sha,"evidence":{"target":{},"authorization":{"sha256":"d"*64},"physical":{}}}
        def reader(d,i,commit,kind):return c.canonical({"target":target,"authorization":auth,"physical":physical}.get(kind,{}))
        self.assertTrue(e.final_reports(self.d,record,reader))
        physical["cases"]["direct_voice_video"]["status"]="PENDING"
        with self.assertRaises(ValueError):e.final_reports(self.d,record,reader)
        physical["cases"]["direct_voice_video"]["status"]="PASS";physical["artifact"]=14
        with self.assertRaises(ValueError):e.final_reports(self.d,record,reader)
    def test_call_requires_real_av_path(self):
        data=dict(schema=1,commit=self.sha,kind="call-feasibility",engine_sha="c0d5bac823da23e23d0b749de947241fb5e67000",features=["fixture"],checks={},limitations=[])
        record={"commit":self.sha,"evidence":{"T02":{}}}
        with self.assertRaises(ValueError):e.call_feasibility(self.d,record,lambda *a:c.canonical(data))
