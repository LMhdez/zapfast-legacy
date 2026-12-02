#!/usr/bin/env python3
"""Explicit operator-controlled replacement of the exact offline Preview.
No uninstall, account operation, launch, automatic rollback or process kill.
"""
import argparse, hashlib, io, json, os, plistlib, re, secrets, shlex, stat, struct, subprocess, tarfile, zipfile
from pathlib import Path

APP="ZapFastPreview"
BID="com.lmhdez.zapfast-legacy.preview"
OLD_IPA="4cfa87bb7b6960e4826fc4dcba20e5d9ab03cd0db9a33e43e3c236fddddb54eb"
OLD_BIN="83fc67f6270b6fcd53a24fe56c4bd280cdfb3a83c55b72ffde213be1101e6c9e"
REPO="LMhdez/zapfast-legacy"
DONOR="336fe613098e4cba5f14de50a2d422b3ce1f8f5e"
LIMIT=128*1024*1024
NEW=(46973829940,"f826f072c495da9dabd2bf4988bb23572ef35527",15657781890,"sha256:434eea4a6e3135fe9ece073eccfa5def6ff5a2019cf47f6702657e1404fd6118")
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
    require(isinstance(d,dict) and d.get("active") is False,"Preview not reported inactive")
    require(all(type(d.get(k)) is int and d[k]==0 for k in ("connected","submitted","inbound_text","inbound_media","server_ack","server_nack","receipt_events","errors")),"unexpected activity")
    return sha(raw)
def gh(path):return subprocess.check_output(["gh","api",f"repos/{REPO}/{path}"],timeout=240)
def get(path):return json.loads(gh(path))
def check_macho(binary):
    magic,cpu,sub,kind,ncmd,cmdsize,flags=struct.unpack_from("<7I",binary)
    require((magic,cpu,sub&0xffffff,kind)==(0xfeedface,12,9,2),"not ARMv7 executable")
    require(0<ncmd<=cmdsize//8 and 28+cmdsize<=len(binary),"bad Mach-O load commands")
    pos=28; versions=[];signed=0
    for _ in range(ncmd):
        cmd,size=struct.unpack_from("<II",binary,pos)
        require(8<=size<=28+cmdsize-pos,"invalid load command")
        if cmd==0x25:
            require(size>=16,"invalid version command")
            versions.append(struct.unpack_from("<I",binary,pos+8)[0])
        if cmd==0x32: raise RuntimeError("modern build version command")
        if cmd==0x1d:
            require(size>=16,"invalid signature command")
            offset,count=struct.unpack_from("<II",binary,pos+8)
            require(0<offset<offset+count<=len(binary),"invalid signature bounds")
            signed+=1
        pos+=size
    require(pos==28+cmdsize and versions==[0x90300] and signed==1,"deployment or signature mismatch")


def candidate(pin):
    run,head,artifact_id,digest=pin
    meta=get(f"actions/runs/{run}")
    require(meta["head_sha"]==head and meta["head_branch"]=="main" and meta["path"]==".github/workflows/zapfast-p43.yml" and meta["status"]=="completed" and meta["conclusion"]=="success","CI not qualified")
    jobs=get(f"actions/runs/{run}/jobs")["jobs"]
    require(all(any(j["name"]==name and j["conclusion"]=="success" for j in jobs) for name in ("gate","rust-armv7")) if run==NEW[0] else any(j["name"]=="rust-armv7" and j["conclusion"]=="success" for j in jobs),"build not qualified")
    arts=[a for a in get(f"actions/runs/{run}/artifacts")["artifacts"] if a["name"]=="zapfast-p43-evidence" and not a["expired"]]
    require(len(arts)==1,"missing unique evidence")
    a=arts[0]
    require(a["workflow_run"]["head_sha"]==head and a["workflow_run"]["id"]==run,"artifact provenance mismatch")
    require(0<a["size_in_bytes"]<=LIMIT and re.fullmatch(r"sha256:[0-9a-f]{64}",a["digest"]),"invalid artifact metadata")
    if artifact_id is not None: require(a["id"]==artifact_id and a["digest"]==digest,"rollback artifact mismatch")
    raw=gh(f"actions/artifacts/{a['id']}/zip")
    require(sha(raw)==a["digest"][7:],"artifact checksum mismatch")
    filename=APP+".ipa"
    with zipfile.ZipFile(io.BytesIO(raw)) as z:
        require(z.read("donor-commit.txt").decode().strip()==DONOR,"donor mismatch")
        require(0<z.getinfo(filename).file_size<=LIMIT,"invalid IPA size")
        ipa=z.read(filename)
        require(z.read("PREVIEW-SHA256SUMS").decode().split()==[sha(ipa),filename],"IPA checksum mismatch")
    base=f"Payload/{APP}.app/"
    with zipfile.ZipFile(io.BytesIO(ipa)) as z:
        require(sorted(z.namelist())==sorted([base+"Info.plist",base+APP,base+"Ninegram-LICENSE.txt"]),"unexpected IPA contents")
        require(all(0<x.file_size<=LIMIT for x in z.infolist()),"invalid IPA entry size")
        info=plistlib.loads(z.read(base+"Info.plist"))
        require(info["CFBundleIdentifier"]==BID and info["CFBundleExecutable"]==APP and info["CFBundleVersion"]=="1" and info["MinimumOSVersion"]=="9.3" and info["CFBundlePackageType"]=="APPL" and 2 in info["UIDeviceFamily"] and info.get("CFBundleURLTypes")==SCHEMES,"bundle identity mismatch")
        require(b"MIT License" in z.read(base+"Ninegram-LICENSE.txt"),"donor license missing")
        require(z.getinfo(base+APP).external_attr>>16&0o111!=0,"executable mode missing")
        binary=z.read(base+APP)
    check_macho(binary)
    return ipa,dict(run=run,head=head,artifact=a["id"],artifact_digest=a["digest"],ipa_sha256=sha(ipa),executable_sha256=sha(binary),executable_bytes=len(binary))

def staged(path,digest):
    st=path.lstat()
    require(stat.S_ISREG(st.st_mode) and st.st_uid==os.getuid() and st.st_mode&0o077==0 and 0<st.st_size<=128*1024*1024,"unsafe staged file")
    b=path.read_bytes()
    require(sha(b)==digest,"staged IPA checksum mismatch")
    return b
def main():
    p=argparse.ArgumentParser()
    p.add_argument("directory",type=Path)
    mode=p.add_mutually_exclusive_group(required=True)
    mode.add_argument("--install",action="store_true",help="replace only exact CI 29 Preview with CI 31")
    mode.add_argument("--stop-pid",type=int,choices=[6036],help="stop the exact observed inactive offline CI 29 Preview; no installation")
    a=p.parse_args()
    require(a.install or a.stop_pid==6036,"explicit operation required")
    root=a.directory
    require(root.is_absolute() and root.parent==Path.home() and re.fullmatch(r"zfl-p66-[a-z0-9_]+",root.name),"unexpected staging directory")
    st=root.lstat()
    require(stat.S_ISDIR(st.st_mode) and st.st_uid==os.getuid() and st.st_mode&0o077==0,"unsafe staging directory")
    staged(root/"rollback.ipa",OLD_IPA)
    qualified,manifest=candidate(NEW)
    NEW_IPA=manifest["ipa_sha256"]
    NEW_BIN=manifest["executable_sha256"]
    require((NEW_IPA,NEW_BIN)==("1a494f58561ee3bcfa269d0da552a280c65a1e6fae8928841f1e7fd007eac169","698901fb6725f96df5e80257db9d1fa4c89b40f4f874db51380c35e2c6fff028"),"candidate differs from operator-verified preflight")
    del qualified
    require(NEW_BIN!=OLD_BIN,"candidate identical to old binary")
    ipa=staged(root/"candidate.ipa",NEW_IPA)
    require(read("sysctl -n hw.machine",15).strip()==b"iPad2,4","wrong device")
    require(plistlib.loads(read("cat /System/Library/CoreServices/SystemVersion.plist",15))["ProductVersion"]=="9.3.5","wrong OS")
    read("command -v appinst",15)
    bundle,data=inventory()
    require(sha(read("cat "+q(bundle+"/"+APP),120))==OLD_BIN,"installed executable not exact old build")
    empty_session(data);no_request(data)
    report_hash=aggregate_report(data)
    if a.stop_pid is not None:
        pid=a.stop_pid
        report_path=q(data+"/Documents/zfl-preview-report.plist")
        d=plistlib.loads(read("cat "+report_path,15))
        require(d.get("launch_pid")==pid and type(d.get("started_at")) in (float,int) and abs(d["started_at"]-1796245241.681473)<0.001,"report not the observed offline launch")
        executable=bundle+"/"+APP
        alternate=executable.removeprefix("/private")
        session=q(data+"/Library/Application Support/ZapFastSession")
        request=q(data+"/Documents/zfl-qualification-request.plist")
        # No awk, tail or external text processing on the legacy device.
        command=f"""set -e
test ! -L {session}
if test -d {session}; then
    entries=$(ls -A {session}) || exit 32
    test -z "$entries"
else
    test ! -e {session}
fi
test ! -e {request}
test ! -L {request}
set -- $(ps -p {pid} -o pid,user,stat,comm)
test "$#" -eq 8
test "$5" = "{pid}"
test "$6" = mobile
case "$8" in {q(executable)}|{q(alternate)}) ;; *) exit 33 ;; esac
echo "PASS: exact offline Preview process identified"
kill -TERM {pid}
for i in 1 2 3 4 5 6 7 8 9 10; do
    if ! kill -0 {pid} 2>/dev/null; then exit 0; fi
    sleep 1
done
exit 34
"""
        remote(command,timeout=30,check=True)
        stopped()
        empty_session(data);no_request(data)
        require(aggregate_report(data)==report_hash,"offline report changed on stop")
        print("PASS: Preview stopped; report retained; no installation or screen action",flush=True)
        return
    stopped()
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
        empty_session(data);no_request(data);stopped()
        require(sha(read("cat "+q(bundle+"/"+APP),120))==OLD_BIN,"old executable changed")
        empty_session(data);no_request(data);stopped()
        require(aggregate_report(data)==report_hash,"offline report changed before install")
        attempted=True
        print("Installing exact CI 31 Preview with appinst; no uninstall",flush=True)
        remote("appinst "+q(path),timeout=180,check=True)
        b,d=inventory()
        require(sha(read("cat "+q(b+"/"+APP),120))==NEW_BIN,"candidate executable mismatch")
        empty_session(d);no_request(d);stopped()
        print("Data container identity:", "UNCHANGED" if d==data else "CHANGED",flush=True)
        require(aggregate_report(d)==report_hash,"prior aggregate report not byte-identical; inspect before further action")
        print("PASS: candidate executable verified; prior aggregate report byte-identical; Preview stopped",flush=True)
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
