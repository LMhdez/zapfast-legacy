#!/usr/bin/env python3
"""Read-only iPad preflight and local IPA staging for P6.6.
Does not install, launch, terminate, unlock, export app data or touch screen.
Rollback IPA is prepared, not proof that appinst can restore it.
"""
import argparse, hashlib, io, json, os, plistlib, re, shlex, struct, subprocess, tarfile, tempfile, zipfile
from pathlib import Path

REPO="LMhdez/zapfast-legacy"
OLD=(46963166243,"8fe7843e5f17035ecbd964ed01870da5d8d17410",15650451507,"sha256:1fa24bbcc25be373fb5c0cdb5945f6424174a7ae2f9e96ad19993edee84f835e")
NEW=(46973829940,"f826f072c495da9dabd2bf4988bb23572ef35527",None,None)
APP="ZapFastPreview"
BID="com.lmhdez.zapfast-legacy.preview"
DONOR="336fe613098e4cba5f14de50a2d422b3ce1f8f5e"
LIMIT=128*1024*1024
SCHEMES=[{"CFBundleURLName":"com.lmhdez.zapfast-legacy.offline-launch","CFBundleURLSchemes":["zfl-preview-offline-8f31"]}]

def require(ok,reason):
    if not ok: raise RuntimeError(reason)
def sha(b): return hashlib.sha256(b).hexdigest()
def gh(path): return subprocess.check_output(["gh","api",f"repos/{REPO}/{path}"],timeout=240)
def get(path): return json.loads(gh(path))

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

def main():
    p=argparse.ArgumentParser()
    p.add_argument("ssh_args",nargs=argparse.REMAINDER)
    args=p.parse_args().ssh_args
    if args and args[0]=="--": args=args[1:]
    if not args: p.error("provide SSH options after --")
    q=shlex.quote
    def read(cmd,timeout=60):
        return subprocess.check_output(["ssh",*args,cmd],timeout=timeout)
    def records(cmd):
        with tarfile.open(fileobj=io.BytesIO(read(cmd)),mode="r:") as t:
            for m in t:
                if m.isfile():
                    require(0<m.size<=1024*1024,"oversized metadata")
                    yield m.name,plistlib.loads(t.extractfile(m).read())
    # Require NEW success before downloading either archive or using SSH.
    new_meta=get(f"actions/runs/{NEW[0]}")
    require(new_meta.get("head_sha")==NEW[1] and new_meta.get("status")=="completed" and new_meta.get("conclusion")=="success","P6.6 CI not qualified; no staging or device action")
    old,old_manifest=candidate(OLD)
    new,new_manifest=candidate(NEW)
    require(old_manifest["executable_sha256"]!=new_manifest["executable_sha256"],"candidate is not different")
    print("Both exact CI packages verified",flush=True)
    require(read("sysctl -n hw.machine",15).strip()==b"iPad2,4","unexpected target")
    require(plistlib.loads(read("cat /System/Library/CoreServices/SystemVersion.plist",15))["ProductVersion"]=="9.3.5","unexpected OS")
    read("command -v appinst",15)
    bundles=[];roots=[]
    for name,d in records("cd / && tar -cf - private/var/containers/Bundle/Application/*/*.app/Info.plist Applications/*.app/Info.plist"):
        if d.get("CFBundleIdentifier")==BID:
            require(re.fullmatch(r"private/var/containers/Bundle/Application/[0-9A-Fa-f-]+/ZapFastPreview\.app/Info\.plist",name),"unexpected installed path")
            require(d.get("CFBundleExecutable")==APP and d.get("CFBundleVersion")=="1" and d.get("CFBundleURLTypes")==SCHEMES,"installed metadata mismatch")
            bundles.append("/"+name.rsplit("/",1)[0])
    for name,d in records("cd / && tar -cf - private/var/mobile/Containers/Data/Application/*/.com.apple.mobile_container_manager.metadata.plist"):
        if d.get("MCMMetadataIdentifier")==BID:
            require(re.fullmatch(r"private/var/mobile/Containers/Data/Application/[0-9A-Fa-f-]+/\.com\.apple\.mobile_container_manager\.metadata\.plist",name),"unexpected data path")
            roots.append("/"+name.rsplit("/",1)[0])
    require(len(bundles)==len(roots)==1,"installed app/container not unique")
    require(sha(read("cat "+q(bundles[0]+"/"+APP),120))==old_manifest["executable_sha256"],"installed binary is not exact rollback candidate")
    request=q(roots[0]+"/Documents/zfl-qualification-request.plist")
    require(read(f"test ! -e {request} && test ! -L {request} && echo ABSENT",15).strip()==b"ABSENT","diagnostic request already exists; investigate")
    session=roots[0]+"/Library/Application Support/ZapFastSession"
    # No account file read; refuse all contents, including SQLite sidecars.
    require(read(f"if test -L {q(session)}; then echo BLOCKED; elif test -d {q(session)}; then entries=$(ls -A {q(session)}) || exit 32; if test -z \"$entries\"; then echo EMPTY; else echo BLOCKED; fi; elif test -e {q(session)}; then echo BLOCKED; else echo ABSENT; fi",15).strip() in (b"EMPTY",b"ABSENT"),"session directory not empty; refusing update preparation")
    rows=None
    for cmd in ("ps ax -o pid,stat,comm","ps -ax -o pid,stat,comm","ps -A -o pid,stat,comm"):
        try: lines=read(cmd,15).decode(errors="replace").splitlines()
        except subprocess.CalledProcessError: continue
        parsed=[line.strip().split(None,2) for line in lines]
        parsed=[row for row in parsed if len(row)==3 and row[0].isdigit()]
        if parsed:
            rows=[dict(pid=int(row[0]),state=row[1]) for row in parsed if row[2].rsplit("/",1)[-1]==APP]
            break
    require(rows is not None,"process inventory unavailable")
    # Local private staging only. No application data copied.
    directory=Path(tempfile.mkdtemp(prefix="zfl-p66-",dir=str(Path.home())))
    manifest=dict(schema=1,rollback=old_manifest,candidate=new_manifest,preview_processes=rows,session_directory_empty_or_absent=True,device_changed=False)
    for name,data in (("rollback.ipa",old),("candidate.ipa",new),("manifest.json",(json.dumps(manifest,indent=2)+"\n").encode())):
        with os.fdopen(os.open(directory/name,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600),"wb") as f:
            f.write(data);f.flush();os.fsync(f.fileno())
    require(sha((directory/"rollback.ipa").read_bytes())==old_manifest["ipa_sha256"] and sha((directory/"candidate.ipa").read_bytes())==new_manifest["ipa_sha256"],"staged package mismatch")
    print(json.dumps(manifest,indent=2),flush=True)
    print("STAGED:",directory,flush=True)
    print("PASS: read-only preflight and recovery IPA staged; no installation or screen action",flush=True)
    if rows: print("UPDATE BLOCKED: Preview process still present; do not terminate automatically.",flush=True)
    print("Recovery package availability is not a tested rollback.",flush=True)

if __name__=="__main__":
    main()
