import json,unittest
from pathlib import Path
import cloud_contract as c
ROOT=Path(__file__).resolve().parents[1]
class CloudContract(unittest.TestCase):
    def setUp(self):
        self.seed=json.loads((ROOT/"agy/residual.json").read_text())
        self.b=json.loads((ROOT/"agy/backlog.json").read_text())
        self.commit="a"*40
        common=dict(head_sha=self.commit,head_branch=c.BRANCH,event="push",status="completed",conclusion="success")
        def jobs(names): return [dict(name=n,status="completed",conclusion="success") for n in names]
        self.data=dict(run=dict(common,id=11,path=".github/workflows/zapfast-p43.yml"),jobs=jobs(("gate","rust-armv7")),
            regression=dict(common,id=12,path=".github/workflows/zapfast-p69-identity.yml"),regression_jobs=jobs(("identity","codecs","upstream-media")),
            artifact=dict(id=13,name="zapfast-p43-evidence",expired=False,digest="sha256:"+"d"*64,workflow_run=dict(id=11,head_sha=self.commit,head_branch=c.BRANCH)),
            archive_sha256="d"*64,ipa_sha256="e"*64,executable_sha256="f"*64)
    def target(self): return c.target_provenance(self.data,self.commit,c.BRANCH)
    def test_exact(self): self.assertTrue(self.target())
    def test_wrong_branch(self):
        self.data["run"]["head_branch"]="qualification/p69-archive-identity"
        with self.assertRaises(ValueError): self.target()
    def test_dispatch(self):
        self.data["run"]["event"]="workflow_dispatch"
        with self.assertRaises(ValueError): self.target()
    def test_skipped(self):
        self.data["jobs"][1]["conclusion"]="skipped"
        with self.assertRaises(ValueError): self.target()
    def test_ssh_artifact(self):
        self.data["artifact"]["name"]="zapfast-p43-ssh-qualification-evidence"
        with self.assertRaises(ValueError): self.target()
    def test_origin_branch(self):
        self.data["artifact"]["workflow_run"]["head_branch"]="main"
        with self.assertRaises(ValueError): self.target()
    def test_stale(self):
        self.data["regression"]["head_sha"]="b"*40
        with self.assertRaises(ValueError): self.target()
    def test_package(self):
        report=dict(run=11,head=self.commit,artifact=13,artifact_digest="sha256:"+"d"*64,ipa_sha256="e"*64,executable_sha256="f"*64,
                    embedded_der_matches_xml=True,device_changed=False,deployment="9.3",qualification_mode="normal",ssh_markers_absent=True)
        self.assertTrue(c.package_report(json.dumps(report).encode(),self.data,self.commit))
        report["ssh_markers_absent"]=False
        with self.assertRaises(ValueError): c.package_report(json.dumps(report).encode(),self.data,self.commit)
    def test_fake_package_log(self):
        with self.assertRaises(ValueError): c.package_report(b"PASS: package",self.data,self.commit)
    def test_stale_seed(self):
        t=self.b["tasks"][0]
        ctx=c.task_context(self.seed,t,self.commit,lambda *a:"0"*40)
        self.assertTrue(all(x["stale_sources"] and x["reuse"]=="RECHECK_REQUIRED" for x in ctx["rows"].values()))
        self.assertFalse(ctx["skip_qualification"])
    def test_unchanged_seed_still_requires_check(self):
        t=self.b["tasks"][0]
        refs={r["path"]:r["blob"] for k in t["trace"] for r in self.seed["rows"][k]["source_refs"]}
        ctx=c.task_context(self.seed,t,self.commit,lambda *a:refs[a[-1].split(":",1)[1]])
        self.assertTrue(all(not x["stale_sources"] and x["reuse"]=="VERIFY_BEHAVIOR_BEFORE_REUSE" for x in ctx["rows"].values()))
    def test_t02_no_trace_still_mandatory(self):
        ctx=c.task_context(self.seed,self.b["tasks"][1],self.commit,lambda *a:"0"*40)
        self.assertEqual(ctx["disposition"],"MANDATORY_EARLY_FEASIBILITY")

    def test_explicit_push_paths(self):
        for path in (".github/workflows/zapfast-p43.yml",".github/workflows/zapfast-p69-identity.yml"):
            text=(ROOT/path).read_text()
            push=text.split("  push:\n",1)[1].split("  pull_request:",1)[0].split("permissions:",1)[0]
            self.assertIn("implementation/agy-oneshot]",push)
            self.assertIn("'agy/implementation-evidence.json'",push)
    def test_reviewed_workflows(self):
        from validate_residual import reviewed_workflow
        self.assertTrue(reviewed_workflow(".github/workflows/zapfast-p43.yml","d6d5cd13356d981f300d006b0f8e0b89ead9fb4e"))
        self.assertTrue(reviewed_workflow(".github/workflows/zapfast-p69-identity.yml","d6d5cd13356d981f300d006b0f8e0b89ead9fb4e"))
        self.assertFalse(reviewed_workflow("native/abi/zfl_live.rs","d6d5cd13356d981f300d006b0f8e0b89ead9fb4e"))
    def test_reviewed_workflow_rejects_weakened_check(self):
        from unittest.mock import patch
        import validate_residual as v
        path=".github/workflows/zapfast-p43.yml"
        text=(ROOT/path).read_text().replace("python3 -B ui-source/agy/verify-rehearsal-package.py","echo skipped")
        with patch.object(Path,"read_text",return_value=text):
            self.assertFalse(v.reviewed_workflow(path,"d6d5cd13356d981f300d006b0f8e0b89ead9fb4e"))
    def test_actual_package_mode_contract(self):
        import runpy
        m=runpy.run_path(str(ROOT/"agy/verify-rehearsal-package.py"))
        normal={"CFBundleDisplayName":"ZapFast Preview"}
        lab={"CFBundleDisplayName":"ZapFast SSH Lab","ZFLSSHQualification":True}
        binary=b" ".join(m["MARKERS"])
        self.assertFalse(m["verify_mode"](normal,b"normal","0"))
        self.assertTrue(m["verify_mode"](lab,binary,"1"))
        for info,data,mode in ((normal,binary,"0"),(lab,b"normal","1"),(lab,binary,"0"),(normal,b"normal","1"),(normal,b"normal","2")):
            with self.subTest(mode=mode,info=info),self.assertRaises(RuntimeError):
                m["verify_mode"](info,data,mode)

    def test_exact_native_drift(self):
        import validate_residual as v
        for path in v.REVIEWED_NATIVE:
            self.assertTrue(v.reviewed_native(path))
        self.assertFalse(v.reviewed_native("native/abi/zfl_live.rs"))
    def test_unreviewed_native_drift_rejected(self):
        from unittest.mock import patch
        import validate_residual as v
        path="native/ui/ZFLLiveBackend.m"
        with patch.object(v,"git",return_value="0"*40),patch.object(v,"blob",return_value=v.REVIEWED_NATIVE[path]):
            self.assertFalse(v.reviewed_native(path))
    def test_reviewed_drift_still_stale_for_reuse(self):
        row=self.seed["rows"]["P7-01"]
        from validate_residual import REVIEWED_NATIVE
        def lookup(*args):
            path=args[-1].split(":",1)[1]
            return REVIEWED_NATIVE.get(path,next(r["blob"] for r in row["source_refs"] if r["path"]==path))
        changes=c.source_status(row,self.commit,lookup)
        self.assertIn("native/ui/ZFLLiveBackend.m",{x["path"] for x in changes})
