#!/usr/bin/env python3
"""Local-only Q3 status request codec. No SSH, launch, install or account action."""
import argparse
import json
import math
import os
import plistlib
import re
import secrets
import stat
from pathlib import Path

LIMIT=4096
MAX_AGE=60
BUILD="ZFL_SSH_QUALIFICATION_STATUS_V1"
REQUEST_KEYS={"schema","mode","nonce","issued_at"}
RESPONSE_KEYS={"schema","mode","nonce","launch_pid","observed_at","result",
               "engine_active","session_present","build"}

def require(ok,msg):
    if not ok: raise ValueError(msg)

def stamp(v):
    require(type(v) in (int,float) and math.isfinite(v) and 0<v<2**53,"invalid timestamp")
    return v

def nonce(v):
    require(type(v) is str and re.fullmatch(r"[0-9a-f]{32}",v) is not None,"invalid nonce")
    return v

def request(v):
    require(type(v) is dict and v.keys()==REQUEST_KEYS,"unexpected request schema")
    require(type(v["schema"]) is int and v["schema"]==1 and v["mode"]=="status","unexpected request mode")
    nonce(v["nonce"]);stamp(v["issued_at"])
    return v

def new_request(device_epoch):
    return request(dict(schema=1,mode="status",nonce=secrets.token_hex(16),issued_at=stamp(device_epoch)))

def verify(req,res,pid,started,now):
    request(req)
    require(type(pid) is int and pid>0,"invalid expected PID")
    stamp(started);stamp(now)
    require(type(res) is dict and res.keys()==RESPONSE_KEYS,"unexpected response schema")
    require(type(res["schema"]) is int and res["schema"]==1 and res["mode"]=="status","unexpected response mode")
    require(nonce(res["nonce"])==req["nonce"],"response nonce differs")
    require(type(res["launch_pid"]) is int and res["launch_pid"]==pid,"response PID differs")
    require(res["build"]==BUILD and res["result"]=="PASS","wrong build or result")
    require(res["engine_active"] is False and res["session_present"] is False,"not offline")
    observed=stamp(res["observed_at"])
    require(req["issued_at"]<=started<=observed<=now+1,"response not correlated to launch/time")
    require(0<=observed-req["issued_at"]<=MAX_AGE,"response outside request window")
    require(-1<=now-observed<=MAX_AGE,"stale observation")
    return {"result":"PASS","mode":"status","launch_pid":pid,"observed_at":observed,
            "engine_active":False,"session_present":False,"build":BUILD}

def load_private(path):
    fd=os.open(path,os.O_RDONLY|os.O_NOFOLLOW|os.O_NONBLOCK)
    with os.fdopen(fd,"rb") as f:
        st=os.fstat(f.fileno())
        require(stat.S_ISREG(st.st_mode) and st.st_uid==os.getuid() and
                stat.S_IMODE(st.st_mode)==0o600 and st.st_nlink==1 and
                0<st.st_size<=LIMIT,"unsafe local evidence")
        raw=f.read(LIMIT+1)
        require(len(raw)==st.st_size,"evidence size changed")
    return plistlib.loads(raw)

def save_private(path,value):
    raw=plistlib.dumps(value,fmt=plistlib.FMT_XML)
    require(0<len(raw)<=LIMIT,"oversize request")
    fd=os.open(path,os.O_WRONLY|os.O_CREAT|os.O_EXCL|os.O_NOFOLLOW,0o600)
    with os.fdopen(fd,"wb") as f:
        f.write(raw);f.flush();os.fsync(f.fileno())

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    sub=parser.add_subparsers(dest="action",required=True)
    prepare=sub.add_parser("prepare")
    prepare.add_argument("--device-epoch",type=int,required=True)
    prepare.add_argument("--out",type=Path,required=True)
    check=sub.add_parser("verify")
    check.add_argument("--request",type=Path,required=True)
    check.add_argument("--response",type=Path,required=True)
    check.add_argument("--launch-pid",type=int,required=True)
    check.add_argument("--launch-start",type=float,required=True)
    check.add_argument("--device-epoch",type=int,required=True)
    args=parser.parse_args()
    os.umask(0o077)
    if args.action=="prepare":
        save_private(args.out,new_request(args.device_epoch))
        print("PASS: private local status request created; no device action")
    else:
        print(json.dumps(verify(load_private(args.request),load_private(args.response),
                                args.launch_pid,args.launch_start,args.device_epoch),indent=2))
if __name__=="__main__":
    main()
