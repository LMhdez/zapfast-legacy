"""Cloud budget gate: observed quota or explicit immutable provider-enforced policy."""
from datetime import datetime,timezone
import json
import re
from cloud_evidence import utc,require,private,sync_directory
from validate_readiness import load

PROVIDER_FIELDS={"mode","source","observed_at","window_reset_at","weekly_reset_at",
                 "deadline","window_remaining_percent","weekly_remaining_percent",
                 "overages","reserve_seconds","reserve_basis","initial_quota_sufficient"}

def execution_scope(control):
    schema=control.get("schema",1)
    if schema in (3,4):
        require(control.get("execution_scope")=="code-ci-only" and control.get("permission_preset") in {"default","turbo"},
                "code/CI GO requires explicitly authorized Default or Turbo permissions")
        return "code-ci-only"
    require("execution_scope" not in control and "permission_preset" not in control,"unexpected execution scope")
    return "full"

def permitted_task(control,tid,hardening):
    return execution_scope(control)!="code-ci-only" or (not hardening and tid not in {"T26","H01","H02","H03","H04","H05"})

def provider_policy(control):
    """Explicit schema-2/3 fixed windows and schema-4 provider-managed mode."""
    execution_scope(control)
    if control.get("schema",1)==1:
        require("budget_policy" not in control,"unexpected budget policy")
        return None
    require(control.get("schema") in (2,3,4),"unknown budget policy schema")
    d=control.get("budget_policy")
    if control["schema"]==4:
        require(d=={"mode":"provider-managed","overages":"never"},
                "provider-managed policy must disable overages")
        return d
    require(isinstance(d,dict) and set(d)==PROVIDER_FIELDS and d["mode"]=="provider-enforced",
            "invalid provider policy")
    require(d["source"] in {"cloud-ui","operator-verified"},"unknown quota source")
    require(d["overages"]=="never","provider overages must be disabled")
    require(d["initial_quota_sufficient"] is True,"initial quota not confirmed sufficient")
    for key in ("window_remaining_percent","weekly_remaining_percent"):
        require(type(d[key]) is int and 0<d[key]<=100,"invalid initial quota: "+key)
    observed=utc(d["observed_at"]); deadline=utc(d["deadline"])
    window=utc(d["window_reset_at"]); weekly=utc(d["weekly_reset_at"])
    require(0<(window-observed).total_seconds()<=18000 and
            observed<deadline<=min(window,weekly),"invalid fixed deadline/reset")
    require(type(d["reserve_seconds"]) is int and 0<d["reserve_seconds"]<(deadline-observed).total_seconds()
            and isinstance(d["reserve_basis"],str) and d["reserve_basis"].strip(),"missing measured reserve")
    return d

def initial_check(control,now=None):
    """Legacy fixed-window modes require freshness; provider-managed mode has no clock gate."""
    d=provider_policy(control)
    if d is not None and d["mode"]!="provider-managed":
        now=now or datetime.now(timezone.utc)
        require(0<=(now-utc(d["observed_at"])).total_seconds()<=300,"initial provider observation stale/future")
        require(assess(d,control,now)["allow_new_task"],"initial deadline reserve exhausted")

def assess(d,control,now=None):
    policy=provider_policy(control)
    if policy is not None:
        require(d==policy,"provider receipt differs from immutable GO policy")
        if policy["mode"]=="provider-managed":
            return {"mode":"provider-managed","allow_new_task":True,"current_quota":"UNKNOWN","overages":"never"}
        now=now or datetime.now(timezone.utc)
        require(now>=utc(policy["observed_at"]),"provider observation in future")
        remaining=(utc(policy["deadline"])-now).total_seconds()
        return {"mode":"provider-enforced","allow_new_task":remaining>policy["reserve_seconds"],
                "remaining_seconds":max(0,int(remaining)),"reserve_seconds":policy["reserve_seconds"],
                "source":policy["source"],"observed_at":policy["observed_at"],
                "deadline":policy["deadline"],"current_quota":"UNKNOWN",
                "initial_window_percent":policy["window_remaining_percent"],
                "initial_weekly_percent":policy["weekly_remaining_percent"]}
    return assess_observed(d,control,now)

def assess_observed(d,control,now=None):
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
    return assess(provider_policy(control) or read_observation(directory),control)

def admission_path(directory,go_ref,tip,tid):
    require(all(isinstance(x,str) and re.fullmatch(r"[a-f0-9]{40}",x)
                for x in (go_ref,tip)) and isinstance(tid,str)
            and re.fullmatch(r"(?:T|H)[0-9]{2}",tid),"invalid admission identity")
    return directory/("admission-"+go_ref+"-"+tip+"-"+tid+".json")

def read_admission(directory,control,go_ref,tip,tid,hardening,now=None):
    """Check a historical admission at its issuance time, not current quota."""
    now=now or datetime.now(timezone.utc)
    require(permitted_task(control,tid,hardening),"task outside authorized execution scope")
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
    require(permitted_task(control,tid,hardening),"task outside authorized execution scope")
    observation=provider_policy(control) or read_observation(directory)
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
