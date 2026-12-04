#!/usr/bin/env python3
"""Local append-only execution journal; structural evidence, not proof of test semantics."""
import argparse
import ast
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
from datetime import datetime, timezone
sys.dont_write_bytecode = True
from validate_readiness import load, validate as validate_go
from validate_backlog import validate as validate_backlog
import cloud_contract as cloud
import cloud_evidence as ce
import cloud_budget as budget
import ci_global as cg

ROOT = Path(__file__).resolve().parents[1]
SHA = re.compile(r"[0-9a-f]{40}")
DIGEST = re.compile(r"[0-9a-f]{64}")
DONE = {"IMPLEMENTED", "ACCEPTED", "DISPOSITIONED"}
# A completed implementation is eligible for downstream coding, not final acceptance.
HOST_MARKERS = {
    "fast": "PASS: current fast host (",
    "global": "PASS: global host (fast + identity + all native contracts + upstream crypto/stream + codecs)",
}
def require(ok, message):
    if not ok:
        raise ValueError(message)
def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True, stderr=subprocess.DEVNULL).strip()
def head():
    return git("rev-parse", "HEAD")
def ancestor(a,b):
    require(isinstance(a,str) and SHA.fullmatch(a) and isinstance(b,str) and SHA.fullmatch(b),"invalid commit pin")
    try:
        git("merge-base","--is-ancestor",a,b)
        return True
    except subprocess.CalledProcessError:
        return False
def clean():
    require(not git("status","--porcelain","--untracked-files=all"),"dirty worktree: commit or preserve changes first")
def digest(data):
    return hashlib.sha256(data).hexdigest()
def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(",",":"), ensure_ascii=True).encode()
def now():
    return datetime.now(timezone.utc).isoformat()
def read_json(path):
    return load(path.read_text())
def approved(go_ref):
    require(SHA.fullmatch(go_ref),"GO reference must be exact commit SHA")
    go=load(git("show",go_ref+":agy/readiness.json"))
    require(validate_go(go) is None and go["decision"]=="GO","preparation is not GO")
    control=load(git("show",go_ref+":agy/backlog.json"))
    launch=control["launch_sha"]
    require(isinstance(launch,str) and SHA.fullmatch(launch) and ancestor(launch,go_ref),"missing/reversed launch pin")
    original=load(git("show",launch+":agy/backlog.json"))
    # Control commit can add the launch pin without a self-referential commit hash.
    require(dict(control,launch_sha=original["launch_sha"])==original,"GO backlog differs from candidate")
    validate_backlog(original)
    # Runtime instructions, backlog and guard must remain the approved launch versions.
    require(read_json(ROOT/"agy/backlog.json")==original,"local backlog differs from launch")
    for path in ("AGENTS.md","agy/checkpoint.py","agy/launch-prompt.md","agy/validate_backlog.py",
                 "agy/validate_readiness.py","docs/agy-g13-scope-decision.md",
                 "docs/agy-g11-acceptance.md","docs/agy-g12-upstream-parity.md"):
        require(git("show",launch+":"+path)==(ROOT/path).read_text().strip(),"launch contract changed: "+path)
    return launch,original
def outside(path):
    path=path.resolve()
    require(path!=ROOT and ROOT not in path.parents,"state/evidence must be outside worktree")
    return path
def safe_file(directory,name):
    require(isinstance(name,str) and re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.-]{0,180}",name),"unsafe evidence filename")
    path=directory/name
    require(path.is_file() and not path.is_symlink(),"missing/unsafe evidence "+name)
    return path
def write_new(path,data):
    # Exclusive create, private file; no overwriting evidence.
    fd=os.open(path,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
    with os.fdopen(fd,"wb") as f:
        f.write(data); f.flush(); os.fsync(f.fileno())
def write_state(directory,state):
    fd,name=tempfile.mkstemp(prefix=".journal-",dir=directory)
    try:
        with os.fdopen(fd,"wb") as f:
            f.write(canonical(state)+b"\n"); f.flush(); os.fsync(f.fileno())
        os.replace(name,directory/"journal.json")
        ce.sync_directory(directory)
    finally:
        if os.path.exists(name): os.unlink(name)
def check_target(directory,raw,commit,branch=None):
    """Reuse the original exact-push canary predicate without importing its device CLI."""
    data=load(raw.decode("utf-8"))
    require(set(data)=={"run","jobs","regression","regression_jobs","artifact","archive_sha256",
                        "ipa_sha256","executable_sha256","package_verification"},"invalid target evidence schema")
    run,reg,art=data["run"],data["regression"],data["artifact"]
    require(all(type(x.get("id")) is int and x["id"]>0 for x in (run,reg,art)),
            "invalid run/artifact ID")
    for rows,names in ((data["jobs"],{"gate","rust-armv7"}),
                       (data["regression_jobs"],{"identity","codecs","upstream-media"})):
        require(isinstance(rows,list) and len(rows)==len(names) and
                {j["name"] for j in rows}==names,"missing, extra or duplicate required jobs")
    if branch is not None:
        cloud.target_provenance(data,commit,branch)
        report=check_log(directory,data["package_verification"],commit,"package",branch=branch)
        cloud.package_report(report,data,commit)
        return
    source=git("show","54aff28e0df428d7c4518a3c36244f10dd5db307:scripts/device-canary.py")
    defs=[n for n in ast.parse(source).body if isinstance(n,ast.FunctionDef) and n.name=="media_candidate"]
    require(len(defs)==1,"pinned canary predicate missing")
    scope={"re":re}
    exec(compile(ast.Module(body=defs,type_ignores=[]),"<pinned media_candidate>","exec"),scope)
    require(scope["media_candidate"](run,data["jobs"],reg,data["regression_jobs"],art,
            run["id"],commit,art["id"],art.get("digest","")),"target provenance or required job failed/skipped")
    require(all(isinstance(data[k],str) and DIGEST.fullmatch(data[k]) for k in
                ("archive_sha256","ipa_sha256","executable_sha256")),"missing package digests")
    require("sha256:"+data["archive_sha256"]==art["digest"],"artifact ZIP digest mismatch")
    check_log(directory,data["package_verification"],commit,"package")

def check_log(directory,info,commit,kind=None,success=True,branch=None):
    require(isinstance(info,dict) and set(info)=={"file","sha256","commit","kind","exit_code","command"},"invalid evidence record")
    require(info["commit"]==commit and isinstance(info["sha256"],str) and DIGEST.fullmatch(info["sha256"]),"stale/malformed evidence")
    require(isinstance(info["command"],str) and info["command"].strip(),"missing command")
    require(type(info["exit_code"]) is int and (info["exit_code"]==0 if success else info["exit_code"]!=0),"failed or skipped evidence")
    if kind: require(info["kind"]==kind,"wrong evidence kind")
    path=safe_file(directory,info["file"])
    if branch is not None: ce.private(path)
    raw=path.read_bytes()
    require(raw and digest(raw)==info["sha256"],"evidence bytes changed")
    if kind in HOST_MARKERS:
        require(info["command"]=="python3 scripts/host-regression.py "+kind or
                (kind=="global" and branch is not None and info["command"]==cg.CI_COMMAND),"wrong host command")
        require(HOST_MARKERS[kind] in raw.decode("utf-8","replace"),"host success marker absent")
        require(b"FAIL: host regression" not in raw,"failed host run")
    if kind=="target":
        check_target(directory,raw,commit,branch)
    return raw
def choose(backlog,status,hardening=False):
    for task in backlog["tasks"]:
        tid=task["id"]
        if status.get(tid) in DONE or status.get(tid)=="BLOCKED":
            continue
        if task["phase"]=="FINAL-HARDENING":
            if not hardening or status.get("T26")!="ACCEPTED": continue
        if all(status.get(d) in DONE for d in task["depends"]):
            if tid.startswith("H") and not all(status.get(d) in {"ACCEPTED","DISPOSITIONED"} for d in task["depends"]):
                continue
            return tid
    return None
def check_record(backlog,status,record,previous,directory,is_ancestor=ancestor,branch=None):
    require(set(record)=={"task","status","commit","previous","at","red","fast","evidence","reason","attempts","hardening"},"invalid record fields")
    tid=record["task"]; commit=record["commit"]; result=record["status"]
    require(type(record["hardening"]) is bool,"invalid phase authorization flag")
    require(tid==choose(backlog,status,record["hardening"]),"not first ready unmet task")
    require(record["previous"]==previous and is_ancestor(previous,commit),"stale/divergent checkpoint")
    require(isinstance(record["at"],str) and record["at"],"missing time")
    require(type(record["attempts"]) is int and 0<=record["attempts"]<=2,"attempt limit")
    require(isinstance(record["reason"],str),"invalid reason")
    require(isinstance(record["evidence"],dict),"missing evidence map")
    task=next(t for t in backlog["tasks"] if t["id"]==tid)
    if result=="BLOCKED":
        require(record["reason"].strip() and record["evidence"].keys()=={"blocker"},"missing actual blocker evidence")
        check_log(directory,record["evidence"]["blocker"],commit,"blocker",False,branch=branch)
        require(record["red"] is None and record["fast"] is None,"blocked record may not claim completion")
        return
    require(not record["reason"],"success with unresolved reason")
    if result=="DISPOSITIONED":
        require(tid=="H04" and record["evidence"].keys()=={"owner"},"only H04 explicit disposition allowed")
        check_log(directory,record["evidence"]["owner"],commit,"owner",branch=branch)
        require(record["red"] is None and record["fast"] is None,"disposition is not implementation")
        return
    require(result==("ACCEPTED" if tid=="T26" or tid.startswith("H") else "IMPLEMENTED"),"invalid completion level")
    check_log(directory,record["fast"],commit,"fast",branch=branch)
    if branch is not None: ce.actual_capture(directory,record["fast"])
    red=record["red"]
    require(isinstance(red,dict) and red.get("kind") in ("red","existing"),"RED or existing behavior evidence required")
    # RED may be from an ancestor commit, but never a future or unrelated revision.
    require(is_ancestor(previous,red["commit"]) and is_ancestor(red["commit"],commit),"RED evidence outside task interval")
    check_log(directory,red,red["commit"],red["kind"],red["kind"]=="existing",branch=branch)
    if branch is not None:
        ce.actual_capture(directory,red)
        if red["kind"]=="existing": require(red["commit"]==commit,"existing behavior must be checked at current commit")
    expected=set(task["trace"]) or {"T02"}
    if tid=="T26":
        expected={row for row in backlog["rows"] if not row.startswith("P8-FINAL-")}
        expected.update(("global","target","physical","authorization"))
    elif tid=="T25":
        expected.update(("global","target"))
    elif tid=="T02":
        expected.add("target")
    elif tid=="H05":
        expected.update(backlog["rows"])
        expected.update(("global","target","physical","authorization"))
    require(set(record["evidence"])==expected,"missing or unexpected acceptance evidence")
    for key,info in record["evidence"].items():
        kind=key if key in {"global","target","physical","authorization"} else ("accepted-row" if result=="ACCEPTED" else "implemented-row")
        if tid=="H05" and key=="P8-FINAL-04" and status.get("H04")=="DISPOSITIONED":
            kind="owner"
        raw=check_log(directory,info,commit,kind,branch=branch)
        if branch is not None:
            if key=="global": ce.actual_capture(directory,info)
            elif kind in {"accepted-row","implemented-row"} and key!="T02":
                ce.row_report(directory,raw,commit,key,result=="ACCEPTED",lambda d,i,c,k:check_log(d,i,c,k,branch=branch))
    if branch is not None:
        reader=lambda d,i,c,k:check_log(d,i,c,k,branch=branch)
        if tid=="T02": ce.call_feasibility(directory,record,reader)
        if tid in {"T26","H05"}: ce.final_reports(directory,record,reader,tid=="H05")
    # Physical/service acceptance is intentionally not inferred from host logs.
def validate_journal(state,backlog,launch,go_ref,directory,is_ancestor=ancestor,branch=None,control=None):
    require(set(state)=={"schema","launch","go_ref","backlog_sha256","records","tip"} and state["schema"]==1,"invalid journal")
    require(state["launch"]==launch and state["go_ref"]==go_ref and state["backlog_sha256"]==digest(canonical(backlog)),"stale launch/backlog")
    status={}; previous=launch
    for rec in state["records"]:
        if control is not None:
            budget.read_admission(directory,control,go_ref,previous,rec["task"],rec["hardening"])
        check_record(backlog,status,rec,previous,directory,is_ancestor,branch)
        status[rec["task"]]=rec["status"]; previous=rec["commit"]
    require(state["tip"]==previous,"journal tip mismatch")
    return status
def capture(directory,mode,test=None):
    clean(); commit=head()
    if mode in {"fast","global"}:
        require(test is None,"unexpected test argument")
        command=["python3","scripts/host-regression.py",mode]
    else:
        require(mode in {"red","existing","row-test"},"invalid capture mode")
        command=ce.command_for_test(ROOT,git,test)
    # Capture actual subprocess exit status and output, not an asserted success.
    with tempfile.NamedTemporaryFile(prefix="host-",suffix=".log",dir=directory,delete=False) as out:
        print("Executing "+" ".join(command),flush=True)
        result=subprocess.run(command,cwd=ROOT,stdout=out,stderr=subprocess.STDOUT)
        out.flush(); os.fsync(out.fileno())
        path=Path(out.name)
    clean(); require(head()==commit,"HEAD changed during test")
    info={"file":path.name,"sha256":digest(path.read_bytes()),"commit":commit,
          "kind":mode,"exit_code":result.returncode,"command":" ".join(command)}
    write_new(path.with_suffix(".json"),canonical(info)+b"\n")
    ce.sync_directory(directory)
    print(json.dumps(info,indent=2))
    return result.returncode

def run_action(args,directory,launch,backlog,control,seed):
    # All actions after initialization hold one nonblocking writer lock.
    with ce.locked(directory):
        return locked_action(args,directory,launch,backlog,control,seed)

def locked_action(args,directory,launch,backlog,control,seed):
    scope=budget.execution_scope(control)
    require(scope!="code-ci-only" or not args.hardening_authorized,"hardening outside authorized execution scope")
    state_path=safe_file(directory,"journal.json"); ce.private(state_path)
    state=read_json(state_path)
    status=validate_journal(state,backlog,launch,args.go_ref,directory,branch=control["branch"],control=control)
    require(ancestor(state["tip"],head()),"stale/divergent worktree")
    if args.action=="import-global-ci":
        require(args.run_id is not None and args.artifact_id is not None,"exact CI run/artifact IDs required")
        return cg.collect(directory,head(),control["branch"],args.run_id,args.artifact_id)
    if args.action.startswith("capture-"):
        return capture(directory,args.action.removeprefix("capture-"),args.test)
    if args.action=="record":
        require(args.record is not None,"record JSON required")
        path=safe_file(directory,args.record.name); ce.private(path)
        rec=read_json(path)
        require(rec["commit"]==head(),"record not at exact current HEAD")
        require(rec["hardening"]==args.hardening_authorized,"hardening flag mismatch")
        budget.read_admission(directory,control,args.go_ref,state["tip"],rec["task"],rec["hardening"])
        check_record(backlog,status,rec,state["tip"],directory,branch=control["branch"])
        state["records"].append(rec); state["tip"]=head()
        write_state(directory,state)
        print("Recorded "+rec["task"]+" "+rec["status"])
        return 0
    require(head()==state["tip"],"unrecorded commits: inspect and record actual evidence before selecting another task")
    tid=choose(backlog,status,args.hardening_authorized)
    if tid and not budget.permitted_task(control,tid,args.hardening_authorized):
        print(json.dumps({"next":None,"stop":"PHYSICAL_HANDOFF_REQUIRED","tip":state["tip"],
                         "final_implementation_accepted":False,"remaining":[t["id"] for t in backlog["tasks"] if status.get(t["id"]) not in DONE]},indent=2))
        return 0
    if tid:
        decision=budget.admit(directory,control,args.go_ref,state["tip"],tid,
                              args.hardening_authorized,write_new)
        if not decision["allow_new_task"]:
            stop="DEADLINE_RESERVE" if decision.get("mode")=="provider-enforced" else "QUOTA_RESERVE"
            print(json.dumps({"next":None,"stop":stop,"budget":decision,"tip":state["tip"]},indent=2))
            return 0
        task=next(t for t in backlog["tasks"] if t["id"]==tid)
        print(json.dumps({"task":task,"rows":{k:backlog["rows"][k] for k in task["trace"]},"residual":cloud.task_context(seed,task,state["tip"],git),"budget":decision,"tip":state["tip"]},indent=2))
    else:
        print(json.dumps({"next":None,"final_implementation_accepted":status.get("T26")=="ACCEPTED",
               "remaining":[t["id"] for t in backlog["tasks"] if status.get(t["id"]) not in DONE],
               "blocked":[k for k,v in status.items() if v=="BLOCKED"]},indent=2))
    return 0

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--state-dir",required=True,type=Path)
    parser.add_argument("--go-ref",required=True)
    parser.add_argument("action",choices=("init","next","capture-fast","capture-global","capture-red","capture-existing","capture-row-test","import-global-ci","record"))
    parser.add_argument("--record",type=Path)
    parser.add_argument("--run-id",type=int)
    parser.add_argument("--artifact-id",type=int)
    parser.add_argument("--test",help="committed offline scripts/test-*.py basename")
    parser.add_argument("--hardening-authorized",action="store_true",help="only with explicit owner authorization and sufficient measured quota")
    args=parser.parse_args()
    try:
        directory=outside(args.state_dir); launch,backlog=approved(args.go_ref)
        control=cloud.load_control(git,args.go_ref,launch,ROOT)
        seed=read_json(ROOT/"agy/residual.json")
        require(git("branch","--show-current")==control["branch"],"not authorized cloud implementation branch")
        clean()
        if args.action=="init":
            budget.initial_check(control)
            require(head()==launch,"initial HEAD must equal exact launch candidate")
            directory.mkdir(mode=0o700,parents=True,exist_ok=False)
            write_state(directory,{"schema":1,"launch":launch,"go_ref":args.go_ref,
                        "backlog_sha256":digest(canonical(backlog)),"records":[],"tip":launch})
            print("Initialized; no task accepted.")
            return 0
        return run_action(args,directory,launch,backlog,control,seed)
    except (ValueError,KeyError,TypeError,OSError,subprocess.CalledProcessError) as exc:
        print("FAIL: checkpoint: "+str(exc),file=sys.stderr)
        return 1
if __name__=="__main__":
    raise SystemExit(main())
