#!/usr/bin/env python3
"""Read-only device preflight and local staging for exact CI72. No install."""
import hashlib
import json
import os
import runpy
import stat
import tempfile
from pathlib import Path

ROOT=Path(__file__).resolve().parent
p=runpy.run_path(str(ROOT/"preview-recovery-package.py"))
v=runpy.run_path(str(ROOT/"preview-install-p68.py"))
OLD_BIN="f3a9c34b2f2fe576afea6994894114f0b2941aee2006b4c9a8e40af3e528b6a7"
OLD_IPA="b543c2984e72d99485e638bad57834038be184bea67c7f4b77bb558907c300db"
def require(ok,msg):
    if not ok:raise RuntimeError(msg)
def sha(b):return hashlib.sha256(b).hexdigest()
def baseline():
    v["stopped"]()
    bundle,data=v["inventory"]()
    v["empty_session"](data)
    v["no_request"](data)
    binary=v["read"]("cat "+v["q"](bundle+"/ZapFastPreview"),120)
    require(sha(binary)==OLD_BIN,"installed baseline differs from CI37")
    p["check_macho"](binary)
    require(p["signed_entitlements"](binary)==p["ENTITLEMENTS"],"baseline entitlement mismatch")
    return bundle,data

def main():
    os.umask(0o077)
    print("=== Installed baseline ===",flush=True)
    before=baseline()
    path=Path.home()/"zfl-p69-gp_pj9ct"/"candidate.ipa"
    st=path.lstat()
    require(stat.S_ISREG(st.st_mode) and st.st_uid==os.getuid() and 0<st.st_size<=p["LIMIT"],"unsafe rollback file")
    rollback=path.read_bytes()
    require(sha(rollback)==OLD_IPA,"rollback checksum mismatch")
    print("PASS: installed baseline and rollback",flush=True)
    ipa,manifest=p["candidate"](p["MEDIA_PIN"])
    require(manifest["executable_sha256"]!=OLD_BIN,"candidate unchanged")
    require(baseline()==before,"device container changed during staging")
    stage=Path(tempfile.mkdtemp(prefix="ci72-stage-",dir=ROOT))
    (stage/"candidate.ipa").write_bytes(ipa)
    (stage/"rollback.ipa").write_bytes(rollback)
    manifest.update(rollback_sha256=OLD_IPA,installed_executable_sha256=OLD_BIN,device_changed=False)
    (stage/"manifest.json").write_text(json.dumps(manifest,indent=2)+"\n")
    print(json.dumps(manifest,indent=2))
    print("STAGED:",stage)
    print("PASS: staging complete; device unchanged")

if __name__=="__main__":
    main()
