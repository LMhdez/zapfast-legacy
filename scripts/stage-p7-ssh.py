#!/usr/bin/env python3
"""Verify exact CI88/89 evidence and stage locally. No SSH or device mutation."""
import hashlib,io,json,os,plistlib,runpy,stat,tempfile,zipfile
from pathlib import Path
ROOT=Path(__file__).resolve().parent
HEAD="0bd93324c215b7109f4a92ef2e4917814ffa70c7"
BRANCH="qualification/p69-archive-identity"
PINS=((47312446467,15830876137,"653be4c6ae134187239f607c4503977a452134e60b5df8dc49f3d9e60a4b0546",False),
      (47312669105,15830883436,"4a1260823abff3f1eb4e7cbb9b600e63f82c33cdfd2a38205e7f6f7749fdc542",True))
CI81_IPA="3aa9ae567f1cd73148c77cd8c52ea0e67d1f48cc64ca9de24d41406ee732b88d"
CI81_BIN="00f0a917dbba01171f8ef82c4fe6753959b87ec539b7ae2cec7acc787c921f2c"
CI72_IPA="1394c1cac051c853cf0f16ff25c30ba1c2c727396e4e06f4931969419cfe3fde"
BASE="Payload/ZapFastPreview.app/"
MARKERS=(b"ZFL_SSH_QUALIFICATION_STATUS_V1",b"zfl-ssh-qualification-request.plist",
         b"zfl-ssh-qualification-response.plist",b"zfl-ssh-qualification-ledger")
def require(ok,msg):
    if not ok: raise RuntimeError(msg)
def sha(b):return hashlib.sha256(b).hexdigest()
def local(path,limit):
    fd=os.open(path,os.O_RDONLY|os.O_NOFOLLOW|os.O_NONBLOCK)
    with os.fdopen(fd,"rb") as f:
        st=os.fstat(f.fileno())
        require(stat.S_ISREG(st.st_mode) and st.st_uid==os.getuid() and
                stat.S_IMODE(st.st_mode)&0o077==0 and st.st_nlink==1 and 0<st.st_size<=limit,"unsafe local package")
        b=f.read(limit+1)
        require(len(b)==st.st_size,"package size changed")
    return b
def qualified(p,run,event,workflow,names):
    meta=p["get"](f"actions/runs/{run}")
    require(meta["id"]==run and meta["head_sha"]==HEAD and meta["head_branch"]==BRANCH and
            meta["path"]==workflow and meta["event"]==event and meta["status"]=="completed" and
            meta["conclusion"]=="success","run not qualified")
    jobs=p["get"](f"actions/runs/{run}/jobs")["jobs"]
    for name in names:
        j=[x for x in jobs if x["name"]==name]
        require(len(j)==1 and j[0]["status"]=="completed" and j[0]["conclusion"]=="success","required job not qualified: "+name)
def candidate(p,pin,baseline_licenses):
    run,aid,digest,lab=pin
    qualified(p,run,"workflow_dispatch" if lab else "push",".github/workflows/zapfast-p43.yml",("gate","rust-armv7"))
    name="zapfast-p43-ssh-qualification-evidence" if lab else "zapfast-p43-evidence"
    arts=[x for x in p["get"](f"actions/runs/{run}/artifacts")["artifacts"] if x["name"]==name and not x["expired"]]
    require(len(arts)==1,"artifact not unique")
    a=arts[0]
    require(a["id"]==aid and a["digest"]=="sha256:"+digest and a["workflow_run"]["id"]==run and
            a["workflow_run"]["head_sha"]==HEAD and 0<a["size_in_bytes"]<=p["LIMIT"],"artifact identity mismatch")
    raw=p["gh"](f"actions/artifacts/{aid}/zip")
    require(len(raw)<=p["LIMIT"] and sha(raw)==digest,"archive checksum mismatch")
    with zipfile.ZipFile(io.BytesIO(raw)) as z:
        require(len(z.namelist())==len(set(z.namelist())),"duplicate artifact members")
        require(z.read("ssh-qualification-mode.txt").strip()==(b"1" if lab else b"0"),"build mode mismatch")
        require(z.read("donor-commit.txt").decode().strip()==p["DONOR"],"donor mismatch")
        require(z.read("upstream-commit.txt").decode().strip()=="c0d5bac823da23e23d0b749de947241fb5e67000","engine mismatch")
        licenses=p["codec_license_evidence"](z)
        require(licenses==baseline_licenses,"codec license bytes differ from CI81")
        require(0<z.getinfo("ZapFastPreview.ipa").file_size<=p["LIMIT"],"IPA size")
        ipa=z.read("ZapFastPreview.ipa")
        require(z.read("PREVIEW-SHA256SUMS").decode().split()==[sha(ipa),"ZapFastPreview.ipa"],"IPA checksum mismatch")
        for key in ("preview-requested-entitlements.plist","preview-signed-entitlements.plist"):
            require(plistlib.loads(z.read(key))==p["ENTITLEMENTS"],"CI entitlement mismatch")
    with zipfile.ZipFile(io.BytesIO(ipa)) as z:
        p["verify_ipa_members"](z,licenses)
        info=plistlib.loads(z.read(BASE+"Info.plist"))
        require(info["CFBundleIdentifier"]==p["BID"] and info["CFBundleExecutable"]==p["APP"] and
                info["CFBundleVersion"]=="1" and info["MinimumOSVersion"]=="9.3" and
                info["CFBundlePackageType"]=="APPL" and 2 in info["UIDeviceFamily"] and
                info.get("CFBundleURLTypes")==p["SCHEMES"],"bundle identity mismatch")
        require(info.get("CFBundleDisplayName")==("ZapFast SSH Lab" if lab else "ZapFast Preview"),"display identity mismatch")
        require(info.get("ZFLSSHQualification") is True if lab else "ZFLSSHQualification" not in info,"qualification plist flag mismatch")
        require(b"MIT License" in z.read(BASE+"Ninegram-LICENSE.txt"),"donor license missing")
        require(z.getinfo(BASE+"ZapFastPreview").external_attr>>16&0o111!=0,"executable mode missing")
        exe=z.read(BASE+"ZapFastPreview")
    p["check_macho"](exe)
    require(p["signed_entitlements"](exe)==p["ENTITLEMENTS"],"actual signed entitlements differ")
    require(all(x in exe for x in MARKERS) if lab else all(x not in exe for x in MARKERS),"binary separation failed")
    return ipa,dict(run=run,head=HEAD,artifact=aid,artifact_sha256=digest,qualification=lab,
        ipa_sha256=sha(ipa),executable_sha256=sha(exe),executable_bytes=len(exe),
        embedded_entitlements=p["ENTITLEMENTS"],embedded_der_matches_xml=True,
        codec_license_sha256={k:sha(v) for k,v in sorted(licenses.items())})
def main():
    os.umask(0o077)
    p=runpy.run_path(str(ROOT/"preview-recovery-package.py"))
    qualified(p,47312446315,"push",".github/workflows/zapfast-p69-identity.yml",("identity","codecs","upstream-media"))
    prior=ROOT/"ci81-stage-mzkvjbfz"
    rollback=local(prior/"candidate.ipa",p["LIMIT"])
    require(sha(rollback)==CI81_IPA,"CI81 rollback mismatch")
    require(sha(local(prior/"rollback.ipa",p["LIMIT"]))==CI72_IPA,"CI72 retained rollback mismatch")
    with zipfile.ZipFile(io.BytesIO(rollback)) as z:
        exe=z.read(BASE+"ZapFastPreview")
        require(sha(exe)==CI81_BIN,"CI81 executable mismatch")
        p["check_macho"](exe)
        require(p["signed_entitlements"](exe)==p["ENTITLEMENTS"],"CI81 entitlement mismatch")
        prefix=BASE+"Codec-Licenses/"
        licenses={n[len(prefix):]:z.read(n) for n in z.namelist() if n.startswith(prefix)}
        p["verify_ipa_members"](z,licenses)
    print("PASS: exact CI81 rollback and retained CI72",flush=True)
    normal,n=candidate(p,PINS[0],licenses)
    print("PASS: CI88 normal, qualification markers absent",flush=True)
    lab,q=candidate(p,PINS[1],licenses)
    print("PASS: CI89 lab, qualification markers present",flush=True)
    require(n["executable_sha256"]!=q["executable_sha256"] and q["executable_sha256"]!=CI81_BIN,"identical binaries")
    out=Path(tempfile.mkdtemp(prefix="ci89-stage-",dir=ROOT))
    for name,data in (("normal-ci88.ipa",normal),("candidate.ipa",lab),("rollback-ci81.ipa",rollback)):
        with (out/name).open("xb") as f:f.write(data);f.flush();os.fsync(f.fileno())
    record=dict(schema=1,normal=n,qualification=q,rollback_ci81_sha256=CI81_IPA,rollback_ci72_sha256=CI72_IPA,
                device_accessed=False,device_changed=False)
    with (out/"manifest.json").open("x") as f:json.dump(record,f,indent=2);f.write("\n");f.flush();os.fsync(f.fileno())
    print(json.dumps(record,indent=2))
    print("STAGED:",out)
    print("PASS: local verification only; no installation or device access")
if __name__=="__main__":main()
