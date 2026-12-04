"""Conservative cloud budget gate; operator observations, not provider API telemetry."""
from datetime import datetime,timezone
import json
import re
from cloud_evidence import utc,require,private,sync_directory
from validate_readiness import load

def assess(d,control,now=None):
    now=now or datetime.now(timezone.utc)
    require(set(d)=={"schema","observed_at","model","effort","source","window_remaining_seconds","weekly_available","window_available","reserve_seconds","reserve_basis","quota_reserve_confirmed"},"quota schema")
    require(d["schema"]==1 and d["model"]==control["model"] and d["effort"]==control["effort"],"quota model mismatch")
    age=(now-utc(d["observed_at"])).total_seconds()
    require(0<=age<=300,"quota observation stale/future")
    require(d["source"] in {"cloud-ui","operator-verified"},"unknown quota source")
    require(type(d["window_remaining_seconds"]) is int and 0<=d["window_remaining_seconds"]<=18000,"unknown window time")
    require(type(d["reserve_seconds"]) is int and d["reserve_seconds"]>0 and isinstance(d["reserve_basis"],str) and d["reserve_basis"].strip(),"missing measured reserve")
    for k in ("weekly_available","window_available","quota_reserve_confirmed"):
        require(type(d[k]) is bool,"unknown quota: "+k)
    remaining=d["window_remaining_seconds"]-age
    return {"allow_new_task":all(d[k] for k in ("weekly_available","window_available","quota_reserve_confirmed")) and remaining>d["reserve_seconds"],"remaining_seconds":max(0,int(remaining)),"reserve_seconds":d["reserve_seconds"],"source":d["source"],"observed_at":d["observed_at"]}

def read_observation(directory):
    path=directory/"quota.json"
    private(path)
    return load(path.read_text())

def read_budget(directory,control):
    return assess(read_observation(directory),control)

def admission_path(directory,go_ref,tip,tid):
    require(all(isinstance(x,str) and re.fullmatch(r"[a-f0-9]{40}",x)
                for x in (go_ref,tip)) and isinstance(tid,str)
            and re.fullmatch(r"(?:T|H)[0-9]{2}",tid),"invalid admission identity")
    return directory/("admission-"+go_ref+"-"+tip+"-"+tid+".json")

def read_admission(directory,control,go_ref,tip,tid,hardening,now=None):
    """Check a historical admission at its issuance time, not current quota."""
    now=now or datetime.now(timezone.utc)
    path=admission_path(directory,go_ref,tip,tid)
    private(path)
    d=load(path.read_text())
    require(set(d)=={"schema","go_ref","tip","task","hardening","issued_at","observation"}
            and d["schema"]==1 and d["go_ref"]==go_ref and d["tip"]==tip
            and d["task"]==tid and type(d["hardening"]) is bool
            and d["hardening"]==hardening,"admission identity mismatch")
    issued=utc(d["issued_at"])
    require(issued<=now,"admission issued in future")
    require(assess(d["observation"],control,issued)["allow_new_task"],
            "task had no valid quota admission")
    return path

def admit(directory,control,go_ref,tip,tid,hardening,write_new,now=None):
    """Called under the journal writer lock; preserve initial receipt on resume."""
    now=now or datetime.now(timezone.utc)
    observation=read_observation(directory)
    decision=assess(observation,control,now)
    if not decision["allow_new_task"]:
        return decision
    path=admission_path(directory,go_ref,tip,tid)
    if path.exists() or path.is_symlink():
        read_admission(directory,control,go_ref,tip,tid,hardening,now)
    else:
        d=dict(schema=1,go_ref=go_ref,tip=tip,task=tid,hardening=hardening,
               issued_at=now.isoformat(),observation=observation)
        write_new(path,(json.dumps(d,sort_keys=True,separators=(",",":"))+"\n").encode())
        sync_directory(directory)
    return decision
