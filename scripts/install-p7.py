#!/usr/bin/env python3
"""Explicit CI81 update from verified CI72, no uninstall, launch, or rollback."""
import argparse, hashlib, io, json, os, plistlib, re, runpy, secrets, stat, zipfile
from pathlib import Path

ROOT=Path(__file__).resolve().parent
STAGED=ROOT/"ci81-stage-mzkvjbfz"
OLD_BIN="b050cb804fb5418ceb6be58ff6c859cdec35f50c2e5eb3103cdb39feee6c2bf1"
OLD_IPA="1394c1cac051c853cf0f16ff25c30ba1c2c727396e4e06f4931969419cfe3fde"
NEW_BIN="00f0a917dbba01171f8ef82c4fe6753959b87ec539b7ae2cec7acc787c921f2c"
NEW_IPA="3aa9ae567f1cd73148c77cd8c52ea0e67d1f48cc64ca9de24d41406ee732b88d"
NEW_BYTES=34710160
LICENSES={
"libogg-1.3.6/AUTHORS":"6fcb33d0cdd60b5054e7df820916388b590427514288c2bab01c626bb8ae9506",
"libogg-1.3.6/COPYING":"d2ab5758336489da61c12cc5bb757da5339c4ae9001f9bb0562b4370249af814",
"libwebp-1.6.0/AUTHORS":"f251be89fd442bd9d701360730aea163cc8e2076ff03528f59267dc2c4f8b60a",
"libwebp-1.6.0/COPYING":"5aec868f669e384a22372a4e8a1a6cd7d44c64cd451f960ca69cc170d1e13acf",
"libwebp-1.6.0/PATENTS":"cc3273e0694ea5896145e0677699b53471b03ea43021ddc50e7923fbb9f5023c",
"opus-1.6.1/AUTHORS":"f9fd849e652219ce98e008303370b352d37663d0ffb27b8dc514ad93c9c7438b",
"opus-1.6.1/COPYING":"01e1167d54a096d123cf6dfbbeb19587278845c6481d2d66d545669846079551",
"opusfile-0.12/AUTHORS":"7bafd4ec8a8f284cce7a8c9dab476f141ed0de91f38947c145e49929d0922071",
"opusfile-0.12/COPYING":"0267ae795ab744c4e0f9c45e249440fdf2e75dac8c804f36066b28649bf74aaf"
}
def require(ok,msg):
    if not ok:raise RuntimeError(msg)
def sha(b):return hashlib.sha256(b).hexdigest()
def local(path,limit):
    st=path.lstat()
    require(stat.S_ISREG(st.st_mode) and st.st_uid==os.getuid() and st.st_mode&0o077==0 and 0<st.st_size<=limit,"unsafe staged file")
    return path.read_bytes()
def expected_manifest(p):
    run,head,artifact,digest=p["P7_PIN"]
    require((run,head,artifact,digest)==(47301026276,"866fda075949e82c0aa4c8c39158316794956e30",15824937935,"sha256:ab81d3176a4115d7ad68c21508e41c5b07caa37c9eb98f9f409c0d346d7cac1c"),"CI81 provenance differs")
    return dict(run=run,head=head,artifact=artifact,artifact_digest=digest,
        ipa_sha256=NEW_IPA,executable_sha256=NEW_BIN,executable_bytes=NEW_BYTES,
        embedded_entitlements=p["ENTITLEMENTS"],embedded_der_matches_xml=True,
        codec_license_sha256=LICENSES,rollback_sha256=OLD_IPA,
        installed_executable_sha256=OLD_BIN,device_changed=False)
def verify_local(p):
    st=STAGED.lstat()
    require(stat.S_ISDIR(st.st_mode) and st.st_uid==os.getuid() and st.st_mode&0o077==0,"unsafe staging directory")
    record=json.loads(local(STAGED/"manifest.json",32768))
    require(record==expected_manifest(p),"staged manifest differs")
    ipa=local(STAGED/"candidate.ipa",p["LIMIT"])
    rollback=local(STAGED/"rollback.ipa",p["LIMIT"])
    require(sha(ipa)==NEW_IPA and sha(rollback)==OLD_IPA,"IPA or rollback digest differs")
    base="Payload/ZapFastPreview.app/"
    with zipfile.ZipFile(io.BytesIO(ipa)) as z:
        licenses={name:z.read(base+"Codec-Licenses/"+name) for name in LICENSES}
        require({name:sha(content) for name,content in licenses.items()}==LICENSES,"license digest differs")
        p["verify_ipa_members"](z,licenses)
        exe=z.read(base+"ZapFastPreview")
        require(len(exe)==NEW_BYTES and sha(exe)==NEW_BIN,"candidate executable differs")
        p["check_macho"](exe)
        require(p["signed_entitlements"](exe)==p["ENTITLEMENTS"],"candidate entitlements differ")
    return ipa

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--install",action="store_true",required=True)
    parser.parse_args()
    os.umask(0o077)
    p=runpy.run_path(str(ROOT/"preview-recovery-package.py"))
    v=runpy.run_path(str(ROOT/"preview-install-p68.py"))
    read,q,remote=v["read"],v["q"],v["remote"]
    require(read("sysctl -n hw.machine",15).strip()==b"iPad2,4","wrong hardware")
    require(plistlib.loads(read("cat /System/Library/CoreServices/SystemVersion.plist",15))["ProductVersion"]=="9.3.5","wrong OS")
    read("command -v appinst",15)
    ipa=verify_local(p)
    evidence=STAGED/"installed-ci81.json"
    require(not evidence.exists() and not evidence.is_symlink(),"installation evidence already exists")
    def checkpoint(expected,backup=False):
        v["stopped"]()
        bundle,data=v["inventory"]()
        v["empty_session"](data)
        v["no_request"](data)
        binary=read("cat "+q(bundle+"/ZapFastPreview"),120)
        require(sha(binary)==expected,"installed executable differs")
        p["check_macho"](binary)
        require(p["signed_entitlements"](binary)==p["ENTITLEMENTS"],"installed entitlement mismatch")
        # Only bounded aggregate diagnostic reports, no account database,
        # keychain data, media or message content. Preserve exact prior bytes.
        docs=data+"/Documents"
        names=read("LC_ALL=C ls -A "+q(docs),15).decode().splitlines()
        reports={}
        for name in names:
            if not re.fullmatch(r"zfl-[A-Za-z0-9-]+[.]plist",name):continue
            path=q(docs+"/"+name)
            require(read(f"test ! -L {path} && test -f {path} && echo FILE",15).strip()==b"FILE","unsafe report")
            raw=read("cat "+path,15)
            require(0<len(raw)<=32768,"unexpected report size")
            if name=="zfl-preview-report.plist":
                d=plistlib.loads(raw)
                require(d.get("active") is False and d.get("launch_pid")==12367 and d.get("started_at")==1796369335.8564382 and d.get("presentation_contract")==1,"offline CI72 checkpoint differs")
                require(all(type(d.get(k)) is int and d[k]==0 for k in ("connected","submitted","inbound_text","inbound_media","server_ack","server_nack","receipt_events","errors")),"unexpected prior activity")
            reports[name]=sha(raw)
            if backup:
                saved=STAGED/("before-ci81-"+name)
                if saved.exists() or saved.is_symlink():
                    require(local(saved,32768)==raw,"previous report backup differs")
                else:
                    with saved.open("xb") as f:f.write(raw)
        require("zfl-preview-report.plist" in reports,"prior aggregate missing")
        return bundle,data,reports
    before=checkpoint(OLD_BIN,backup=True)
    with (STAGED/"pre-install-ci81.json").open("x") as f:
        json.dump(dict(bundle=before[0],data_container=before[1],reports=before[2]),f,indent=2);f.write("\n");f.flush();os.fsync(f.fileno())
    print("PASS: exact CI72, rollback, CI81 IPA, entitlements and prior reports backed up",flush=True)
    temp="/private/var/tmp/zfl-update-"+secrets.token_hex(12)
    dst=temp+"/candidate.ipa"
    remote("umask 077; mkdir "+q(temp),timeout=15,check=True)
    attempted=False
    try:
        remote("umask 077; cat > "+q(dst),input=ipa,timeout=120,check=True)
        require(sha(read("cat "+q(dst),120))==NEW_IPA,"transfer digest differs")
        require(checkpoint(OLD_BIN)==before,"baseline changed during transfer")
        attempted=True
        print("Installing exact CI81; no uninstall",flush=True)
        remote("appinst "+q(dst),timeout=180,check=True)
        after=checkpoint(NEW_BIN)
        with (STAGED/"post-install-ci81.json").open("x") as f:
            json.dump(dict(bundle=after[0],data_container=after[1],reports=after[2]),f,indent=2);f.write("\n");f.flush();os.fsync(f.fileno())
        require(after[1:]==before[1:],"data container or historical reports changed; see persisted checkpoints")
        record=dict(schema=1,candidate=expected_manifest(p),stopped=True,
            data_container_unchanged=True,prior_reports_sha256=before[2])
        with evidence.open("x") as f:json.dump(record,f,indent=2);f.write("\n")
        print("PASS: CI81 installed/stopped; data container and %d reports unchanged"%len(before[2]),flush=True)
    except BaseException:
        if attempted:print("INSTALL OUTCOME UNQUALIFIED: reconcile before retry or rollback",flush=True)
        raise
    finally:
        result=remote("rm -f "+q(dst)+"; rmdir "+q(temp),timeout=15)
        if result.returncode:print("Temporary IPA cleanup not confirmed:",temp,flush=True)
    print("Rollback CI72 retained; rollback execution not qualified",flush=True)

if __name__=="__main__":
    main()
