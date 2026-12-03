#!/usr/bin/env python3
"""Read-only iPad preflight and local IPA staging for P6.8.
Does not install, launch, terminate, unlock, export app data or touch screen.
Rollback IPA is prepared, not proof that appinst can restore it.
"""
import argparse, hashlib, io, json, os, plistlib, re, shlex, struct, subprocess, tarfile, tempfile, zipfile
from pathlib import Path

REPO="LMhdez/zapfast-legacy"
OLD=(46983585697,"cd24ee83579c8cde0208215ea82817f6adeae2c7",15661478018,"sha256:743e8efb989f6fe5a0ab2bcb4038a402d0d61905c7546b71130d9b576b9b814a")
NEW=(46997815720,"a80f128fc6bdfcea6900d035ffbd48d2c4ab335f",15667678454,"sha256:0d130c84ed2052d855645327f126eb41cf7078efdb06e66b810c2aff66767040")
ENTITLEMENTS={"keychain-access-groups":["com.lmhdez.zapfast-legacy.preview"]}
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


def expected_der():
    # Procursus ldid: SET of SEQUENCE(key UTF8String, value).
    # Array: SEQUENCE of UTF8String. Compare the entire canonical payload.
    def tlv(tag,value):
        n=len(value)
        length=bytes([n]) if n<128 else bytes([0x80+((n.bit_length()+7)//8)])+n.to_bytes((n.bit_length()+7)//8,"big")
        return bytes([tag])+length+value
    key=tlv(0x0c,b"keychain-access-groups")
    group=tlv(0x0c,b"com.lmhdez.zapfast-legacy.preview")
    return tlv(0x31,tlv(0x30,key+tlv(0x30,group)))

def signed_entitlements(binary):
    # Read the actual embedded XML entitlement blob from the signature.
    # This is static inspection, not proof that iOS accepts the signature.
    _,_,_,_,ncmd,cmdsize,_=struct.unpack_from("<7I",binary)
    pos=28; signature=None
    for _ in range(ncmd):
        cmd,size=struct.unpack_from("<II",binary,pos)
        if cmd==0x1d:
            off,length=struct.unpack_from("<II",binary,pos+8)
            signature=binary[off:off+length]
        pos+=size
    require(signature is not None and len(signature)>=12,"missing signature")
    magic,length,count=struct.unpack_from(">III",signature)
    require(magic==0xfade0cc0 and 12+8*count<=length<=len(signature) and count<=64,"invalid signature superblob")
    ent=[];der=[];slots=set();ranges=[]
    for i in range(count):
        slot,off=struct.unpack_from(">II",signature,12+8*i)
        require(slot not in slots,"duplicate signature slot")
        slots.add(slot)
        require(12+8*count<=off<=length-8,"invalid signature slot")
        kind,size=struct.unpack_from(">II",signature,off)
        require(8<=size<=length-off,"invalid signature blob")
        require(all(off+size<=a or off>=b for a,b in ranges),"overlapping signature blobs")
        ranges.append((off,off+size))
        if slot==5:
            require(kind==0xfade7171,"wrong XML entitlement blob")
            ent.append(plistlib.loads(signature[off+8:off+size]))
        if slot==7:
            require(kind==0xfade7172,"wrong DER entitlement blob")
            der.append(signature[off+8:off+size])
    require(len(ent)==1,"expected one XML entitlement blob")
    require(len(der)==1 and der[0]==expected_der(),"DER entitlement payload differs from exact allowed group")
    return ent[0]

def candidate(pin):
    run,head,artifact_id,digest=pin
    meta=get(f"actions/runs/{run}")
    require(meta["head_sha"]==head and meta["head_branch"]=="main" and meta["path"]==".github/workflows/zapfast-p43.yml" and meta["status"]=="completed" and meta["conclusion"]=="success","CI not qualified")
    jobs=get(f"actions/runs/{run}/jobs")["jobs"]
    require(all(any(j["name"]==name and j["conclusion"]=="success" for j in jobs) for name in ("gate","rust-armv7")) ,"build not qualified")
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
        require(z.read("upstream-commit.txt").decode().strip()=="c0d5bac823da23e23d0b749de947241fb5e67000","engine revision mismatch")
        require(0<z.getinfo(filename).file_size<=LIMIT,"invalid IPA size")
        ipa=z.read(filename)
        require(z.read("PREVIEW-SHA256SUMS").decode().split()==[sha(ipa),filename],"IPA checksum mismatch")
        if run in (OLD[0],NEW[0]):
            for name in ("preview-requested-entitlements.plist","preview-signed-entitlements.plist"):
                require(plistlib.loads(z.read(name))==ENTITLEMENTS,"CI entitlement evidence mismatch")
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
    result=dict(run=run,head=head,artifact=a["id"],artifact_digest=a["digest"],ipa_sha256=sha(ipa),executable_sha256=sha(binary),executable_bytes=len(binary))
    if run in (OLD[0],NEW[0]):
        require(signed_entitlements(binary)==ENTITLEMENTS,"actual embedded entitlement mismatch")
        result["embedded_entitlements"]=ENTITLEMENTS
        result["embedded_der_matches_xml"]=True
    return ipa,result

def self_test():
    # Synthetic Mach-O signature superblob; no network or device.
    xml=plistlib.dumps(ENTITLEMENTS)
    der=expected_der()
    def image(x,d,duplicate=False):
        a=struct.pack(">II",0xfade7171,8+len(x))+x
        b=struct.pack(">II",0xfade7172,8+len(d))+d
        count=3 if duplicate else 2
        off=12+8*count
        idx=struct.pack(">IIII",5,off,7,off+len(a))
        if duplicate:idx+=struct.pack(">II",7,off+len(a))
        blob=struct.pack(">III",0xfade0cc0,off+len(a)+len(b),count)+idx+a+b
        return struct.pack("<7I",0xfeedface,12,9,2,1,16,0)+struct.pack("<4I",0x1d,16,44,len(blob))+blob
    require(signed_entitlements(image(xml,der))==ENTITLEMENTS,"positive fixture failed")
    for x,d,dup in ((xml,der+bytes([0]),False),(xml,der.replace(b"preview",b"PREVIEW"),False),(xml,der,True)):
        try:signed_entitlements(image(x,d,dup))
        except RuntimeError:continue
        raise RuntimeError("negative fixture accepted")
    require(signed_entitlements(image(plistlib.dumps({"unexpected":True}),der))!=ENTITLEMENTS,"XML mismatch fixture failed")
    print("PASS: synthetic XML/DER signature fixtures (1 positive, 4 negative)")

def main():
    p=argparse.ArgumentParser()
    p.add_argument("--self-test",action="store_true")
    p.add_argument("ssh_args",nargs=argparse.REMAINDER)
    options=p.parse_args()
    if options.self_test:
        require(not options.ssh_args,"self-test cannot use SSH")
        self_test();return
    args=options.ssh_args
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
    require(new_meta.get("head_sha")==NEW[1] and new_meta.get("status")=="completed" and new_meta.get("conclusion")=="success","P6.8 CI not qualified; no staging or device action")
    old,old_manifest=candidate(OLD)
    new,new_manifest=candidate(NEW)
    require((old_manifest["ipa_sha256"],old_manifest["executable_sha256"])==("7b123e59559ece6a00aef269a51cf83a0e91890d8ec2a75a55760e4dcf40e1cc","f9cdd0c83993091d4b591bbd5458d16b80105aa3a455f1aba984854a7ec4202f"),"recovery package differs from physical CI 32")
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
    require(rows==[],"Preview running or process inventory unavailable")
    fixture=q(roots[0]+"/Library/Application Support/ZFLPersistenceFixtureV1")
    require(read(f"test ! -e {fixture} && test ! -L {fixture} && echo ABSENT",15).strip()==b"ABSENT","unexpected persistence fixture")
    # Require the physically qualified checkpoint without exporting content.
    prior={}
    for name in ("zfl-preview-report.plist","zfl-demo-report.plist","zfl-keychain-report.plist"):
        path=q(roots[0]+"/Documents/"+name)
        raw=read(f"test ! -L {path} && test -f {path} && cat {path}",15)
        require(0<len(raw)<=32768,"invalid prior report")
        d=plistlib.loads(raw)
        if name=="zfl-preview-report.plist":
            require(d.get("active") is False and d.get("launch_pid")==7472 and all(type(d.get(k)) is int and d[k]==0 for k in ("connected","submitted","inbound_text","inbound_media","server_ack","server_nack","receipt_events","errors")),"prior Preview checkpoint mismatch")
        elif name=="zfl-demo-report.plist":
            require(d.get("launch_pid")==6516 and d.get("request_nonce")=="bf148201c2471d134eeb069d5e55f154" and d.get("result")=="PASS" and d.get("closed") is True and d.get("rows_after_close")==0,"prior paging checkpoint mismatch")
        else:
            require(d.get("launch_pid")==7472 and d.get("request_nonce")=="3accc9a366b844d42b3592e2cdb6a3d3" and d.get("result")=="PASS" and d.get("cleanup") is True and d.get("after_delete_status")==-25300,"prior Keychain checkpoint mismatch")
        prior[name]=sha(raw)
    for name in ("create","reopen","recover"):
        path=q(roots[0]+"/Documents/zfl-persistence-"+name+".plist")
        require(read(f"test ! -e {path} && test ! -L {path} && echo ABSENT",15).strip()==b"ABSENT","prior persistence report exists")
    # Local private staging only. No application data copied.
    directory=Path(tempfile.mkdtemp(prefix="zfl-p68-",dir=str(Path.home())))
    manifest=dict(schema=1,rollback=old_manifest,candidate=new_manifest,preview_processes=rows,session_directory_empty_or_absent=True,fixture_absent=True,prior_report_sha256=prior,device_changed=False)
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
