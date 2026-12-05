#!/usr/bin/env python3
"""Shared exact package verifier for CI34 rollback and CI35 recovery candidate."""
import argparse, hashlib, io, json, os, plistlib, re, shlex, struct, subprocess, tarfile, tempfile, zipfile
from pathlib import Path

REPO="LMhdez/zapfast-legacy"
OLD=(46997815720,"a80f128fc6bdfcea6900d035ffbd48d2c4ab335f",15667678454,"sha256:0d130c84ed2052d855645327f126eb41cf7078efdb06e66b810c2aff66767040")
NEW_RUN=47057283634
NEW_HEAD="e67b2916d6a7b2711207622e3e23a25c883c81d1"
NEW_BRANCH="qualification/p68-recovery"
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

MEDIA_PIN=(47187860392,"18d59f01450211037294004b7660565d3847fb36",15766469205,"sha256:fceb137cd5f64a778f4ca94810b482132b917ac0298ba75618fef1a3f42a801f")
MEDIA_REGRESSION_RUN=47187860308
P7_PIN=(47301026276,"866fda075949e82c0aa4c8c39158316794956e30",15824937935,"sha256:ab81d3176a4115d7ad68c21508e41c5b07caa37c9eb98f9f409c0d346d7cac1c")
P7_REGRESSION_RUN=47301026291
CODEC_NAMES={"libwebp-1.6.0","libogg-1.3.6","opus-1.6.1","opusfile-0.12"}
LICENSE_NAMES={"COPYING","LICENSE","PATENTS","AUTHORS"}

def codec_license_evidence(z):
    """Only the versioned text files copied by the exact build-codecs.sh."""
    prefix="codec-licenses/"
    entries={}
    for entry in z.infolist():
        if not entry.filename.startswith(prefix):continue
        rel=entry.filename[len(prefix):]
        if entry.is_dir():
            require(rel=="" or rel.rstrip("/") in CODEC_NAMES,"unexpected codec evidence directory")
            continue
        parts=rel.split("/")
        require(len(parts)==2 and parts[0] in CODEC_NAMES and parts[1] in LICENSE_NAMES,
                "unexpected codec evidence file")
        require(rel not in entries and 0<entry.file_size<=262144,"duplicate or invalid codec evidence")
        require((entry.external_attr>>16)&0o170000 in (0,0o100000),"nonregular codec evidence")
        content=z.read(entry)
        require(b"\0" not in content,"binary codec evidence")
        entries[rel]=content
    require(all(any(c+"/"+name in entries for name in ("COPYING","LICENSE")) for c in CODEC_NAMES),
            "missing required codec license")
    return entries

def verify_ipa_members(z,licenses,extra_files=()):
    base=f"Payload/{APP}.app/"
    expected={base+"Info.plist",base+APP,base+"Ninegram-LICENSE.txt"}
    expected.update(base+"Codec-Licenses/"+rel for rel in licenses)
    expected.update(base+rel for rel in extra_files)
    require(sorted(z.namelist())==sorted(expected),"unexpected IPA contents")
    for entry in z.infolist():
        require(0<entry.file_size<=LIMIT,"invalid IPA entry size")
        require((entry.external_attr>>16)&0o170000 in (0,0o100000),"nonregular IPA member")
    for rel,content in licenses.items():
        name=base+"Codec-Licenses/"+rel
        require(z.getinfo(name).file_size==len(content) and z.read(name)==content,"codec license bytes differ")
        require(z.getinfo(name).external_attr>>16&0o111==0,"executable license member")

def candidate(pin):
    run,head,artifact_id,digest=pin
    media=pin in (MEDIA_PIN,P7_PIN)
    regression_run=P7_REGRESSION_RUN if pin==P7_PIN else MEDIA_REGRESSION_RUN
    require(media or run in (OLD[0],NEW_RUN),"unexpected CI run")
    require(type(artifact_id) is int and artifact_id>0 and re.fullmatch(r"sha256:[0-9a-f]{64}",digest),"explicit artifact pin required")
    require(media or (run==OLD[0] and pin==OLD) or (run==NEW_RUN and head==NEW_HEAD),"wrong package pin")
    branch="qualification/p69-archive-identity" if media else ("main" if run==OLD[0] else NEW_BRANCH)
    meta=get(f"actions/runs/{run}")
    require(meta["head_sha"]==head and meta["head_branch"]==branch and meta["path"]==".github/workflows/zapfast-p43.yml" and meta["status"]=="completed" and meta["conclusion"]=="success","CI not qualified")
    jobs=get(f"actions/runs/{run}/jobs")["jobs"]
    require(all(any(j["name"]==name and j["conclusion"]=="success" for j in jobs) for name in ("gate","rust-armv7")) ,"build not qualified")
    if media:
        regression=get(f"actions/runs/{regression_run}")
        require(meta.get("event")=="push" and regression.get("event")=="push" and regression.get("head_sha")==head and regression.get("head_branch")==branch and regression.get("path")==".github/workflows/zapfast-p69-identity.yml" and regression.get("status")=="completed" and regression.get("conclusion")=="success","media regression not qualified")
        rjobs=get(f"actions/runs/{regression_run}/jobs")["jobs"]
        require(all(len([j for j in rjobs if j["name"]==name])==1 and any(j["name"]==name and j["status"]=="completed" and j["conclusion"]=="success" for j in rjobs) for name in ("identity","codecs","upstream-media")),"media regression job missing or failed")
    arts=[a for a in get(f"actions/runs/{run}/artifacts")["artifacts"] if a["name"]=="zapfast-p43-evidence" and not a["expired"]]
    require(len(arts)==1,"missing unique evidence")
    a=arts[0]
    require(a["workflow_run"]["head_sha"]==head and a["workflow_run"]["id"]==run,"artifact provenance mismatch")
    require(0<a["size_in_bytes"]<=LIMIT and re.fullmatch(r"sha256:[0-9a-f]{64}",a["digest"]),"invalid artifact metadata")
    require(a["id"]==artifact_id and a["digest"]==digest,"artifact pin mismatch")
    raw=gh(f"actions/artifacts/{a['id']}/zip")
    require(sha(raw)==a["digest"][7:],"artifact checksum mismatch")
    filename=APP+".ipa"
    licenses={}
    with zipfile.ZipFile(io.BytesIO(raw)) as z:
        require(len(z.namelist())==len(set(z.namelist())),"duplicate artifact members")
        if media:licenses=codec_license_evidence(z)
        require(z.read("donor-commit.txt").decode().strip()==DONOR,"donor mismatch")
        require(z.read("upstream-commit.txt").decode().strip()=="c0d5bac823da23e23d0b749de947241fb5e67000","engine revision mismatch")
        require(0<z.getinfo(filename).file_size<=LIMIT,"invalid IPA size")
        ipa=z.read(filename)
        require(z.read("PREVIEW-SHA256SUMS").decode().split()==[sha(ipa),filename],"IPA checksum mismatch")
        for name in ("preview-requested-entitlements.plist","preview-signed-entitlements.plist"):
            require(plistlib.loads(z.read(name))==ENTITLEMENTS,"CI entitlement evidence mismatch")
    base=f"Payload/{APP}.app/"
    with zipfile.ZipFile(io.BytesIO(ipa)) as z:
        verify_ipa_members(z,licenses)
        info=plistlib.loads(z.read(base+"Info.plist"))
        require(info["CFBundleIdentifier"]==BID and info["CFBundleExecutable"]==APP and info["CFBundleVersion"]=="1" and info["MinimumOSVersion"]=="9.3" and info["CFBundlePackageType"]=="APPL" and 2 in info["UIDeviceFamily"] and info.get("CFBundleURLTypes")==SCHEMES,"bundle identity mismatch")
        require(b"MIT License" in z.read(base+"Ninegram-LICENSE.txt"),"donor license missing")
        require(z.getinfo(base+APP).external_attr>>16&0o111!=0,"executable mode missing")
        binary=z.read(base+APP)
    check_macho(binary)
    result=dict(run=run,head=head,artifact=a["id"],artifact_digest=a["digest"],ipa_sha256=sha(ipa),executable_sha256=sha(binary),executable_bytes=len(binary))
    require(signed_entitlements(binary)==ENTITLEMENTS,"actual embedded entitlement mismatch")
    result["embedded_entitlements"]=ENTITLEMENTS
    result["embedded_der_matches_xml"]=True
    if media:result["codec_license_sha256"]={name:sha(content) for name,content in sorted(licenses.items())}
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
    import importlib.util as _iu
    _spec=_iu.spec_from_file_location("test_p7_security_packaging",Path(__file__).with_name("test-p7-security-packaging.py"))
    _tp7=_iu.module_from_spec(_spec)
    _spec.loader.exec_module(_tp7)
    _vm=load_macho= _tp7.v_macho
    good_macho=_tp7.build_synthetic_signed_arm_macho()
    _vm.parse_macho_deep(good_macho)
    bad_macho=_tp7.build_synthetic_signed_arm_macho(corrupt_page0=True)
    try:_vm.parse_macho_deep(bad_macho)
    except RuntimeError:pass
    else:raise RuntimeError("corrupted code page accepted")
    print("PASS: synthetic XML/DER signature + deep ARMv7 Mach-O/CodeDirectory fixtures")


# No artifact ID or digest is guessed: operator supplies the independently
# reviewed CI35 values after completion. No device action in this module.
def recovery_pin(artifact,digest):
    require(type(artifact) is int and artifact>0 and isinstance(digest,str) and re.fullmatch(r"sha256:[0-9a-f]{64}",digest),"invalid CI35 pin")
    return (NEW_RUN,NEW_HEAD,artifact,digest)

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--self-test",action="store_true")
    args=p.parse_args()
    if args.self_test:
        self_test()
    else:
        p.print_help()
