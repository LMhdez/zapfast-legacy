"""Exact CI global capture and import; no device actions or remote writes."""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time
import zipfile
import cloud_evidence as ce
from qualify_residual import evidence_from_log
from validate_readiness import load

REPO="LMhdez/zapfast-legacy"
WORKFLOW=".github/workflows/agy-global-evidence.yml"
COMMAND="python3 scripts/host-regression.py global"
CI_COMMAND="github-actions:"+COMMAND
MARKER=b"PASS: global host (fast + identity + all native contracts + upstream crypto/stream + codecs)"
LIMIT=64*1024*1024
BRANCHES={"prep/agy-oneshot","implementation/agy-oneshot","implementation/agy-final-offline","fix/agy-audit-01"}
RESIDUAL_BASELINE="4c12ee84583f15aaec8ccb8250683f70a8a7c6cf"
PARITY_BRANCH="implementation/full-product-parity"
PARITY_BRANCHES={PARITY_BRANCH,"fix/startup-singleton-deadlock"}
PARITY_BASELINE="5717cff752685c9d0567b179ce270db50c76fced"
PARITY_CORE=b"PASS: parity Rust unit tests and C99 core ABI"
PARITY_TOUR=rb"PASS: parity tour executed ([1-9][0-9]*) core ABI fixtures"
PARITY_INTEGRATION=(
    b"test zfl_live::agy_fix_01_tests::imp_001_004_005_006_008_production_routes_integration ... ok",
    b"test zfl_live::agy_fix_01_tests::imp_017_aux_deletion_replacement_and_rollback_fail_closed ... ok",
    b"test zfl_live::agy_fix_01_tests::imp_017_aux_crash_windows_preserve_h02_h03_h04 ... ok",
)
require=ce.require

def residual_required(branch,commit):
    return branch=="fix/agy-audit-01" and commit!=RESIDUAL_BASELINE

def parity_evidence(log):
    lines=log.splitlines()
    tour=[m for line in lines if (m:=re.fullmatch(PARITY_TOUR,line))]
    require(lines.count(PARITY_CORE)==1 and len(tour)==1 and int(tour[0][1])>=21
            and all(lines.count(test)==1 for test in PARITY_INTEGRATION),
            "missing mandatory parity behavioral test results")
    return {"core_unit_and_c99":True,"executed_core_tour_fixtures":int(tour[0][1]),
            "production_integration_tests":len(PARITY_INTEGRATION)}

def digest(raw): return hashlib.sha256(raw).hexdigest()
def canonical(value): return json.dumps(value,sort_keys=True,separators=(",",":")).encode()
def pos(n): return type(n) is int and n>0
def success(x): return x.get("status")=="completed" and x.get("conclusion")=="success"
def private_read(path,limit=LIMIT):
    ce.private(path)
    require(path.stat().st_size<=limit,"oversize CI evidence")
    return path.read_bytes()

def provenance(meta,commit,branch,run_id,artifact_id):
    require((branch in BRANCHES or branch in PARITY_BRANCHES)
            and re.fullmatch(r"[a-f0-9]{40}",commit) and pos(run_id) and pos(artifact_id),"invalid CI identity")
    require(set(meta)=={"run","jobs","artifact"},"invalid CI metadata fields")
    run,jobs,art=meta["run"],meta["jobs"],meta["artifact"]
    attempt=run.get("run_attempt")
    require(run.get("id")==run_id and pos(attempt) and run.get("head_sha")==commit
            and run.get("head_branch")==branch and run.get("path")==WORKFLOW and run.get("event")=="push"
            and run.get("repository")==REPO and run.get("head_repository")==REPO and success(run),"CI run provenance")
    require(isinstance(jobs,list) and len(jobs)==1,"CI required job inventory")
    job=jobs[0]
    require(pos(job.get("id")) and job.get("run_id")==run_id and job.get("run_attempt")==attempt
            and job.get("name")=="global" and success(job),"CI global job failed/skipped")
    steps=job.get("steps",[])
    steps_required=("Execute exact global capture","Upload exact global evidence")
    if branch in PARITY_BRANCHES:
        steps_required+=("Prepare pinned parity host dependencies",)
    for name in steps_required:
        matches=[s for s in steps if s.get("name")==name]
        require(len(matches)==1 and success(matches[0]),"CI required step failed/skipped: "+name)
    origin=art.get("workflow_run") or {}
    require(art.get("id")==artifact_id and art.get("name")=="agy-global-evidence-"+str(attempt)
            and art.get("expired") is False and origin.get("id")==run_id
            and origin.get("head_sha")==commit and origin.get("head_branch")==branch
            and isinstance(art.get("digest"),str) and re.fullmatch(r"sha256:[a-f0-9]{64}",art["digest"])
            and pos(art.get("size_in_bytes")) and art["size_in_bytes"]<=LIMIT,"CI artifact provenance")
    return attempt

def verified_zip(meta,raw,commit,branch,run_id,artifact_id):
    attempt=provenance(meta,commit,branch,run_id,artifact_id)
    art=meta["artifact"]
    require(len(raw)==art["size_in_bytes"] and "sha256:"+digest(raw)==art["digest"],"CI ZIP digest/size mismatch")
    with zipfile.ZipFile(io.BytesIO(raw)) as z:
        require(sorted(z.namelist())==["capture.json","global.log"],"CI ZIP inventory")
        require(all(0<x.file_size<=LIMIT for x in z.infolist()),"CI ZIP member size")
        require(z.getinfo("capture.json").file_size<=16384,"CI manifest size")
        manifest=load(z.read("capture.json").decode("utf-8"))
        log=z.read("global.log")
    fields={"schema","repository","workflow","branch","commit","run_id","attempt","command","exit_code","log_sha256","elapsed_ms"}
    parity=branch in PARITY_BRANCHES
    attested=parity or residual_required(branch,commit)
    if attested:
        fields.add("required_agy_tests")
    if parity:
        fields.update(("parity_baseline","parity_behavior"))
    require(set(manifest)==fields,"CI manifest schema")
    require(manifest["schema"]==(3 if parity else 2 if attested else 1) and manifest["repository"]==REPO and manifest["workflow"]==WORKFLOW
            and manifest["branch"]==branch and manifest["commit"]==commit and manifest["run_id"]==run_id
            and manifest["attempt"]==attempt and manifest["command"]==COMMAND
            and type(manifest["exit_code"]) is int and manifest["exit_code"]==0 and pos(manifest["elapsed_ms"])
            and manifest["log_sha256"]==digest(log),"CI capture manifest mismatch")
    require(log.splitlines()[-1:]==[MARKER] and b"FAIL: host regression" not in log,"CI full global success marker missing")
    if attested:
        require(manifest["required_agy_tests"]==evidence_from_log(log),"CI required AGY test results mismatch")
    if parity:
        require(manifest["parity_baseline"]==PARITY_BASELINE
                and manifest["parity_behavior"]==parity_evidence(log),"CI parity evidence mismatch")
    return log,manifest

def verify_saved(directory,info,branch):
    name=info["file"]
    require(re.fullmatch(r"ci-global-[1-9][0-9]*-[1-9][0-9]*\.log",name),"invalid CI log name")
    path=directory/name
    meta=load(private_read(path.with_suffix(".ci.json"),1024*1024).decode("utf-8"))
    raw=private_read(path.with_suffix(".zip"))
    log,_=verified_zip(meta,raw,info["commit"],branch,meta["run"]["id"],meta["artifact"]["id"])
    require(name=="ci-global-%d-%d.log"%(meta["run"]["id"],meta["artifact"]["id"])
            and info["kind"]=="global" and info["command"]==CI_COMMAND and info["exit_code"]==0
            and info["sha256"]==digest(log) and private_read(path)==log,"CI evidence mismatch")

def api(path):
    return subprocess.check_output(["gh","api","--hostname","github.com","repos/"+REPO+path],
                                   timeout=60,stderr=subprocess.DEVNULL)
def metadata(run_id,artifact_id):
    run=load(api("/actions/runs/"+str(run_id)).decode())
    attempt=run["run_attempt"]; require(pos(attempt),"invalid attempt")
    jobs=load(api("/actions/runs/%d/attempts/%d/jobs?per_page=100"%(run_id,attempt)).decode())
    require(jobs["total_count"]==1 and len(jobs["jobs"])==1,"CI job count")
    art=load(api("/actions/artifacts/"+str(artifact_id)).decode())
    def pick(x,keys): return {k:x.get(k) for k in keys.split()}
    run_out=pick(run,"id run_attempt head_sha head_branch path event status conclusion")
    run_out.update(repository=run.get("repository",{}).get("full_name"),head_repository=run.get("head_repository",{}).get("full_name"))
    job=jobs["jobs"][0]
    job_out=pick(job,"id run_id run_attempt name status conclusion")
    job_out["steps"]=[pick(s,"name status conclusion") for s in job.get("steps",[])]
    art_out=pick(art,"id name expired digest size_in_bytes workflow_run")
    return {"run":run_out,"jobs":[job_out],"artifact":art_out}

def write_new(path,raw):
    fd=os.open(path,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
    with os.fdopen(fd,"wb") as out:
        out.write(raw);out.flush();os.fsync(out.fileno())

def collect(directory,commit,branch,run_id,artifact_id):
    require(pos(run_id) and pos(artifact_id),"invalid CI run/artifact IDs")
    ce.private(directory,True)
    meta=metadata(run_id,artifact_id)
    provenance(meta,commit,branch,run_id,artifact_id)
    raw=api("/actions/artifacts/%d/zip"%artifact_id)
    log,manifest=verified_zip(meta,raw,commit,branch,run_id,artifact_id)
    path=directory/("ci-global-%d-%d.log"%(run_id,artifact_id))
    info=dict(file=path.name,sha256=digest(log),commit=commit,kind="global",exit_code=0,command=CI_COMMAND)
    # Exclusive publication; incomplete imports cannot pass replay.
    for p in (path,path.with_suffix(".zip"),path.with_suffix(".ci.json")):
        require(not p.exists() and not p.is_symlink(),"CI evidence already exists; verify saved evidence instead")
    write_new(path.with_suffix(".zip"),raw)
    write_new(path.with_suffix(".ci.json"),canonical(meta)+b"\n")
    write_new(path,log)
    ce.sync_directory(directory)
    verify_saved(directory,info,branch)
    print(json.dumps({"capture":info,"manifest":manifest},indent=2))
    return 0

def produce(directory):
    import checkpoint as c
    branch=os.environ["GITHUB_REF_NAME"]; commit=os.environ["GITHUB_SHA"]
    require(os.environ["GITHUB_REPOSITORY"]==REPO and os.environ["GITHUB_EVENT_NAME"]=="push"
            and (branch in BRANCHES or branch in PARITY_BRANCHES) and c.head()==commit,"not exact CI source")
    if branch in PARITY_BRANCHES:
        require(commit!=PARITY_BASELINE and subprocess.run(
            ["git","merge-base","--is-ancestor",PARITY_BASELINE,commit],cwd=c.ROOT,
        ).returncode==0,"parity baseline ancestry mismatch")
    c.clean()
    directory=c.outside(directory);directory.mkdir(mode=0o700,parents=True,exist_ok=False)
    path=directory/"global.log";t0=time.monotonic()
    with path.open("xb") as out:
        os.chmod(path,0o600)
        result=subprocess.run(COMMAND.split(),cwd=c.ROOT,stdout=out,stderr=subprocess.STDOUT)
        out.flush();os.fsync(out.fileno())
    c.clean();require(c.head()==commit,"CI source changed")
    log=private_read(path)
    manifest=dict(schema=1,repository=REPO,workflow=WORKFLOW,branch=branch,commit=commit,
                  run_id=int(os.environ["GITHUB_RUN_ID"]),attempt=int(os.environ["GITHUB_RUN_ATTEMPT"]),
                  command=COMMAND,exit_code=result.returncode,log_sha256=digest(log),
                  elapsed_ms=max(1,round((time.monotonic()-t0)*1000)))
    if branch in PARITY_BRANCHES:
        manifest.update(schema=3,parity_baseline=PARITY_BASELINE,parity_behavior={},required_agy_tests=[])
        if result.returncode==0:
            manifest.update(parity_behavior=parity_evidence(log),required_agy_tests=evidence_from_log(log))
    elif residual_required(branch,commit):
        manifest.update(schema=2,required_agy_tests=[])
        if result.returncode==0:
            manifest["required_agy_tests"]=evidence_from_log(log)
    write_new(directory/"capture.json",canonical(manifest)+b"\n")
    ce.sync_directory(directory)
    print(json.dumps(manifest),flush=True)
    print(log.decode("utf-8","replace").splitlines()[-1:] or "no log",flush=True)
    return 0 if result.returncode==0 and log.splitlines()[-1:]==[MARKER] else 1

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action",choices=("produce","diagnose"))
    parser.add_argument("--directory",required=True,type=Path)
    parser.add_argument("--run-id",type=int);parser.add_argument("--artifact-id",type=int)
    args=parser.parse_args()
    try:
        if args.action=="produce":return produce(args.directory)
        import checkpoint as c
        c.clean()
        require(c.validate_go(c.read_json(c.ROOT/"agy/readiness.json"))=="G5.3","diagnostic only at G5.3")
        directory=c.outside(args.directory)
        return collect(directory,c.head(),"prep/agy-oneshot",args.run_id,args.artifact_id)
    except (ValueError,TypeError,KeyError,OSError,subprocess.SubprocessError,zipfile.BadZipFile) as exc:
        print("FAIL: CI global: "+str(exc),file=sys.stderr);return 1
if __name__=="__main__":raise SystemExit(main())
