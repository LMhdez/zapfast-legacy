#!/usr/bin/env python3
"""R4 exact host rehearsal; no GO, account, device or product acceptance."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import time
sys.dont_write_bytecode=True
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"agy"))
import checkpoint as c
import cloud_evidence as ce

def main():
    c.require(len(sys.argv)==2 and sys.argv[1] in ("fast","global"),"R4 mode required")
    mode=sys.argv[1]
    c.clean()
    pin=c.head()
    state=c.read_json(c.ROOT/"agy/readiness.json")
    recon=c.read_json(c.ROOT/"agy/reconciliation.json")
    c.require(c.validate_go(state)=="G5.3" and state["decision"]=="NO-GO"
              and state["next_step"]=="G5.3","not the blocked canonical preparation state")
    c.require(recon["plan"]=="AGY-REC-01" and recon["decision"]=="NO-GO"
              and recon["next_step"]=="R4" and [s["status"] for s in recon["steps"]]==
              ["PASS","PASS","PASS","PASS","PENDING","PENDING"],"not the ordered R4 rehearsal")
    with tempfile.TemporaryDirectory(prefix="agy-r4-") as name:
        d=Path(name)
        ce.private(d,True)
        forbidden=d/"forbidden-init"
        result=subprocess.run([sys.executable,str(c.ROOT/"agy/checkpoint.py"),"--state-dir",
            str(forbidden),"--go-ref",pin,"init"],cwd=c.ROOT,capture_output=True,text=True)
        c.require(result.returncode!=0 and "preparation is not GO" in result.stderr and not forbidden.exists(),
                  "actual pre-GO init not rejected")
        print("PASS: real CLI rejected pre-GO init without writing state",flush=True)
        start=time.monotonic()
        rc=c.capture(d,mode)
        elapsed=time.monotonic()-start
        manifests=list(d.glob("host-*.json"))
        c.require(len(manifests)==1,"missing capture manifest")
        info=c.read_json(manifests[0])
        print(c.safe_file(d,info["file"]).read_text(errors="replace"),flush=True)
        c.require(rc==0,"real capture failed")
        c.check_log(d,info,pin,mode,branch="prep/agy-oneshot")
        ce.actual_capture(d,info)
        c.require(c.head()==pin,"capture changed commit")
        c.clean()
        print(json.dumps({"schema":1,"kind":"r4-host-capture","commit":pin,"mode":mode,
                          "elapsed_seconds":round(elapsed,3),"capture":info,
                          "device_changed":False,"journal_created":False},sort_keys=True),flush=True)
        print("PASS: R4 exact "+mode+" capture; no journal/product acceptance",flush=True)
if __name__=="__main__":
    main()
