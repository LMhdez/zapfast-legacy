#!/usr/bin/env python3
"""Fail closed on residual index provenance/coverage. Not a product acceptance oracle."""
import json,re,subprocess
from functools import lru_cache
from pathlib import Path
from validate_backlog import validate as validate_backlog
ROOT=Path(__file__).resolve().parents[1]
def req(ok,msg):
    if not ok: raise ValueError(msg)
@lru_cache(maxsize=512)
def git(*args):
    try:
        return subprocess.check_output(["git",*args],cwd=ROOT,stderr=subprocess.PIPE,timeout=10).decode("utf-8").rstrip("\n")
    except (subprocess.SubprocessError,UnicodeError) as e:
        raise ValueError("unverified git object: "+str(args)) from e
def sha(x):
    return isinstance(x,str) and re.fullmatch(r"[a-f0-9]{40}",x)
def blob(ref,path):
    req(sha(ref) and isinstance(path,str) and re.fullmatch(r"[A-Za-z0-9_./-]+",path) and ".." not in path.split("/") and not path.startswith("/"),"unsafe source ref")
    x=git("rev-parse","--verify",ref+":"+path)
    req(sha(x) and git("cat-file","-t",x)=="blob","not a blob")
    return x
# R2 seed stays byte-for-byte immutable; only explicitly reviewed R3 workflow
# edits and exact reviewed integration blobs may differ in prep. Other drift fails.
def reviewed_workflow(path,ref):
    if path not in {".github/workflows/zapfast-p43.yml",".github/workflows/zapfast-p69-identity.yml"}: return False
    old=git("show",ref+":"+path)+"\n"
    new=old.replace("prep/agy-oneshot]","prep/agy-oneshot, implementation/agy-oneshot]",1)
    new=new.replace("      - 'scripts/**'\n","      - 'scripts/**'\n      - 'agy/implementation-evidence.json'\n",1)
    if path.endswith("zapfast-p43.yml"):
        new=new.replace("        if: success() && github.ref == 'refs/heads/prep/agy-oneshot' && env.ZFL_SSH_QUALIFICATION == '0'","        if: success() && (github.ref == 'refs/heads/prep/agy-oneshot' || github.ref == 'refs/heads/implementation/agy-oneshot')",1)
        new=new.replace('"$ARTIFACT_DIGEST" "$GITHUB_SHA" "$GITHUB_RUN_ID"','"$ARTIFACT_DIGEST" "$GITHUB_SHA" "$GITHUB_RUN_ID" "$GITHUB_REF_NAME" "$ZFL_SSH_QUALIFICATION"',1)
    return (ROOT/path).read_text()==new

# Exact integration source reconciliation, not fresh functional evidence.
REVIEWED_INTEGRATION="67038c5231f13dcd72789f2f2960c9b947d3f653"
REVIEWED_NATIVE={
    "native/ui/ZFLLiveBackend.m":"41ac0c115f94d5cbfb327807483bc94473cc11f5",
    "native/ui/ZFLSSHQualification.h":"714651362e33d964b429f3a723766484fefdda1f",
}
def reviewed_native(path):
    return path in REVIEWED_NATIVE and blob(REVIEWED_INTEGRATION,path)==REVIEWED_NATIVE[path]==git("hash-object",str(ROOT/path))

def validate(d,b):
    req(validate_backlog(b)==(31,88),"backlog")
    req(d["schema"]==1 and d["plan"]=="AGY-REC-01/R2" and d["status"]=="CANDIDATE","index identity/status")
    s=d["source_snapshot"]
    req(set(s)=={"prep","integration","baseline"} and all(sha(v) for v in s.values()) and s["baseline"]==b["source_baseline"],"snapshot")
    for v in s.values(): req(git("cat-file","-t",v)=="commit","not a commit")
    for key,path in (("backlog_blob","agy/backlog.json"),("scope_blob","docs/agy-g13-scope-decision.md")):
        authority=d["criteria_authority"][key]
        req(authority==blob(s["prep"],path),"authority drift: "+path)
        actual=git("hash-object",str(ROOT/path))
        if key=="backlog_blob" and actual!=authority:
            # The separate terminal GO control adds only the launch SHA.
            # The actual immutable candidate still has the original raw Git blob.
            from validate_readiness import validate as validate_readiness
            state=json.loads((ROOT/"agy/readiness.json").read_text())
            req(validate_readiness(state) is None and state["decision"]=="GO","backlog drift outside terminal GO")
            ctl=json.loads((ROOT/"agy/cloud-go.json").read_text())
            launch=b["launch_sha"]
            req(sha(launch) and ctl["launch"]==launch and blob(launch,path)==authority,"GO launch backlog authority")
            git("merge-base","--is-ancestor",launch,"HEAD")
            original=json.loads(git("show",launch+":"+path))
            req(original["launch_sha"] is None and dict(b,launch_sha=None)==original
                and json.loads((ROOT/path).read_text())==b,"GO backlog changed beyond launch pin")
        else:
            req(actual==authority,"authority drift: "+path)
    req(set(d["rows"])==set(b["rows"]) and len(d["rows"])==88,"row coverage")
    req(len(d["tasks"])==31 and [t["id"] for t in d["tasks"]]==[t["id"] for t in b["tasks"]],"task coverage/order")
    trace={}
    special={"T01":"VERIFY_EXISTING","T02":"MANDATORY_EARLY_FEASIBILITY","T24":"MEASURE_AND_QUALIFY","T25":"RELEASE_AND_QUALIFY","T26":"FINAL_ACCEPTANCE","H04":"OWNER_DISPOSITION"}
    for t,original in zip(d["tasks"],b["tasks"]):
        tid=t["id"]
        req(all(t[k]==original[k] for k in ("trace","depends","action")) and t["acceptance_status"]=="UNQUALIFIED_FINAL","task contract "+tid)
        req(t["disposition"] in ({"DEFER_UNTIL_T26"} if tid.startswith("H") and tid!="H04" else {special[tid]} if tid in special else {"TARGETED_RESIDUAL_IMPLEMENTATION","VERIFY_EXISTING_AND_GAPS"}),"task disposition "+tid)
        req(bool(t["constraints"])==(tid in {"T20","T21","T24","T25","T26"}),"ADR0006 trace "+tid)
        if t["constraints"]: req(all("PROPOSED" in c and "no production control" in c for c in t["constraints"]),"ADR0006 authority")
        for k in t["trace"]: trace[k]=tid
    allowed={"IMPLEMENTED_SCOPED","PARTIAL","PENDING","FALLBACK_TO_VERIFY","FALLBACK_PENDING","DEFERRED_MANDATORY","CONDITIONAL_OWNER"}
    for key,e in d["evidence"].items():
        req(e["scope"] in {"host","target","physical_reported","historical_reported","proposal"} and e["ref"].startswith("https://github.com/LMhdez/zapfast-legacy/") and bool(e["limits"].strip()),"evidence scope "+key)
        if e["scope"] in {"host","target"}: req(sha(e.get("sha")) and git("cat-file","-t",e["sha"])=="commit","evidence pin "+key)
    for k,row in d["rows"].items():
        c=row["criterion"]; original=b["rows"][k]; path=original["source"]
        req(row["task"]==trace[k] and row["acceptance_status"]=="UNQUALIFIED_FINAL" and row["state"] in allowed,"row state "+k)
        req(c["path"]==path and c["acceptance"]==original["acceptance"] and c["source_blob"]==blob(s["prep"],path)==git("hash-object",str(ROOT/path)),"criterion provenance "+k)
        lines=git("show",s["prep"]+":"+path).splitlines()
        req(type(c["line"]) is int and 1<=c["line"]<=len(lines) and c["exact_row"]==lines[c["line"]-1] and c["exact_row"].startswith("| "+k+" "),"exact criterion row "+k)
        req(row["baseline_observation"]==c["exact_row"].split("|")[3].strip(),"baseline observation "+k)
        req(all(isinstance(row[x],str) and row[x].strip() for x in ("current_observation","next","scope")),"empty gap "+k)
        scope=("F" if k=="EXTRA-08" else "R+ with proven F if unsupported" if k=="MED-14" else "D/C" if k=="P8-FINAL-04" else "D mandatory after T26" if k.startswith("P8-FINAL") else "R+ (approved boundaries in G1.3)" if k.startswith("EXTRA-") and k!="EXTRA-09" else "R+" if k in {"MSG-12","MSG-15","MSG-16","MSG-17","MSG-18"} else "R")
        req(row["scope"]==scope,"scope changed "+k)
        if k.startswith("P8-FINAL"): req(row["state"]==("CONDITIONAL_OWNER" if k=="P8-FINAL-04" else "DEFERRED_MANDATORY"),"hardening state "+k)
        if k=="EXTRA-11": req(row["state"]=="PENDING" and row["upstream_refs"]==[{"repo":"oxidezap/whatsapp-rust","sha":b["upstreams"]["engine"]["sha"],"path":"Cargo.toml","lines":"243–279"},{"repo":"crmne/zapfast","sha":b["upstreams"]["desktop"]["sha"],"path":"src/backend/worker/calls.rs","lines":"227/322/396/464/747"}],"call feasibility cannot be assumed")
        if k=="EXTRA-08": req(row["state"]=="FALLBACK_PENDING","unsupported marker not yet implemented")
        req(row["source_refs"] and len({r["path"] for r in row["source_refs"]})==len(row["source_refs"]),"source references "+k)
        for ref in row["source_refs"]:
            path=ref["path"]
            req(ref["ref"] in {s["prep"],s["integration"]} and ref["blob"]==blob(ref["ref"],path),"source blob "+k)
            req(ref["blob"]==git("hash-object",str(ROOT/path)) or reviewed_workflow(path,ref["ref"]) or reviewed_native(path),"stale indexed source "+path)
            try: before=blob(s["baseline"],path)
            except ValueError: before=None
            req(ref["baseline_blob"]==before,"baseline blob "+k)
        req(len(row["context_evidence"])==len(set(row["context_evidence"])) and all(e in d["evidence"] for e in row["context_evidence"]),"context reference "+k)
        req(len({e["key"] for e in row["evidence"]})==len(row["evidence"]),"duplicate evidence "+k)
        for e in row["evidence"]:
            req(e["key"] in d["evidence"] and e["role"]=="SCOPED_HISTORICAL_ONLY" and bool(e["observed"].strip()),"evidence promotion "+k)
            req(d["evidence"][e["key"]]["scope"] in {"host","target","physical_reported"},"non-observation promoted "+k)
    return 88,31
if __name__=="__main__":
    n,m=validate(json.loads((ROOT/"agy/residual.json").read_text()),json.loads((ROOT/"agy/backlog.json").read_text()))
    print(f"PASS: {n} exact residual criteria, {m} task dispositions; no final acceptance")
