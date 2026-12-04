#!/usr/bin/env python3
"""Exercise real capture without inventing GO or advancing any product task."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import time
sys.dont_write_bytecode = True
import checkpoint as c

def main():
    mode=sys.argv[1]
    c.require(mode in ("fast","global"),"invalid mode")
    c.clean()
    pin=c.head()
    state=c.read_json(c.ROOT/"agy/readiness.json")
    c.require(state["decision"]=="NO-GO" and state["next_step"]=="G5.1","not a preparation rehearsal")
    with tempfile.TemporaryDirectory(prefix="agy-g51-") as name:
        d=Path(name)
        forbidden=d/"forbidden-init"
        result=subprocess.run([sys.executable,str(c.ROOT/"agy/checkpoint.py"),"--state-dir",
            str(forbidden),"--go-ref",pin,"init"],cwd=c.ROOT,capture_output=True,text=True)
        c.require(result.returncode!=0 and "preparation is not GO" in result.stderr and not forbidden.exists(),
                  "actual pre-GO init not rejected")
        print("PASS: real CLI rejected pre-GO init without writing state",flush=True)
        c.clean()
        start=time.monotonic()
        rc=c.capture(d,mode)
        elapsed=time.monotonic()-start
        manifests=list(d.glob("host-*.json"))
        c.require(len(manifests)==1,"missing capture manifest")
        info=c.read_json(manifests[0])
        # Include real captured transcript in CI even on failure, not just manifest.
        print(c.safe_file(d,info["file"]).read_text(errors="replace"),flush=True)
        c.require(rc==0,"real capture failed")
        c.check_log(d,info,pin,mode)
        c.require(c.head()==pin,"capture changed commit")
        c.clean()
        print(f"PASS: exact {mode} capture verified; commit={pin}; elapsed_seconds={elapsed:.3f}; digest={info['sha256']}",flush=True)
        print("PASS: no journal/product acceptance written; clean worktree",flush=True)
if __name__=="__main__":
    main()
