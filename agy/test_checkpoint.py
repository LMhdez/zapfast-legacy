import copy,json,tempfile,unittest
from pathlib import Path
from unittest.mock import patch
import checkpoint as c
class Journal(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.dir=Path(self.temp.name)
        self.b=c.read_json(c.ROOT/"agy/backlog.json")
        self.launch="a"*40; self.commit="b"*40
        self.go="c"*40
    def log(self,kind,success=True,commit=None):
        path=self.dir/(kind+".log")
        text=c.HOST_MARKERS.get(kind,"observed evidence")+"\n"
        path.write_text(text)
        return {"file":path.name,"sha256":c.digest(path.read_bytes()),"commit":commit or self.commit,
                "kind":kind,"exit_code":0 if success else 1,
                "command":"python3 scripts/host-regression.py "+kind if kind in c.HOST_MARKERS else "synthetic test command"}
    def record(self):
        return dict(task="T01",status="IMPLEMENTED",commit=self.commit,previous=self.launch,at="2026-12-04T00:00:00Z",
                    red=self.log("red",False,self.launch),fast=self.log("fast"),
                    evidence={x:self.log("implemented-row") for x in self.b["tasks"][0]["trace"]},
                    reason="",attempts=1,hardening=False)
    def check(self,r,status=None):
        c.check_record(self.b,status or {},r,self.launch,self.dir,lambda a,b:a in (self.launch,self.commit) and b in (self.launch,self.commit))
    def test_select_first(self):
        self.assertEqual(c.choose(self.b,{}),"T01")
        self.assertEqual(c.choose(self.b,{"T01":"IMPLEMENTED"}),"T02")
        self.assertEqual(c.choose(self.b,{"T01":"IMPLEMENTED","T02":"BLOCKED"}),"T03")
    def test_success_and_resume(self):
        r=self.record()
        s=dict(schema=1,launch=self.launch,go_ref=self.go,backlog_sha256=c.digest(c.canonical(self.b)),records=[r],tip=self.commit)
        status=c.validate_journal(s,self.b,self.launch,self.go,self.dir,lambda a,b:True)
        self.assertEqual(status,{"T01":"IMPLEMENTED"})
    def test_missing_evidence(self):
        r=self.record();r["evidence"].pop("P0-01")
        with self.assertRaisesRegex(ValueError,"missing or unexpected"):self.check(r)
    def test_tampered_log(self):
        r=self.record();(self.dir/"fast.log").write_text("PASS")
        with self.assertRaisesRegex(ValueError,"bytes changed"):self.check(r)
    def test_stale_log(self):
        r=self.record();r["fast"]["commit"]=self.launch
        with self.assertRaisesRegex(ValueError,"stale"):self.check(r)
    def test_skipped_test(self):
        r=self.record();r["fast"]["exit_code"]=None
        with self.assertRaisesRegex(ValueError,"failed or skipped"):self.check(r)
    def test_fake_pass(self):
        r=self.record();r["status"]="ACCEPTED"
        with self.assertRaisesRegex(ValueError,"completion level"):self.check(r)
    def test_dependency_violation(self):
        r=self.record();r["task"]="T23"
        with self.assertRaisesRegex(ValueError,"first ready"):self.check(r)
    def test_stale_baseline(self):
        s=dict(schema=1,launch="d"*40,go_ref=self.go,backlog_sha256=c.digest(c.canonical(self.b)),records=[],tip=self.launch)
        with self.assertRaisesRegex(ValueError,"stale launch"):c.validate_journal(s,self.b,self.launch,self.go,self.dir)
    def test_divergence(self):
        r=self.record();r["previous"]="d"*40
        with self.assertRaisesRegex(ValueError,"stale/divergent"):self.check(r)
    def test_attempt_limit(self):
        r=self.record();r["attempts"]=3
        with self.assertRaisesRegex(ValueError,"attempt limit"):self.check(r)
    def test_blocker(self):
        r=self.record();r.update(status="BLOCKED",reason="actual failure",red=None,fast=None,evidence={"blocker":self.log("blocker",False)})
        self.check(r)
    def test_hardening_gated(self):
        status={t["id"]:"IMPLEMENTED" for t in self.b["tasks"] if t["id"].startswith("T")}
        self.assertIsNone(c.choose(self.b,status,True))
        status["T26"]="ACCEPTED"
        self.assertIsNone(c.choose(self.b,status))
        self.assertEqual(c.choose(self.b,status,True),"H01")
    def test_final_missing_physical(self):
        status={t["id"]:"IMPLEMENTED" for t in self.b["tasks"] if t["id"].startswith("T") and t["id"]!="T26"}
        r=self.record();r.update(task="T26",status="ACCEPTED")
        with self.assertRaisesRegex(ValueError,"missing or unexpected"):self.check(r,status)
    def test_no_go(self):
        with patch.object(c,"git",return_value='{"decision":"NO-GO"}'),patch.object(c,"validate_go",return_value="G4.2"):
            with self.assertRaisesRegex(ValueError,"not GO"):c.approved(self.go)
    def target(self):
        common=dict(head_sha=self.commit,head_branch="qualification/p69-archive-identity",
                    event="push",status="completed",conclusion="success")
        def jobs(names):
            return [dict(name=n,status="completed",conclusion="success") for n in names]
        return dict(run=dict(common,id=11,path=".github/workflows/zapfast-p43.yml"),
                    jobs=jobs(("gate","rust-armv7")),
                    regression=dict(common,id=12,path=".github/workflows/zapfast-p69-identity.yml"),
                    regression_jobs=jobs(("identity","codecs","upstream-media")),
                    artifact=dict(id=13,name="zapfast-p43-evidence",digest="sha256:"+"d"*64,
                                  expired=False,workflow_run=dict(id=11,head_sha=self.commit)),
                    archive_sha256="d"*64,ipa_sha256="e"*64,executable_sha256="f"*64,
                    package_verification=self.log("package"))
    def test_target_exact(self):
        c.check_target(self.dir,c.canonical(self.target()),self.commit)
    def test_target_skipped(self):
        data=self.target();data["jobs"][1]["conclusion"]="skipped"
        with self.assertRaisesRegex(ValueError,"failed/skipped"):
            c.check_target(self.dir,c.canonical(data),self.commit)
    def test_target_stale(self):
        data=self.target();data["regression"]["head_sha"]="a"*40
        with self.assertRaisesRegex(ValueError,"provenance"):
            c.check_target(self.dir,c.canonical(data),self.commit)
    def test_target_bad_digest(self):
        data=self.target();data["archive_sha256"]="0"*64
        with self.assertRaisesRegex(ValueError,"digest mismatch"):
            c.check_target(self.dir,c.canonical(data),self.commit)
    def test_target_missing_duplicate(self):
        for rows in ("jobs","regression_jobs"):
            data=self.target();data[rows].pop()
            with self.assertRaisesRegex(ValueError,"required jobs"):
                c.check_target(self.dir,c.canonical(data),self.commit)
            data=self.target();data[rows].append(data[rows][0])
            with self.assertRaisesRegex(ValueError,"required jobs"):
                c.check_target(self.dir,c.canonical(data),self.commit)
    def test_unsafe_evidence_path(self):
        with self.assertRaises(ValueError):c.safe_file(self.dir,"../secret")
