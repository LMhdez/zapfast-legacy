#!/usr/bin/env python3
"""Stage exact CI81 from CI72, read-only on the iPad. No install or launch."""
import argparse, hashlib, json, os, plistlib, runpy, stat, tempfile
from pathlib import Path

ROOT=Path(__file__).resolve().parent
OLD_BIN="b050cb804fb5418ceb6be58ff6c859cdec35f50c2e5eb3103cdb39feee6c2bf1"
OLD_IPA="1394c1cac051c853cf0f16ff25c30ba1c2c727396e4e06f4931969419cfe3fde"

def require(ok,msg):
    if not ok: raise RuntimeError(msg)

def sha(b): return hashlib.sha256(b).hexdigest()

def local(path,limit):
    st=path.lstat()
    require(stat.S_ISREG(st.st_mode) and st.st_uid==os.getuid() and 0<st.st_size<=limit,"unsafe rollback file")
    b=path.read_bytes()
    require(0<len(b)<=limit,"rollback size changed")
    return b

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rollback",type=Path,required=True,help="exact CI72 candidate.ipa retained from accepted staging")
    args=parser.parse_args()
    os.umask(0o077)
    p=runpy.run_path(str(ROOT/"preview-recovery-package.py"))
    v=runpy.run_path(str(ROOT/"preview-install-p68.py"))
    read,q=v["read"],v["q"]
    require(read("sysctl -n hw.machine",15).strip()==b"iPad2,4","wrong hardware")
    require(plistlib.loads(read("cat /System/Library/CoreServices/SystemVersion.plist",15))["ProductVersion"]=="9.3.5","wrong OS")
    def baseline():
        v["stopped"]()
        bundle,data=v["inventory"]()
        v["empty_session"](data)
        v["no_request"](data)
        binary=read("cat "+q(bundle+"/ZapFastPreview"),120)
        require(sha(binary)==OLD_BIN,"installed baseline differs from CI72")
        p["check_macho"](binary)
        require(p["signed_entitlements"](binary)==p["ENTITLEMENTS"],"baseline entitlement mismatch")
        return bundle,data
    before=baseline()
    rollback=local(args.rollback,p["LIMIT"])
    require(sha(rollback)==OLD_IPA,"CI72 rollback checksum mismatch")
    print("PASS: installed CI72 and exact rollback",flush=True)
    ipa,manifest=p["candidate"](p["P7_PIN"])
    require(manifest["executable_sha256"]!=OLD_BIN,"candidate unchanged")
    require(baseline()==before,"device changed during staging")
    stage=Path(tempfile.mkdtemp(prefix="ci81-stage-",dir=ROOT))
    (stage/"candidate.ipa").write_bytes(ipa)
    (stage/"rollback.ipa").write_bytes(rollback)
    manifest.update(rollback_sha256=OLD_IPA,installed_executable_sha256=OLD_BIN,device_changed=False)
    (stage/"manifest.json").write_text(json.dumps(manifest,indent=2)+"\n")
    print(json.dumps(manifest,indent=2))
    print("STAGED:",stage)
    print("PASS: local staging complete; no device modification")

if __name__=="__main__":
    main()
