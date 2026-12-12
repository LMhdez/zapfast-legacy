"""Synthetic provenance tests; no network, no product acceptance."""
import io,json,tempfile,unittest,zipfile
from pathlib import Path
from unittest.mock import patch
import ci_global as g
import cloud_evidence as e
from qualify_residual import MARKER as AGY_MARKER, REQUIRED

class GlobalCI(unittest.TestCase):
    def setUp(self):
        self.commit="a"*40;self.branch="implementation/agy-oneshot"
        ok=dict(status="completed",conclusion="success")
        self.log=b"synthetic fixture\n"+g.MARKER+b"\n"
        self.m=dict(schema=1,repository=g.REPO,workflow=g.WORKFLOW,branch=self.branch,commit=self.commit,
                    run_id=11,attempt=2,command=g.COMMAND,exit_code=0,log_sha256=g.digest(self.log),elapsed_ms=1000)
        self.meta=dict(run=dict(ok,id=11,run_attempt=2,head_sha=self.commit,head_branch=self.branch,
                                path=g.WORKFLOW,event="push",repository=g.REPO,head_repository=g.REPO),
                       jobs=[dict(ok,id=12,run_id=11,run_attempt=2,name="global",
                                  steps=[dict(ok,name=n) for n in ("Execute exact global capture","Upload exact global evidence")])],
                       artifact=dict(id=13,name="agy-global-evidence-2",expired=False,
                                     workflow_run=dict(id=11,head_sha=self.commit,head_branch=self.branch)))
    def archive(self,extra=False):
        f=io.BytesIO()
        with zipfile.ZipFile(f,"w") as z:
            z.writestr("capture.json",json.dumps(self.m));z.writestr("global.log",self.log)
            if extra:z.writestr("../unexpected","x")
        raw=f.getvalue()
        self.meta["artifact"].update(size_in_bytes=len(raw),digest="sha256:"+g.digest(raw))
        return raw
    def verify(self,raw=None):
        return g.verified_zip(self.meta,self.archive() if raw is None else raw,self.commit,self.branch,11,13)
    def test_exact(self):self.assertEqual(self.verify()[0],self.log)
    def test_offline_branch_exact(self):
        self.branch="implementation/agy-final-offline"
        self.m["branch"]=self.branch
        self.meta["run"]["head_branch"]=self.branch
        self.meta["artifact"]["workflow_run"]["head_branch"]=self.branch
        self.assertEqual(self.verify()[0],self.log)
    def test_fix_audit_branch_exact(self):
        self.branch="fix/agy-audit-01"
        self.m["branch"]=self.branch
        self.meta["run"]["head_branch"]=self.branch
        self.meta["artifact"]["workflow_run"]["head_branch"]=self.branch
        self.commit=g.RESIDUAL_BASELINE
        self.m["commit"]=self.commit
        self.meta["run"]["head_sha"]=self.commit
        self.meta["artifact"]["workflow_run"]["head_sha"]=self.commit
        self.assertEqual(self.verify()[0],self.log)
    def test_residual_requires_exact_test_results(self):
        self.branch="fix/agy-audit-01"
        self.m["branch"]=self.branch
        self.meta["run"]["head_branch"]=self.branch
        self.meta["artifact"]["workflow_run"]["head_branch"]=self.branch
        with self.assertRaisesRegex(ValueError,"CI manifest schema"):
            self.verify()
        self.m.update(schema=2,required_agy_tests=sorted(REQUIRED))
        with self.assertRaisesRegex(ValueError,"global log missing exact AGY"):
            self.verify()
        self.log=AGY_MARKER+json.dumps(sorted(REQUIRED)).encode()+b"\n"+self.log
        self.m["log_sha256"]=g.digest(self.log)
        self.assertEqual(self.verify()[0],self.log)
        self.m["required_agy_tests"].pop()
        with self.assertRaisesRegex(ValueError,"required AGY test results mismatch"):
            self.verify()
    def test_offline_branch_does_not_authorize_arbitrary_refs(self):
        self.branch="implementation/agy-final-offline-other"
        self.m["branch"]=self.branch
        self.meta["run"]["head_branch"]=self.branch
        self.meta["artifact"]["workflow_run"]["head_branch"]=self.branch
        with self.assertRaises(ValueError):self.verify()
    def test_parity_requires_exact_steps_and_executed_behavior(self):
        self.branch=g.PARITY_BRANCH
        self.m["branch"]=self.branch
        self.meta["run"]["head_branch"]=self.branch
        self.meta["artifact"]["workflow_run"]["head_branch"]=self.branch
        with self.assertRaisesRegex(ValueError,"required step failed/skipped"):
            self.verify()
        step=dict(name="Prepare pinned parity host dependencies",status="completed",conclusion="success")
        self.meta["jobs"][0]["steps"].append(step)
        agy=AGY_MARKER+json.dumps(sorted(REQUIRED)).encode()+b"\n"
        self.log=agy+self.log
        self.m.update(schema=3,parity_baseline=g.PARITY_BASELINE,
                      parity_behavior={"core_unit_and_c99":True,"executed_core_tour_fixtures":21,
                                       "production_integration_tests":3},
                      required_agy_tests=sorted(REQUIRED),log_sha256=g.digest(self.log))
        with self.assertRaisesRegex(ValueError,"missing mandatory parity"):
            self.verify()
        self.log=g.PARITY_CORE+b"\nPASS: parity tour executed 21 core ABI fixtures\n"+self.log
        self.m["log_sha256"]=g.digest(self.log)
        with self.assertRaisesRegex(ValueError,"missing mandatory parity"):
            self.verify()
        self.log=b"\n".join(g.PARITY_INTEGRATION)+b"\n"+self.log
        self.m["log_sha256"]=g.digest(self.log)
        self.assertEqual(self.verify()[0],self.log)
        self.m["parity_baseline"]="b"*40
        with self.assertRaisesRegex(ValueError,"parity evidence mismatch"):
            self.verify()
        step["conclusion"]="skipped"
        with self.assertRaisesRegex(ValueError,"required step failed/skipped"):
            self.verify()
    def test_startup_fix_branch_requires_parity_steps(self):
        self.branch="fix/startup-singleton-deadlock"
        self.m["branch"]=self.branch
        self.meta["run"]["head_branch"]=self.branch
        self.meta["artifact"]["workflow_run"]["head_branch"]=self.branch
        with self.assertRaisesRegex(ValueError,"required step failed/skipped"):
            self.verify()
    def test_wrong_attempt(self):
        self.m["attempt"]=1
        with self.assertRaises(ValueError):self.verify()
    def test_wrong_branch(self):
        self.meta["run"]["head_branch"]="main"
        with self.assertRaises(ValueError):self.verify()
    def test_wrong_sha(self):
        self.meta["artifact"]["workflow_run"]["head_sha"]="b"*40
        with self.assertRaises(ValueError):self.verify()
    def test_skipped_step(self):
        self.meta["jobs"][0]["steps"][0]["conclusion"]="skipped"
        with self.assertRaises(ValueError):self.verify()
    def test_failure(self):
        self.m["exit_code"]=1
        with self.assertRaises(ValueError):self.verify()
    def test_incomplete(self):
        self.log=b"unfinished";self.m["log_sha256"]=g.digest(self.log)
        with self.assertRaises(ValueError):self.verify()
    def test_wrong_bytes(self):
        raw=self.archive()
        with self.assertRaises(ValueError):self.verify(raw+b"x")
    def test_extra_zip_member(self):
        with self.assertRaises(ValueError):self.verify(self.archive(extra=True))
    def test_expired(self):
        self.meta["artifact"]["expired"]=True
        with self.assertRaises(ValueError):self.verify()
    def test_import_replay(self):
        raw=self.archive()
        with tempfile.TemporaryDirectory() as name:
            d=Path(name)
            with patch.object(g,"metadata",return_value=self.meta),patch.object(g,"api",return_value=raw):
                g.collect(d,self.commit,self.branch,11,13)
            p=d/"ci-global-11-13.log"
            info=dict(file=p.name,sha256=g.digest(self.log),commit=self.commit,kind="global",exit_code=0,command=g.CI_COMMAND)
            e.actual_capture(d,info)
            p.write_bytes(b"modified")
            with self.assertRaises(ValueError):e.actual_capture(d,info)
