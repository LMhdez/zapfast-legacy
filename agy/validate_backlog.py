#!/usr/bin/env python3
"""Structural backlog validation; no claim of product qualification."""
import json,re
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def validate(data):
    def req(ok,msg):
        if not ok: raise ValueError(msg)
    expected={}
    for path in ("docs/agy-g11-acceptance.md","docs/agy-g12-upstream-parity.md"):
        for line in (ROOT/path).read_text().splitlines():
            m=re.match(r"^\| ((?:P\d(?:-FINAL)?|MSG|MED|EXTRA)-\d\d)\b",line)
            if m:
                cols=[x.strip() for x in line.split("|")[1:-1]]
                req(len(cols)==4 and m[1] not in expected,"ambiguous source row")
                expected[m[1]]={"source":path,"reference":cols[1],"acceptance":cols[3]}
    req(len(expected)==88 and data["rows"]==expected,"source row coverage or criterion changed")
    req(data["launch_sha"] is None or re.fullmatch(r"[a-f0-9]{40}",data["launch_sha"]),"invalid launch pin")
    req(data["scope_authority"]=="docs/agy-g13-scope-decision.md","scope authority")
    pins={"desktop":"c50a0d511930b4b56630b4deaa77449f8dc46d4c","engine":"c0d5bac823da23e23d0b749de947241fb5e67000","donor":"336fe613098e4cba5f14de50a2d422b3ce1f8f5e"}
    req({k:v["sha"] for k,v in data["upstreams"].items()}==pins,"upstream pins changed")
    seen={}; traces=[]
    for task in data["tasks"]:
        tid=task["id"]
        req(tid not in seen and re.fullmatch(r"[TH]\d\d",tid),"duplicate/invalid ID")
        deps=task["depends"]
        req(len(deps)==len(set(deps)) and all(d in seen for d in deps),"dependency missing, forward or cyclic")
        phase="FINAL-HARDENING" if tid.startswith("H") else "FINAL-IMPLEMENTATION"
        req(task["phase"]==phase and task["state"]=="UNASSESSED","invalid default phase/state")
        req(task["title"] and task["paths"] and task["action"] and len(task["validation"])==5,"empty task contract")
        ancestry=set(deps)
        for d in deps: ancestry.update(seen[d])
        if tid.startswith("H"):
            req("T26" in ancestry,"hardening before final implementation")
        else:
            req(not any(d.startswith("H") for d in ancestry),"implementation depends on hardening")
        if tid=="T26":
            req(set(seen)==ancestry,"final acceptance misses earlier task")
        req(task["trace"] or tid=="T02","untraced task")
        for trace in task["trace"]:
            req(trace in expected and trace not in traces,"unknown or duplicate trace")
            req(trace.startswith("P8-FINAL-")==tid.startswith("H"),"trace phase mismatch")
            traces.append(trace)
        seen[tid]=ancestry
    req(set(traces)==set(expected),"missing trace")
    req("T02" in seen.get("T23",set()) and "EXTRA-11" in next(t["trace"] for t in data["tasks"] if t["id"]=="T23"),"mandatory early calls feasibility missing")
    return len(seen),len(traces)
if __name__=="__main__":
    n,m=validate(json.loads((ROOT/"agy/backlog.json").read_text()))
    print(f"PASS: {n} ordered tasks; {m} exact source rows; no implicit acceptance")
