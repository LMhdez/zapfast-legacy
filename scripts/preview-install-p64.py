#!/usr/bin/env python3
"""Explicit operator-controlled replacement of the exact offline Preview.
No uninstall, account operation, launch, automatic rollback or process kill.
"""
import argparse, hashlib, io, os, plistlib, re, secrets, shlex, stat, subprocess, tarfile
from pathlib import Path

APP="ZapFastPreview"
BID="com.lmhdez.zapfast-legacy.preview"
OLD_IPA="2ecd292d6a9e2b533ffc5d289ff3a2d9f16752c77c78702931d813fd4fbed28a"
NEW_IPA="4cfa87bb7b6960e4826fc4dcba20e5d9ab03cd0db9a33e43e3c236fddddb54eb"
OLD_BIN="bcdb764473a1000465d1451dcdb2dc3b7f7cf05466280f1884673edcae98210c"
NEW_BIN="83fc67f6270b6fcd53a24fe56c4bd280cdfb3a83c55b72ffde213be1101e6c9e"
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
def staged(path,digest):
    st=path.lstat()
    require(stat.S_ISREG(st.st_mode) and st.st_uid==os.getuid() and st.st_mode&0o077==0 and 0<st.st_size<=128*1024*1024,"unsafe staged file")
    b=path.read_bytes()
    require(sha(b)==digest,"staged IPA checksum mismatch")
    return b
def main():
    p=argparse.ArgumentParser()
    p.add_argument("directory",type=Path)
    p.add_argument("--install",action="store_true",help="replace only exact old Preview with CI 29")
    a=p.parse_args()
    require(a.install,"explicit --install required")
    root=a.directory
    require(root.is_absolute() and root.parent==Path.home() and re.fullmatch(r"zfl-p64-[a-z0-9_]+",root.name),"unexpected staging directory")
    st=root.lstat()
    require(stat.S_ISDIR(st.st_mode) and st.st_uid==os.getuid() and st.st_mode&0o077==0,"unsafe staging directory")
    staged(root/"rollback.ipa",OLD_IPA)
    ipa=staged(root/"candidate.ipa",NEW_IPA)
    require(read("sysctl -n hw.machine",15).strip()==b"iPad2,4","wrong device")
    require(plistlib.loads(read("cat /System/Library/CoreServices/SystemVersion.plist",15))["ProductVersion"]=="9.3.5","wrong OS")
    read("command -v appinst",15)
    bundle,data=inventory()
    require(sha(read("cat "+q(bundle+"/"+APP),120))==OLD_BIN,"installed executable not exact old build")
    empty_session(data);stopped()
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
        empty_session(data);stopped()
        require(sha(read("cat "+q(bundle+"/"+APP),120))==OLD_BIN,"old executable changed")
        empty_session(data);stopped()
        attempted=True
        print("Installing exact CI 29 Preview with appinst; no uninstall",flush=True)
        remote("appinst "+q(path),timeout=180,check=True)
        b,d=inventory()
        require(d==data,"data container identity changed; investigate before further action")
        require(sha(read("cat "+q(b+"/"+APP),120))==NEW_BIN,"candidate executable mismatch")
        empty_session(d);stopped()
        print("PASS: candidate executable verified; original data container retained; Preview stopped",flush=True)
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
