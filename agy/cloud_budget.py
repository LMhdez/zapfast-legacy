"""Conservative cloud budget gate; operator observations, not provider API telemetry."""
from datetime import datetime,timezone
from cloud_evidence import utc,require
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

def read_budget(directory,control):
    from cloud_evidence import private
    path=directory/"quota.json"
    private(path)
    return assess(load(path.read_text()),control)
