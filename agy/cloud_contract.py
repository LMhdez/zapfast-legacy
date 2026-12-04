#!/usr/bin/env python3
"""Cloud launch policy; pure validation, no push/network/device operations."""
import hashlib
import re
from validate_readiness import load
from cloud_budget import provider_policy

BRANCH="implementation/agy-oneshot"
SEED="2be79b5865b9e42bc6c58da52d12eec3a9e03821"
REPOSITORY="LMhdez/zapfast-legacy"
SHA=re.compile(r"[a-f0-9]{40}")
HEX=re.compile(r"[a-f0-9]{64}")
CONTRACT_PATH="agy/cloud-go.json"

def require(ok,msg):
    if not ok: raise ValueError(msg)
def digest(raw): return hashlib.sha256(raw).hexdigest()

def load_control(git,go_ref,launch,root):
    control=load(git("show",go_ref+":"+CONTRACT_PATH))
    fields={"schema","repository","branch","launch","seed","seed_sha256","backlog_sha256","model","effort","cloud_evidence"}
    require(type(control.get("schema")) is int and control["schema"] in (1,2,3,4),"invalid cloud GO schema")
    extra={1:set(),2:{"budget_policy"},3:{"budget_policy","execution_scope","permission_preset"},4:{"budget_policy","execution_scope","permission_preset"}}[control["schema"]]
    require(set(control)==fields | extra,"invalid cloud GO fields")
    provider_policy(control)
    require(control["repository"]==REPOSITORY and control["branch"]==BRANCH and control["launch"]==launch and control["seed"]==SEED,"wrong cloud launch identity")
    for k in ("model","effort","cloud_evidence"):
        require(isinstance(control[k],str) and bool(control[k].strip()),"missing actual cloud "+k)
    m=re.fullmatch(r"https://github.com/LMhdez/zapfast-legacy/blob/([a-f0-9]{40})/([A-Za-z0-9_.\-/]+)",control["cloud_evidence"])
    require(m and all(x not in ("",".","..") for x in m[2].split("/")) and git("cat-file","-t",m[1]+":"+m[2])=="blob","unverified cloud evidence object")
    for path,key in (("agy/residual.json","seed_sha256"),("agy/backlog.json","backlog_sha256")):
        raw=(root/path).read_bytes()
        require(HEX.fullmatch(control[key]) and digest(raw)==control[key],"cloud input hash mismatch: "+path)
        require(git("rev-parse",launch+":"+path)==git("hash-object",str(root/path)),"launch input changed: "+path)
    require(git("rev-parse",SEED+":agy/residual.json")==git("rev-parse",launch+":agy/residual.json"),"R2 seed changed")
    for path in ("agy/cloud_contract.py","agy/cloud_evidence.py","agy/cloud_budget.py","agy/checkpoint.py","agy/launch-prompt.md","AGENTS.md","agy/ci_global.py",".github/workflows/agy-global-evidence.yml"):
        require(git("rev-parse",launch+":"+path)==git("hash-object",str(root/path)),"cloud contract changed: "+path)
    return control

def source_status(row,commit,git):
    changed=[]
    for ref in row["source_refs"]:
        try: actual=git("rev-parse","--verify",commit+":"+ref["path"])
        except Exception: actual=None
        if actual!=ref["blob"]: changed.append({"path":ref["path"],"seed_blob":ref["blob"],"current_blob":actual})
    return changed

def task_context(seed,task,commit,git):
    require(seed["status"]=="CANDIDATE","unexpected seed acceptance")
    entry=next(x for x in seed["tasks"] if x["id"]==task["id"])
    require(entry["trace"]==task["trace"] and entry["depends"]==task["depends"],"residual task mismatch")
    rows={}
    for k in task["trace"]:
        r=seed["rows"][k]
        changed=source_status(r,commit,git)
        rows[k]={"state":r["state"],"scope":r["scope"],"next":r["next"],
                 "observation":r["current_observation"],"historical_observations":r["evidence"],
                 "stale_sources":changed,"reuse":"RECHECK_REQUIRED" if changed else "VERIFY_BEHAVIOR_BEFORE_REUSE",
                 "acceptance_status":"UNQUALIFIED_FINAL"}
    constraints=list(entry["constraints"])
    if task["id"] in {"T20","T21","T24","T25","T26"}:
        constraints.append("CI89 original binary: operator-reported 14 offline requests, ten negative/four positive; new SSH file-policy hardening unqualified physically. See docs/development-roadmap.md at 67038c5231f13dcd72789f2f2960c9b947d3f653. No account authorization; background cancellation and normal runtime exclusion remain pending. Historical scope only.")
    return {"disposition":entry["disposition"],"constraints":constraints,"rows":rows,
            "seed_is_history":True,"skip_qualification":False}

def target_provenance(data,commit,branch):
    """Separate exact cloud branch predicate; historical device predicate unchanged."""
    require(branch==BRANCH and SHA.fullmatch(commit),"unauthorized cloud branch/commit")
    run,reg,art=data["run"],data["regression"],data["artifact"]
    def positive_id(x): return type(x) is int and x>0
    for obj,path in ((run,".github/workflows/zapfast-p43.yml"),(reg,".github/workflows/zapfast-p69-identity.yml")):
        require(positive_id(obj.get("id")) and obj.get("head_sha")==commit and obj.get("head_branch")==branch
                and obj.get("path")==path and obj.get("event")=="push"
                and obj.get("status")=="completed" and obj.get("conclusion")=="success","cloud exact push provenance")
    require(run["id"]!=reg["id"],"duplicate run")
    for jobs,names in ((data["jobs"],{"gate","rust-armv7"}),(data["regression_jobs"],{"identity","codecs","upstream-media"})):
        require(len(jobs)==len(names) and {j["name"] for j in jobs}==names
                and all(j["status"]=="completed" and j["conclusion"]=="success" for j in jobs),"cloud required jobs failed/skipped")
    origin=art.get("workflow_run") or {}
    require(positive_id(art.get("id")) and art.get("name")=="zapfast-p43-evidence" and art.get("expired") is False
            and origin.get("id")==run["id"] and origin.get("head_sha")==commit and origin.get("head_branch")==branch,
            "cloud normal artifact origin")
    require(all(isinstance(data.get(k),str) and HEX.fullmatch(data[k]) for k in ("archive_sha256","ipa_sha256","executable_sha256"))
            and art.get("digest")=="sha256:"+data["archive_sha256"],"cloud package digests")
    return True

def package_report(raw,data,commit):
    """Bind audit JSON to exact candidate, not arbitrary success-marker text."""
    reports=[]
    for line in raw.decode("utf-8").splitlines():
        try: value=load(line)
        except (ValueError,TypeError): continue
        if isinstance(value,dict) and {"run","head","artifact","artifact_digest","ipa_sha256","executable_sha256"}<=set(value):
            reports.append(value)
    require(len(reports)==1,"missing/ambiguous package audit report")
    p=reports[0]
    require(p["run"]==data["run"]["id"] and p["head"]==commit and p["artifact"]==data["artifact"]["id"]
            and p["artifact_digest"]==data["artifact"]["digest"] and p["ipa_sha256"]==data["ipa_sha256"]
            and p["executable_sha256"]==data["executable_sha256"],"package report mismatch")
    require(p.get("embedded_der_matches_xml") is True and p.get("device_changed") is False
            and p.get("deployment")=="9.3" and p.get("qualification_mode")=="normal"
            and p.get("ssh_markers_absent") is True,"package normal-mode audit missing")
    return True
