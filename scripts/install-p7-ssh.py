#!/usr/bin/env python3
"""Explicit CI89 lab installation from offline CI81. No uninstall, launch, or automatic rollback."""
import argparse,io,json,os,plistlib,re,runpy,secrets,stat,time,zipfile
from pathlib import Path
ROOT=Path(__file__).resolve().parent
STAGED=ROOT/"ci89-stage-45on2vbs"
PRIOR=ROOT/"ci81-stage-mzkvjbfz"
OLD_BIN="00f0a917dbba01171f8ef82c4fe6753959b87ec539b7ae2cec7acc787c921f2c"
OLD_IPA="3aa9ae567f1cd73148c77cd8c52ea0e67d1f48cc64ca9de24d41406ee732b88d"
NEW_BIN="0089633cfcf723e856d584ea459437ce41edce1ec99a7ad8abcb80a3e8157de5"
NEW_IPA="c5b51292b6fb395718ee5df7abfc4f76b5fa50000f233e9c14d66c2f1d3f912f"
NORMAL_BIN="e78cff0984d58e2f402d2165b459037d251ac624b07397e6dc5960747b8bc7ed"
NORMAL_IPA="6afb0040e5c6eef3e1ad40ee775a6ed320aaf73ccb4a6ca7fac01e4dccfe9972"
CI72_IPA="1394c1cac051c853cf0f16ff25c30ba1c2c727396e4e06f4931969419cfe3fde"
PID=13616
START=1796377494.506081
COUNTERS=("connected","submitted","inbound_text","inbound_media","server_ack","server_nack","receipt_events","uncertain_send","errors","clean_shutdown")
STARTUP="zfl-preview-report.plist"
BASE="Payload/ZapFastPreview.app/"
def main():
    parser=argparse.ArgumentParser(description=__doc__)
    mode=parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--preflight",action="store_true")
    mode.add_argument("--stop-offline-ci81",action="store_true")
    mode.add_argument("--install",action="store_true")
    args=parser.parse_args()
    os.umask(0o077)
    s=runpy.run_path(str(ROOT/"stage-p7-ssh.py"))
    p=runpy.run_path(str(ROOT/"preview-recovery-package.py"))
    v=runpy.run_path(str(ROOT/"preview-install-p68.py"))
    read,q,remote=v["read"],v["q"],v["remote"]
    require,sha,local=s["require"],s["sha"],s["local"]
    st=STAGED.lstat()
    require(stat.S_ISDIR(st.st_mode) and st.st_uid==os.getuid() and st.st_mode&0o077==0,"unsafe staging directory")
    record=json.loads(local(STAGED/"manifest.json",32768))
    require(record["schema"]==1 and record["device_accessed"] is False and record["device_changed"] is False,"invalid manifest")
    require(record["rollback_ci81_sha256"]==OLD_IPA and record["rollback_ci72_sha256"]==CI72_IPA,"rollback manifest mismatch")
    rollback=local(STAGED/"rollback-ci81.ipa",p["LIMIT"])
    require(sha(rollback)==OLD_IPA and sha(local(PRIOR/"rollback.ipa",p["LIMIT"]))==CI72_IPA,"rollback digest mismatch")
    with zipfile.ZipFile(io.BytesIO(rollback)) as z:
        prefix=BASE+"Codec-Licenses/"
        licenses={n[len(prefix):]:z.read(n) for n in z.namelist() if n.startswith(prefix)}
        p["verify_ipa_members"](z,licenses)
        require(sha(z.read(BASE+"ZapFastPreview"))==OLD_BIN,"rollback binary mismatch")
    def package(name,key,digest,binary,size,pin,lab):
        b=local(STAGED/name,p["LIMIT"])
        require(sha(b)==digest,"IPA hash mismatch")
        with zipfile.ZipFile(io.BytesIO(b)) as z:
            p["verify_ipa_members"](z,licenses)
            exe=z.read(BASE+"ZapFastPreview")
            info=plistlib.loads(z.read(BASE+"Info.plist"))
            require(info["CFBundleIdentifier"]==p["BID"] and info["CFBundleExecutable"]==p["APP"] and
                    info["CFBundleVersion"]=="1" and info["MinimumOSVersion"]=="9.3" and
                    info.get("CFBundleURLTypes")==p["SCHEMES"],"bundle mismatch")
            require(info.get("ZFLSSHQualification") is True if lab else "ZFLSSHQualification" not in info,"qualification flag mismatch")
        require(sha(exe)==binary and len(exe)==size,"binary hash/size mismatch")
        p["check_macho"](exe)
        require(p["signed_entitlements"](exe)==p["ENTITLEMENTS"],"signed entitlement mismatch")
        require(all(x in exe for x in s["MARKERS"]) if lab else all(x not in exe for x in s["MARKERS"]),"binary separation mismatch")
        run,aid,archive,_=pin
        expected=dict(run=run,head=s["HEAD"],artifact=aid,artifact_sha256=archive,qualification=lab,
            ipa_sha256=digest,executable_sha256=binary,executable_bytes=size,embedded_entitlements=p["ENTITLEMENTS"],
            embedded_der_matches_xml=True,codec_license_sha256={k:sha(val) for k,val in sorted(licenses.items())})
        require(record[key]==expected,"manifest package mismatch")
        return b
    package("normal-ci88.ipa","normal",NORMAL_IPA,NORMAL_BIN,34710160,s["PINS"][0],False)
    ipa=package("candidate.ipa","qualification",NEW_IPA,NEW_BIN,34711936,s["PINS"][1],True)
    require(read("sysctl -n hw.machine",15).strip()==b"iPad2,4","wrong hardware")
    require(plistlib.loads(read("cat /System/Library/CoreServices/SystemVersion.plist",15))["ProductVersion"]=="9.3.5","wrong OS")
    read("command -v appinst",15)
    saved={f.name.removeprefix("before-ci81-"):sha(local(f,32768)) for f in PRIOR.glob("before-ci81-zfl-*.plist")}
    require(len(saved)==15 and STARTUP in saved,"missing previous report backups")
    def snapshot(expected,lab,allow_running=False,backup=False):
        bundle,data=v["inventory"]()
        v["empty_session"](data);v["no_request"](data)
        exe=read("cat "+q(bundle+"/ZapFastPreview"),120)
        require(sha(exe)==expected,"installed executable differs")
        p["check_macho"](exe)
        require(p["signed_entitlements"](exe)==p["ENTITLEMENTS"],"installed entitlement mismatch")
        info=plistlib.loads(read("cat "+q(bundle+"/Info.plist"),15))
        require(info.get("ZFLSSHQualification") is True if lab else "ZFLSSHQualification" not in info,"installed lab flag mismatch")
        docs=data+"/Documents"
        names=read("LC_ALL=C ls -A "+q(docs),15).decode().splitlines()
        require(not any(n.startswith(("zfl-ssh-qualification-", ".zfl-ssh-response-")) for n in names),"unexpected SSH qualification files")
        reports={}
        for name in names:
            if not re.fullmatch(r"zfl-[A-Za-z0-9-]+[.]plist",name):continue
            path=q(docs+"/"+name)
            raw=read(f"test ! -L {path} && test -f {path} && cat {path}",15)
            require(0<len(raw)<=32768,"unexpected report size")
            if name==STARTUP:
                d=plistlib.loads(raw)
                require(d.get("active") is False and d.get("launch_pid")==PID and d.get("started_at")==START and
                        d.get("presentation_contract")==1 and d.get("lifecycle_contract") is True,"CI81 offline checkpoint changed")
                require(all(type(d.get(k)) is int and d[k]==0 for k in COUNTERS),"unexpected account activity")
            reports[name]=sha(raw)
            if backup:
                with (STAGED/("before-ci89-"+name)).open("xb") as f:f.write(raw);f.flush();os.fsync(f.fileno())
        require(set(reports)==set(saved) and all(reports[k]==saved[k] for k in saved if k!=STARTUP),"historical reports differ")
        rows=read("ps ax -o pid,user,stat,comm",15).decode().splitlines()
        rows=[r.strip().split(None,3) for r in rows]
        rows=[r for r in rows if len(r)==4 and r[0].isdigit()]
        require(bool(rows),"process inventory unavailable")
        found=[r for r in rows if r[3].rsplit("/",1)[-1]=="ZapFastPreview"]
        if found:
            require(allow_running and len(found)==1 and found[0][0]==str(PID) and found[0][1]=="mobile" and
                    found[0][2].startswith("S") and found[0][3] in (bundle+"/ZapFastPreview",bundle.removeprefix("/private")+"/ZapFastPreview"),
                    "unexpected running process")
        else:v["stopped"]()
        return dict(bundle=bundle,data_container=data,reports=reports,running=bool(found))
    def persist(name,obj):
        with (STAGED/name).open("x") as f:json.dump(obj,f,indent=2);f.write("\n");f.flush();os.fsync(f.fileno())
    if args.preflight or args.stop_offline_ci81:
        pre=snapshot(OLD_BIN,False,allow_running=True)
        print(json.dumps(pre,indent=2))
        if args.preflight:
            print("PASS: exact CI81, offline checkpoint and both rollback packages; no device change")
            return
        require(pre["running"],"CI81 already stopped; do not send a signal")
        require(snapshot(OLD_BIN,False,allow_running=True)==pre,"offline checkpoint changed")
        # Recheck exact PID, owner, state, binary path and empty session in the
        # same remote shell immediately before the single targeted signal.
        path=pre["bundle"]+"/ZapFastPreview"
        session=q(pre["data_container"]+"/Library/Application Support/ZapFastSession")
        remote(f"""set -efu
test ! -L {session} && test -d {session}
entries=$(ls -A {session})
test -z "$entries"
row=$(ps -p {PID} -o pid,user,stat,comm)
set -- $row
test "$#" -eq 8
shift 4
test "$1" = {PID}
test "$2" = mobile
case "$3" in S*) ;; *) exit 41;; esac
case "$4" in {q(path)}|{q(path.removeprefix("/private"))}) ;; *) exit 42;; esac
kill -TERM {PID}
""",timeout=15,check=True)
        for _ in range(10):
            time.sleep(1)
            rows=read("ps ax -o pid,stat,comm",15).decode().splitlines()
            if not any(r.strip().split(None,2)[0:1]==[str(PID)] for r in rows):break
        after=snapshot(OLD_BIN,False)
        require({**pre,"running":False}==after,"checkpoint changed after stop")
        print("PASS: exact offline CI81 stopped; reports preserved; no installation")
        return
    require(not any((STAGED/n).exists() or (STAGED/n).is_symlink() for n in ("pre-install-ci89.json","post-install-ci89.json","installed-ci89.json")),"prior install attempt exists; reconcile")
    before=snapshot(OLD_BIN,False)
    require(snapshot(OLD_BIN,False,backup=True)==before,"checkpoint changed during backup")
    persist("pre-install-ci89.json",before)
    print("PASS: CI81 stopped, all 15 reports backed up, CI89 and rollback verified",flush=True)
    temp="/private/var/tmp/zfl-update-"+secrets.token_hex(12)
    dst=temp+"/candidate.ipa"
    remote("umask 077; mkdir "+q(temp),timeout=15,check=True)
    attempted=False
    try:
        remote("umask 077; cat > "+q(dst),input=ipa,timeout=120,check=True)
        require(sha(read("cat "+q(dst),120))==NEW_IPA,"transfer digest differs")
        require(snapshot(OLD_BIN,False)==before,"baseline changed during transfer")
        attempted=True
        remote("appinst "+q(dst),timeout=180,check=True)
        after=snapshot(NEW_BIN,True)
        persist("post-install-ci89.json",after)
        require(after["reports"]==before["reports"],"historical reports changed")
        require(after["data_container"]==before["data_container"],"data container path changed; reconcile persisted checkpoints")
        persist("installed-ci89.json",dict(schema=1,qualification=record["qualification"],before=before,after=after))
        print("PASS: CI89 installed, stopped, container path and 15 reports unchanged")
    except BaseException:
        if attempted:print("INSTALL OUTCOME UNQUALIFIED: reconcile before retry or rollback",flush=True)
        raise
    finally:
        r=remote("rm -f "+q(dst)+"; rmdir "+q(temp),timeout=15)
        if r.returncode:print("Temporary IPA cleanup not confirmed:",temp,flush=True)
    print("Rollback CI81 retained; no launch or account action")
if __name__=="__main__":main()
