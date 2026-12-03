#!/usr/bin/env python3
"""Explicit operator-controlled replacement of the exact offline Preview.
No uninstall, account operation, launch, automatic rollback or process kill.
"""
import argparse, hashlib, io, json, os, plistlib, re, secrets, shlex, stat, subprocess, tarfile, runpy
from pathlib import Path

APP="ZapFastPreview"
BID="com.lmhdez.zapfast-legacy.preview"
OLD_IPA="7b123e59559ece6a00aef269a51cf83a0e91890d8ec2a75a55760e4dcf40e1cc"
OLD_BIN="f9cdd0c83993091d4b591bbd5458d16b80105aa3a455f1aba984854a7ec4202f"
REPO="LMhdez/zapfast-legacy"
DONOR="336fe613098e4cba5f14de50a2d422b3ce1f8f5e"
LIMIT=128*1024*1024
NEW=(46997815720,"a80f128fc6bdfcea6900d035ffbd48d2c4ab335f",15667678454,"sha256:0d130c84ed2052d855645327f126eb41cf7078efdb06e66b810c2aff66767040")
ENTITLEMENTS={"keychain-access-groups":["com.lmhdez.zapfast-legacy.preview"]}
SCHEMES=[{"CFBundleURLName":"com.lmhdez.zapfast-legacy.offline-launch","CFBundleURLSchemes":["zfl-preview-offline-8f31"]}]
SSH=["ssh","-T","-p","22","-i",os.path.expanduser("~/.ssh/ipad2-revival"),"-o","IdentitiesOnly=yes","-o","HostKeyAlgorithms=+ssh-rsa","-o","HostKeyAlias=[192.168.1.76]:2222","-o","StrictHostKeyChecking=yes","-o","BatchMode=yes","-o","ConnectTimeout=10","root@192.168.1.76"]
q=shlex.quote

def require(ok,msg):
    if not ok: raise RuntimeError(msg)
def sha(b): return hashlib.sha256(b).hexdigest()
def remote(cmd,**kw): return subprocess.run(SSH+[cmd],**kw)
def read(cmd,timeout=60): return remote(cmd,capture_output=True,check=True,timeout=timeout).stdout
def records(cmd):
    with tarfile.open(fileobj=io.BytesIO(read(cmd)),mode="r:") as t:
        for m in t:
            if m.isfile():
                require(0<m.size<=1024*1024,"invalid metadata size")
                yield m.name,plistlib.loads(t.extractfile(m).read())
def inventory():
    bundles=[];roots=[]
    for name,d in records("cd / && tar -cf - private/var/containers/Bundle/Application/*/*.app/Info.plist Applications/*.app/Info.plist"):
        if d.get("CFBundleIdentifier")==BID:
            require(re.fullmatch(r"private/var/containers/Bundle/Application/[0-9A-Fa-f-]+/ZapFastPreview\.app/Info\.plist",name),"bundle path mismatch")
            require(d.get("CFBundleExecutable")==APP and d.get("CFBundleVersion")=="1","bundle identity mismatch")
            bundles.append("/"+name.rsplit("/",1)[0])
    for name,d in records("cd / && tar -cf - private/var/mobile/Containers/Data/Application/*/.com.apple.mobile_container_manager.metadata.plist"):
        if d.get("MCMMetadataIdentifier")==BID:
            require(re.fullmatch(r"private/var/mobile/Containers/Data/Application/[0-9A-Fa-f-]+/\.com\.apple\.mobile_container_manager\.metadata\.plist",name),"container path mismatch")
            roots.append("/"+name.rsplit("/",1)[0])
    require(len(bundles)==len(roots)==1,"bundle or data container not unique")
    return bundles[0],roots[0]
def stopped():
    for cmd in ("ps ax -o pid,stat,comm","ps -ax -o pid,stat,comm","ps -A -o pid,stat,comm"):
        try: lines=read(cmd,15).decode(errors="replace").splitlines()
        except subprocess.CalledProcessError: continue
        rows=[line.strip().split(None,2) for line in lines]
        rows=[r for r in rows if len(r)==3 and r[0].isdigit()]
        if rows:
            require(not any(r[2].rsplit("/",1)[-1]==APP for r in rows),"Preview process present; no automatic stop")
            return
    raise RuntimeError("process inventory unavailable")
def empty_session(root):
    path=q(root+"/Library/Application Support/ZapFastSession")
    require(read(f'if test -L {path}; then exit 31; elif test -d {path}; then entries=$(ls -A {path}) || exit 32; test -z "$entries"; else test ! -e {path}; fi && echo EMPTY',15).strip()==b"EMPTY","session directory not empty")
def no_request(root):
    path=q(root+"/Documents/zfl-qualification-request.plist")
    require(read(f"test ! -e {path} && test ! -L {path} && echo ABSENT",15).strip()==b"ABSENT","pending diagnostic request")
def aggregate_report(root):
    path=q(root+"/Documents/zfl-preview-report.plist")
    raw=read(f"if test -L {path}; then exit 31; elif test -f {path}; then cat {path}; else exit 32; fi",15)
    require(0<len(raw)<=32768,"invalid report size")
    d=plistlib.loads(raw)
    require(isinstance(d,dict) and d.get("active") is False and d.get("launch_pid")==7472,"Preview not at stopped CI32 checkpoint")
    require(all(type(d.get(k)) is int and d[k]==0 for k in ("connected","submitted","inbound_text","inbound_media","server_ack","server_nack","receipt_events","errors")),"unexpected activity")
    return sha(raw)
def all_reports(root):
    hashes={"preview":aggregate_report(root)}
    for kind,name in (("paging","zfl-demo-report.plist"),("keychain","zfl-keychain-report.plist")):
        path=q(root+"/Documents/"+name)
        raw=read(f"test ! -L {path} && test -f {path} && cat {path}",15)
        require(0<len(raw)<=32768,"invalid report size")
        d=plistlib.loads(raw)
        if kind=="paging":
            require(d.get("launch_pid")==6516 and d.get("request_nonce")=="bf148201c2471d134eeb069d5e55f154" and d.get("result")=="PASS" and d.get("closed") is True and d.get("rows_after_close")==0,"prior paging report not qualified")
        else:
            require(d.get("launch_pid")==7472 and d.get("request_nonce")=="3accc9a366b844d42b3592e2cdb6a3d3" and d.get("result")=="PASS" and d.get("cleanup") is True and d.get("roundtrip_equal") is True and all(type(d.get(k)) is int and d[k]==v for k,v in (("missing_status",-25300),("create_status",0),("open_status",0),("duplicate_status",-25299),("delete_status",0),("after_delete_status",-25300))),"prior Keychain success not qualified")
        hashes[kind]=sha(raw)
    return hashes

def no_fixture(root):
    paths=[root+"/Library/Application Support/ZFLPersistenceFixtureV1"]+[root+"/Documents/zfl-persistence-"+m+".plist" for m in ("create","reopen","recover")]
    for item in paths:
        path=q(item)
        require(read(f"test ! -e {path} && test ! -L {path} && echo ABSENT",15).strip()==b"ABSENT","unexpected persistence state")

def staged(path,digest):
    st=path.lstat()
    require(stat.S_ISREG(st.st_mode) and st.st_uid==os.getuid() and st.st_mode&0o077==0 and 0<st.st_size<=128*1024*1024,"unsafe staged file")
    b=path.read_bytes()
    require(sha(b)==digest,"staged IPA checksum mismatch")
    return b
def main():
    p=argparse.ArgumentParser()
    p.add_argument("directory",type=Path)
    p.add_argument("--install",action="store_true",required=True,help="replace only exact CI 32 Preview with CI 34")
    a=p.parse_args()
    root=a.directory
    require(root.is_absolute() and root.parent==Path.home() and re.fullmatch(r"zfl-p68-[a-z0-9_]+",root.name),"unexpected staging directory")
    st=root.lstat()
    require(stat.S_ISDIR(st.st_mode) and st.st_uid==os.getuid() and st.st_mode&0o077==0,"unsafe staging directory")
    staged(root/"rollback.ipa",OLD_IPA)
    v=runpy.run_path(str(Path(__file__).with_name("preview-update-preflight-p68.py")))
    require(v["NEW"]==NEW,"candidate verifier pin mismatch")
    qualified,manifest=v["candidate"](NEW)
    NEW_IPA=manifest["ipa_sha256"]
    NEW_BIN=manifest["executable_sha256"]
    mp=root/"manifest.json"
    ms=mp.lstat()
    require(stat.S_ISREG(ms.st_mode) and ms.st_uid==os.getuid() and ms.st_nlink==1 and ms.st_mode&0o077==0 and 0<ms.st_size<=32768,"unsafe manifest")
    pre= json.loads(mp.read_text())
    require(pre.get("schema")==1 and pre.get("candidate")==manifest and pre.get("fixture_absent") is True and pre.get("preview_processes")==[] and pre.get("device_changed") is False,"candidate differs from staged preflight")
    require(pre.get("rollback",{}).get("ipa_sha256")==OLD_IPA and pre.get("rollback",{}).get("executable_sha256")==OLD_BIN,"rollback manifest mismatch")
    del qualified
    require(NEW_BIN!=OLD_BIN,"candidate identical to old binary")
    ipa=staged(root/"candidate.ipa",NEW_IPA)
    require(read("sysctl -n hw.machine",15).strip()==b"iPad2,4","wrong device")
    require(plistlib.loads(read("cat /System/Library/CoreServices/SystemVersion.plist",15))["ProductVersion"]=="9.3.5","wrong OS")
    read("command -v appinst",15)
    bundle,data=inventory()
    require(sha(read("cat "+q(bundle+"/"+APP),120))==OLD_BIN,"installed executable not exact old build")
    empty_session(data);no_request(data);no_fixture(data)
    stopped()
    report_hash=all_reports(data)
    require(pre.get("prior_report_sha256")=={"zfl-preview-report.plist":report_hash["preview"],"zfl-demo-report.plist":report_hash["paging"],"zfl-keychain-report.plist":report_hash["keychain"]},"prior reports changed since preflight")
    print("PASS: verified old installation, candidate and recovery packages; Preview stopped",flush=True)
    temp="/private/var/tmp/zfl-update-"+secrets.token_hex(12)
    path=temp+"/candidate.ipa"
    remote("umask 077; mkdir "+q(temp),timeout=15,check=True)
    attempted=False
    try:
        remote("umask 077; cat > "+q(path),input=ipa,timeout=120,check=True)
        require(sha(read("cat "+q(path),120))==NEW_IPA,"transferred IPA mismatch")
        b,d=inventory()
        require((b,d)==(bundle,data),"container changed during staging")
        empty_session(data);no_request(data);no_fixture(data);stopped()
        require(sha(read("cat "+q(bundle+"/"+APP),120))==OLD_BIN,"old executable changed")
        empty_session(data);no_request(data);no_fixture(data);stopped()
        require(all_reports(data)==report_hash,"prior reports changed before install")
        attempted=True
        print("Installing exact CI 34 Preview with appinst; no uninstall",flush=True)
        remote("appinst "+q(path),timeout=180,check=True)
        b,d=inventory()
        require(sha(read("cat "+q(b+"/"+APP),120))==NEW_BIN,"candidate executable mismatch")
        empty_session(d);no_request(d);no_fixture(d);stopped()
        print("Data container identity:", "UNCHANGED" if d==data else "CHANGED",flush=True)
        require(all_reports(d)==report_hash,"prior reports not byte-identical; inspect before further action")
        print("PASS: candidate executable verified; all three reports byte-identical; Preview stopped",flush=True)
        print("Full data preservation and rollback not established.",flush=True)
    except BaseException:
        if attempted:
            print("INSTALLATION OUTCOME UNQUALIFIED: inspect installed bundle before any retry or rollback.",flush=True)
        raise
    finally:
        r=remote("rm -f "+q(path)+"; rmdir "+q(temp),timeout=15)
        if r.returncode: print("Temporary IPA cleanup not confirmed:",temp,flush=True)
    print("Recovery IPA retained on Pi. No explicit screen action or account access.",flush=True)
if __name__=="__main__":
    main()
