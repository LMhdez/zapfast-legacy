#!/usr/bin/env python3
"""Run the four remaining P6.8-R phases, strictly sequentially.

Explicit operator authorization covers only the isolated archive/key-absent
fixtures. No automatic retry, resume, install or rollback.
"""
import argparse, base64, hashlib, json, os, subprocess, sys, tempfile
from pathlib import Path
REPO="LMhdez/zapfast-legacy"
REF="dda4055cc1fd5259b860653a3f2c503b5a59ed05"
FILES={
    "preview-install-p68.py":"e364823878c60e256e6e23a291575e39528ca7e2",
    "preview-recovery-package.py":"17e367b12f18f5c610d1a03f4287f3ff36012982",
    "preview-recovery-update.py":"be156be1408091bf45b94a0d259efc1e0c5a9923",
    "preview-recovery-diagnostic.py":"35230a6edc6da3ecf1ffbf859167b7a33a6482ec",
}
MODES=("recover-test-archive","recover-test-archive-cleanup","recover-test-key-absent","recover-test-key-absent-cleanup")
def main():
    p=argparse.ArgumentParser()
    p.add_argument("--staged",type=Path,required=True)
    p.add_argument("--run-remaining",action="store_true",required=True)
    p.add_argument("--wake-passcode-free",action="store_true",required=True)
    a=p.parse_args()
    work=Path(tempfile.mkdtemp(prefix="zfl-p68r-batch-",dir=Path.home()))
    print("Working directory:",work,flush=True)
    for name,pin in FILES.items():
        raw=base64.b64decode(subprocess.check_output(["gh","api",f"repos/{REPO}/contents/scripts/{name}?ref={REF}","--jq",".content"],timeout=60))
        if hashlib.sha1(b"blob "+str(len(raw)).encode()+b"\0"+raw).hexdigest()!=pin:raise RuntimeError("script blob mismatch: "+name)
        compile(raw,name,"exec")
        with os.fdopen(os.open(work/name,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600),"wb") as f:f.write(raw)
    for mode in MODES:
        path=a.staged/("accepted-"+mode+".json")
        if path.exists() or path.is_symlink():raise RuntimeError("remaining phase evidence already exists; reconcile before running")
    print("PASS: pinned helpers verified; CI35 package will be read locally, not downloaded",flush=True)
    ssh=["-T","-p","22","-i",str(Path.home()/".ssh/ipad2-revival"),"-o","IdentitiesOnly=yes","-o","HostKeyAlgorithms=+ssh-rsa","-o","HostKeyAlias=[192.168.1.76]:2222","-o","StrictHostKeyChecking=yes","-o","BatchMode=yes","-o","ConnectTimeout=10","root@192.168.1.76"]
    for mode in MODES:
        print("\n========== "+mode+" ==========",flush=True)
        args=[sys.executable,str(work/"preview-recovery-diagnostic.py"),"--artifact","15695681522","--digest","sha256:570d0c7f6edb0582c93b759e5166980ca7171f0e059f6043c7def1d98fb36154","--staged",str(a.staged),"--diagnostic",mode,"--allow-recovery-test","--wake-passcode-free"]
        if mode.endswith("-cleanup"):args.append("--allow-recovery-delete")
        subprocess.run(args+["--"]+ssh,cwd=work,check=True)
        ev=a.staged/("accepted-"+mode+".json")
        if ev.is_symlink() or not ev.is_file() or ev.stat().st_size>32768:raise RuntimeError("missing or unsafe acceptance evidence")
        d=json.loads(ev.read_bytes())
        if d.get("mode")!=mode or d.get("stopped") is not True:raise RuntimeError("acceptance evidence mismatch")
        print("PASS:",mode,flush=True)
    print("PASS: ALL REMAINING RECOVERY TESTS",flush=True)
if __name__=="__main__":
    main()
