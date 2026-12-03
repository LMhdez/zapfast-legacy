#!/usr/bin/env python3
"""Read-only staging and separately authorized CI34 -> CI35 update.
No launch, uninstall, automatic rollback or access to real session data.
"""
import argparse, hashlib, json, os, plistlib, re, runpy, secrets, stat, tempfile
from pathlib import Path
BASE=Path(__file__).parent
def pinned(name,digest):
    p=BASE/name
    b=p.read_bytes()
    if hashlib.sha1(b"blob "+str(len(b)).encode()+b"\0"+b).hexdigest()!=digest:
        raise RuntimeError("helper blob mismatch: "+name)
    return runpy.run_path(str(p))
v=pinned("preview-install-p68.py","e364823878c60e256e6e23a291575e39528ca7e2")
p=pinned("preview-recovery-package.py","17e367b12f18f5c610d1a03f4287f3ff36012982")
require,read,sha,q,remote=(v[k] for k in ("require","read","sha","q","remote"))
SCENARIOS=("identity","key","archive","key-absent")
HISTORY={
    "zfl-preview-report.plist":"44fb8666b6ad4259829077a8d0aeec92e73f122a72e2e83c63227ed1ecd0c9b2",
    "zfl-persistence-create.plist":"73bb312e8258fd4863d6573080588abc524c8589d0455f4c5862b952ea3a5d65",
    "zfl-persistence-reopen.plist":"59e8cb8c6a85d84835a95a8be7589d04b696f74ced6f2ac8bc9bdf4d1501960d",
    "zfl-demo-report.plist":"9b627120e2c03f37503c489510bad470d8b43764d8f307742f890812a0d4851d",
    "zfl-keychain-report.plist":"ce1014c29a1225958a45ef0ab3fb0c890a856133c846098a5a8c39115dd0a73b",
}
OLD_IPA="17835a7ef6d64057c79e6f7c539c2bc440d2f0231bf5607ee64a976c6e661d86"
OLD_BIN="97fa1423c2e7359ccbcc1266bcbfb202b967ded077e4732c269b052c61f0ffaf"
def absent(path):
    x=q(path)
    require(read(f"test ! -e {x} && test ! -L {x} && echo ABSENT",15).strip()==b"ABSENT","unexpected path: "+path.rsplit("/",1)[-1])
def checkpoint(expected):
    require(read("sysctl -n hw.machine",15).strip()==b"iPad2,4","wrong hardware")
    require(plistlib.loads(read("cat /System/Library/CoreServices/SystemVersion.plist",15))["ProductVersion"]=="9.3.5","wrong OS")
    read("command -v appinst",15)
    bundle,data=v["inventory"]()
    binary=read("cat "+q(bundle+"/ZapFastPreview"),120)
    require(sha(binary)==expected,"installed executable differs")
    p["check_macho"](binary)
    require(p["signed_entitlements"](binary)==p["ENTITLEMENTS"],"installed entitlements differ")
    v["stopped"]();v["empty_session"](data);v["no_request"](data)
    support=data+"/Library/Application Support"
    absent(support+"/ZFLPersistenceFixtureV1")
    absent(data+"/Documents/zfl-persistence-recover.plist")
    for s in SCENARIOS:
        absent(support+"/ZFLRecoveryQualificationV1-"+s)
        for suffix in ("","-cleanup"):absent(data+"/Documents/zfl-recover-test-"+s+suffix+".plist")
    reports={}
    for name,digest in HISTORY.items():
        path=q(data+"/Documents/"+name)
        raw=read(f"test ! -L {path} && test -f {path} && cat {path}",15)
        require(0<len(raw)<=32768 and sha(raw)==digest,"historical report changed: "+name)
        reports[name]=raw
    return bundle,data,reports
def private_write(path,raw):
    with os.fdopen(os.open(path,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600),"wb") as f:
        f.write(raw);f.flush();os.fsync(f.fileno())
def local_file(path,limit):
    s=path.lstat()
    require(stat.S_ISREG(s.st_mode) and s.st_uid==os.getuid() and s.st_nlink==1 and s.st_mode&0o077==0 and 0<s.st_size<=limit,"unsafe staged file")
    return path.read_bytes()
def local_stage(path):
    s=path.lstat()
    require(path.is_absolute() and path.parent==Path.home() and re.fullmatch(r"zfl-p68r-[a-z0-9_]+",path.name) and stat.S_ISDIR(s.st_mode) and s.st_uid==os.getuid() and s.st_mode&0o077==0,"unsafe staging directory")
    return json.loads(local_file(path/"manifest.json",32768))
def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--artifact",type=int,required=True)
    parser.add_argument("--digest",required=True)
    action=parser.add_mutually_exclusive_group(required=True)
    action.add_argument("--stage",action="store_true")
    action.add_argument("--install",type=Path)
    a=parser.parse_args()
    pin=p["recovery_pin"](a.artifact,a.digest)
    new,new_manifest=p["candidate"](pin)
    old,old_manifest=p["candidate"](p["OLD"])
    require((old_manifest["ipa_sha256"],old_manifest["executable_sha256"])==(OLD_IPA,OLD_BIN),"CI34 rollback differs")
    require(new_manifest["executable_sha256"]!=OLD_BIN,"candidate identical")
    bundle,data,reports=checkpoint(OLD_BIN)
    manifest={"schema":1,"candidate":new_manifest,"rollback":old_manifest,"historical_sha256":HISTORY,"device_changed":False}
    if a.stage:
        directory=Path(tempfile.mkdtemp(prefix="zfl-p68r-",dir=Path.home()))
        for name,raw in (("candidate.ipa",new),("rollback.ipa",old),("manifest.json",(json.dumps(manifest,indent=2)+"\n").encode()),*reports.items()):
            private_write(directory/name,raw)
        print(json.dumps(manifest,indent=2))
        print("STAGED:",directory)
        print("PASS: read-only staging; five synthetic reports archived locally; no device change")
        return
    directory=a.install
    require(local_stage(directory)==manifest,"staged manifest mismatch")
    for name,digest in HISTORY.items():
        require(sha(local_file(directory/name,32768))==digest,"historical archive mismatch")
    require(sha(local_file(directory/"candidate.ipa",p["LIMIT"]))==new_manifest["ipa_sha256"],"staged candidate mismatch")
    require(sha(local_file(directory/"rollback.ipa",p["LIMIT"]))==OLD_IPA,"staged rollback mismatch")
    temp="/private/var/tmp/zfl-update-"+secrets.token_hex(12)
    path=temp+"/candidate.ipa"
    remote("umask 077; mkdir "+q(temp),timeout=15,check=True)
    attempted=False
    try:
        remote("umask 077; cat > "+q(path),input=new,timeout=120,check=True)
        require(sha(read("cat "+q(path),120))==new_manifest["ipa_sha256"],"transfer mismatch")
        b,d,_=checkpoint(OLD_BIN)
        require((b,d)==(bundle,data),"container changed during staging")
        attempted=True
        remote("appinst "+q(path),timeout=180,check=True)
        b,d,_=checkpoint(new_manifest["executable_sha256"])
        print("Data container identity:","UNCHANGED" if d==data else "CHANGED")
        print("PASS: CI35 installed/stopped; five reports unchanged; no recovery fixture or request")
    except BaseException:
        if attempted:print("INSTALLATION OUTCOME UNQUALIFIED: inspect before retry or rollback")
        raise
    finally:
        r=remote("rm -f "+q(path)+"; rmdir "+q(temp),timeout=15)
        if r.returncode:print("Temporary IPA cleanup not confirmed:",temp)
    print("CI34 rollback retained; rollback itself not qualified")
if __name__=="__main__":
    main()
