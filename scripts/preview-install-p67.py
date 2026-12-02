#!/usr/bin/env python3
"""Explicit operator-controlled replacement of the exact offline Preview.
No uninstall, account operation, launch, automatic rollback or process kill.
"""
import argparse, hashlib, io, json, os, plistlib, re, secrets, shlex, stat, struct, subprocess, tarfile, zipfile
from pathlib import Path

APP="ZapFastPreview"
BID="com.lmhdez.zapfast-legacy.preview"
OLD_IPA="1a494f58561ee3bcfa269d0da552a280c65a1e6fae8928841f1e7fd007eac169"
OLD_BIN="698901fb6725f96df5e80257db9d1fa4c89b40f4f874db51380c35e2c6fff028"
REPO="LMhdez/zapfast-legacy"
DONOR="336fe613098e4cba5f14de50a2d422b3ce1f8f5e"
LIMIT=128*1024*1024
NEW=(46983585697,"cd24ee83579c8cde0208215ea82817f6adeae2c7",15661478018,"sha256:743e8efb989f6fe5a0ab2bcb4038a402d0d61905c7546b71130d9b576b9b814a")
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
    require(isinstance(d,dict) and d.get("active") is False,"Preview not reported inactive")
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
            require(d.get("launch_pid")==6805 and d.get("request_nonce")=="bae43a81a2968853a9ea0a2f26878a55" and d.get("result")=="FAIL" and d.get("missing_status")==-34018 and d.get("cleanup") is False and "create_status" not in d,"prior Keychain denial not qualified")
        hashes[kind]=sha(raw)
    return hashes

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
        if run==NEW[0]:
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
    if run==NEW[0]:
        require(signed_entitlements(binary)==ENTITLEMENTS,"actual embedded entitlement mismatch")
        result["embedded_entitlements"]=ENTITLEMENTS
        result["embedded_der_matches_xml"]=True
    return ipa,result

def staged(path,digest):
    st=path.lstat()
    require(stat.S_ISREG(st.st_mode) and st.st_uid==os.getuid() and st.st_mode&0o077==0 and 0<st.st_size<=128*1024*1024,"unsafe staged file")
    b=path.read_bytes()
    require(sha(b)==digest,"staged IPA checksum mismatch")
    return b
def main():
    p=argparse.ArgumentParser()
    p.add_argument("directory",type=Path)
    p.add_argument("--install",action="store_true",required=True,help="replace only exact CI 31 Preview with CI 32")
    a=p.parse_args()
    root=a.directory
    require(root.is_absolute() and root.parent==Path.home() and re.fullmatch(r"zfl-p67-[a-z0-9_]+",root.name),"unexpected staging directory")
    st=root.lstat()
    require(stat.S_ISDIR(st.st_mode) and st.st_uid==os.getuid() and st.st_mode&0o077==0,"unsafe staging directory")
    staged(root/"rollback.ipa",OLD_IPA)
    qualified,manifest=candidate(NEW)
    NEW_IPA=manifest["ipa_sha256"]
    NEW_BIN=manifest["executable_sha256"]
    require((NEW_IPA,NEW_BIN)==("7b123e59559ece6a00aef269a51cf83a0e91890d8ec2a75a55760e4dcf40e1cc","f9cdd0c83993091d4b591bbd5458d16b80105aa3a455f1aba984854a7ec4202f"),"candidate differs from operator-verified preflight")
    del qualified
    require(NEW_BIN!=OLD_BIN,"candidate identical to old binary")
    ipa=staged(root/"candidate.ipa",NEW_IPA)
    require(read("sysctl -n hw.machine",15).strip()==b"iPad2,4","wrong device")
    require(plistlib.loads(read("cat /System/Library/CoreServices/SystemVersion.plist",15))["ProductVersion"]=="9.3.5","wrong OS")
    read("command -v appinst",15)
    bundle,data=inventory()
    require(sha(read("cat "+q(bundle+"/"+APP),120))==OLD_BIN,"installed executable not exact old build")
    empty_session(data);no_request(data)
    stopped()
    report_hash=all_reports(data)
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
        require(all_reports(data)==report_hash,"prior reports changed before install")
        attempted=True
        print("Installing exact CI 32 Preview with appinst; no uninstall",flush=True)
        remote("appinst "+q(path),timeout=180,check=True)
        b,d=inventory()
        require(sha(read("cat "+q(b+"/"+APP),120))==NEW_BIN,"candidate executable mismatch")
        empty_session(d);no_request(d);stopped()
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
