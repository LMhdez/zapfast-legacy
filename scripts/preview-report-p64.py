#!/usr/bin/env python3
"""Read-only qualification of the already observed CI 29 launch. No foreground request."""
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
def main():
    require(read("sysctl -n hw.machine",15).strip()==b"iPad2,4","wrong device")
    require(plistlib.loads(read("cat /System/Library/CoreServices/SystemVersion.plist",15))["ProductVersion"]=="9.3.5","wrong OS")
    bundle,data=inventory()
    require(sha(read("cat "+q(bundle+"/"+APP),120))==NEW_BIN,"candidate executable mismatch")
    path=q(data+"/Documents/zfl-preview-report.plist")
    raw=read(f"test ! -L {path} && test -f {path} && cat {path}",15)
    require(0<len(raw)<=32768,"invalid report size")
    d=plistlib.loads(raw)
    require(isinstance(d,dict),"invalid report")
    require(type(d.get("launch_pid")) is int and d["launch_pid"]==6036,"not the observed launch PID")
    require(type(d.get("started_at")) in (int,float) and abs(d["started_at"]-1796245241.681473)<0.001,"not the observed launch timestamp")
    contract=d.get("presentation_contract")
    require(contract is True or (type(contract) is int and contract==1),"presentation contract failed")
    keys=("connected","submitted","inbound_text","inbound_media","server_ack","server_nack","receipt_events","errors")
    require(all(type(d.get(k)) is int and d[k]==0 for k in keys),"unexpected or missing activity counters")
    require(type(d.get("active")) is bool,"invalid active flag")
    session=q(data+"/Library/Application Support/ZapFastSession")
    require(read(f'if test -L {session}; then exit 31; elif test -d {session}; then entries=$(ls -A {session}) || exit 32; test -z "$entries"; else test ! -e {session}; fi && echo EMPTY',15).strip()==b"EMPTY","session directory not empty")
    print("Verified candidate executable:",NEW_BIN)
    for k in ("launch_pid","started_at","presentation_contract","active")+keys:
        print(f"{k}={d[k]!r}")
    print("Session directory: EMPTY or ABSENT")
    print("PASS: persisted report matches observed CI 29 launch, presentation contract and zero activity counters")
    print("Display blank notification was observed in the original operator transcript; current display state not measured.")
if __name__=="__main__":
    main()
