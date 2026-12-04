#!/usr/bin/env python3
"""P6.9B read-only physical staging. No install or launch."""
import argparse, ast, base64, hashlib, io, json, math, plistlib, re, runpy, subprocess, tempfile, zipfile
from pathlib import Path
REPO="LMhdez/zapfast-legacy"
REF="9ae6b14db93b2d013ae7d6c3636e5af6e8336b67"
PIN=(47073228567,"5e02576ed123470f502b25866b6599da18b58c91",15704166381,"sha256:a64057828f57e6202d26381e9b3fded06a718541f707d63b12a5a4eee5b7b937")
OLD=(47057283634,"e67b2916d6a7b2711207622e3e23a25c883c81d1",15695681522,"sha256:570d0c7f6edb0582c93b759e5166980ca7171f0e059f6043c7def1d98fb36154")
OLD_IPA="c66f61e27bbfe062d322c1ff8f4804a905e8769886eaea9dea98d060a2d35b29"
OLD_BIN="14d1016d6e99a24a091b8b8151ed39440548235c13274fac426c464608f615cb"
HELPERS={"preview-install-p68.py":"e364823878c60e256e6e23a291575e39528ca7e2","preview-recovery-package.py":"17e367b12f18f5c610d1a03f4287f3ff36012982","preview-recovery-update.py":"be156be1408091bf45b94a0d259efc1e0c5a9923","preview-recovery-diagnostic.py":"35230a6edc6da3ecf1ffbf859167b7a33a6482ec"}
SCENARIOS=("identity","key","archive","key-absent")
MODES=tuple("recover-test-"+s+suffix for s in SCENARIOS for suffix in ("","-cleanup"))
PIDS=(3032,3821,4489,5309,6027,6897,7621,8519)
NONCES=("ac37c43c2ec4a82bc618f98de32f2629","1ba45a2c191ad5e986a98b8360e5e3e5","3bf5ab224d235ce3206b7fa86fd3d9bc","5815ad11d72076b0a51d51094dda0223","f5d4e19efed829e2b30ee7a96042ca5a","621103243a9c2d27337d4306e998ec4d","1645c10875084465efdd17c8ba1a9178","cdb551197e7a372bda734a5c30b9d769")
COUNTERS=("connected","submitted","inbound_text","inbound_media","server_ack","server_nack","receipt_events","errors")
APP="ZapFastPreview"
BID="com.lmhdez.zapfast-legacy.preview"
DONOR="336fe613098e4cba5f14de50a2d422b3ce1f8f5e"
LIMIT=128*1024*1024
ENTITLEMENTS={"keychain-access-groups":[BID]}
SCHEMES=[{"CFBundleURLName":"com.lmhdez.zapfast-legacy.offline-launch","CFBundleURLSchemes":["zfl-preview-offline-8f31"]}]
def require(ok,msg):
    if not ok:raise RuntimeError(msg)
def sha(b):return hashlib.sha256(b).hexdigest()
def gh(path,*args,timeout=60):
    return subprocess.check_output(["gh","api",f"repos/{REPO}/{path}",*args],timeout=timeout)
def get(path):return json.loads(gh(path))
def helpers(work):
    for name,pin in HELPERS.items():
        raw=base64.b64decode(gh(f"contents/scripts/{name}?ref={REF}","--jq",".content"))
        require(hashlib.sha1(b"blob "+str(len(raw)).encode()+b"\0"+raw).hexdigest()==pin,"helper checksum mismatch")
        (work/name).write_bytes(raw)
    v=runpy.run_path(str(work/"preview-install-p68.py"))
    p=runpy.run_path(str(work/"preview-recovery-package.py"))
    u=runpy.run_path(str(work/"preview-recovery-update.py"))
    tree=ast.parse((work/"preview-recovery-diagnostic.py").read_text())
    names={"exact_int","passed","correlated"}
    defs=[n for n in tree.body if isinstance(n,ast.FunctionDef) and n.name in names]
    require(len(defs)==len(names),"historical contracts missing")
    ns={"MODES":MODES,"re":re,"math":math}
    exec(compile(ast.Module(body=defs,type_ignores=[]),"<pinned contracts>","exec"),ns)
    return v,p,u,ns

def verify_archive(raw,p):
    run,head,artifact_id,digest=PIN
    require(0<len(raw)<=LIMIT and sha(raw)==digest[7:],"candidate ZIP checksum mismatch")
    check_macho=p["check_macho"];signed_entitlements=p["signed_entitlements"]
    filename=APP+".ipa"
    with zipfile.ZipFile(io.BytesIO(raw)) as z:
        require(z.read("donor-commit.txt").decode().strip()==DONOR,"donor mismatch")
        require(z.read("upstream-commit.txt").decode().strip()=="c0d5bac823da23e23d0b749de947241fb5e67000","engine revision mismatch")
        require(0<z.getinfo(filename).file_size<=LIMIT,"invalid IPA size")
        ipa=z.read(filename)
        require(z.read("PREVIEW-SHA256SUMS").decode().split()==[sha(ipa),filename],"IPA checksum mismatch")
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
    result=dict(run=run,head=head,artifact=artifact_id,artifact_digest=digest,ipa_sha256=sha(ipa),executable_sha256=sha(binary),executable_bytes=len(binary))
    require(signed_entitlements(binary)==ENTITLEMENTS,"actual embedded entitlement mismatch")
    result["embedded_entitlements"]=ENTITLEMENTS
    result["embedded_der_matches_xml"]=True
    return ipa,result

def download_candidate(p):
    run,head,artifact_id,digest=PIN
    meta=get(f"actions/runs/{run}")
    require(meta["head_sha"]==head and meta["head_branch"]=="qualification/p69-archive-identity" and meta["path"]==".github/workflows/zapfast-p43.yml" and meta["status"]=="completed" and meta["conclusion"]=="success","CI37 not qualified")
    jobs=get(f"actions/runs/{run}/jobs")["jobs"]
    require(all(any(j["name"]==name and j["conclusion"]=="success" for j in jobs) for name in ("gate","rust-armv7")),"build not qualified")
    arts=[a for a in get(f"actions/runs/{run}/artifacts")["artifacts"] if a["name"]=="zapfast-p43-evidence" and not a["expired"]]
    require(len(arts)==1,"missing unique evidence")
    a=arts[0]
    require(a["workflow_run"]["head_sha"]==head and a["workflow_run"]["id"]==run and a["id"]==artifact_id and a["digest"]==digest and 0<a["size_in_bytes"]<=LIMIT,"artifact provenance mismatch")
    print("Downloading CI37 evidence ZIP once (35 MB); no device mutation",flush=True)
    raw=gh(f"actions/artifacts/{artifact_id}/zip",timeout=300)
    ipa,manifest=verify_archive(raw,p)
    return raw,ipa,manifest

def accepted(ev,d,mode,pid,nonce,manifest,raw,passed):
    return (isinstance(ev,dict) and ev.get("schema")==1 and ev.get("candidate")==manifest
        and ev.get("mode")==mode and ev.get("pid")==pid and ev.get("nonce")==nonce
        and ev.get("stopped") is True and ev.get("report_sha256")==sha(raw)
        and d.get("schema")==1 and d.get("mode")==mode and d.get("launch_pid")==pid
        and d.get("request_nonce")==nonce and passed(d,mode)
        and all(type(d.get(k)) in (int,float) and math.isfinite(d[k]) for k in ("started_at","finished_at"))
        and d["finished_at"]>=d["started_at"])

def checkpoint(v,p,u,ns,previous,expected=OLD_BIN):
    read,q=v["read"],v["q"]
    require(read("sysctl -n hw.machine",15).strip()==b"iPad2,4","wrong hardware")
    require(plistlib.loads(read("cat /System/Library/CoreServices/SystemVersion.plist",15))["ProductVersion"]=="9.3.5","wrong OS")
    read("command -v appinst",15)
    bundle,data=v["inventory"]()
    binary=read("cat "+q(bundle+"/"+APP),120)
    require(sha(binary)==expected,"installed executable differs")
    p["check_macho"](binary);require(p["signed_entitlements"](binary)==ENTITLEMENTS,"installed entitlements differ")
    del binary
    v["stopped"]();v["empty_session"](data);v["no_request"](data)
    support=data+"/Library/Application Support"
    for leaf in ["ZFLPersistenceFixtureV1","ZFLArchiveIdentityQualificationV1",*["ZFLRecoveryQualificationV1-"+s for s in SCENARIOS]]:
        u["absent"](support+"/"+leaf)
    docs=data+"/Documents"
    for leaf in ("zfl-persistence-recover.plist","zfl-identity-lab-create.plist","zfl-identity-lab-resume.plist"):
        u["absent"](docs+"/"+leaf)
    def report(name):
        path=q(docs+"/"+name)
        raw=read(f"test ! -L {path} && test -f {path} && cat {path}",15)
        require(0<len(raw)<=32768,"invalid report size")
        return raw
    old=u["local_stage"](previous)
    oldmanifest=old["candidate"]
    require((oldmanifest["run"],oldmanifest["head"],oldmanifest["artifact"],oldmanifest["artifact_digest"])==OLD and oldmanifest["ipa_sha256"]==OLD_IPA and oldmanifest["executable_sha256"]==OLD_BIN and oldmanifest["executable_bytes"]==33036224 and oldmanifest["embedded_entitlements"]==ENTITLEMENTS and oldmanifest["embedded_der_matches_xml"] is True,"CI35 manifest mismatch")
    require(old.get("historical_sha256")==u["HISTORY"] and old.get("device_changed") is False,"historical staging mismatch")
    files={}
    for name,digest in u["HISTORY"].items():
        local=u["local_file"](previous/name,32768)
        require(sha(local)==digest,"historical archive changed")
        if name!="zfl-preview-report.plist":
            raw=report(name);require(sha(raw)==digest,"historical device report changed");files[name]=raw
    previous_end=0
    for mode,pid,nonce in zip(MODES,PIDS,NONCES):
        name="zfl-"+mode+".plist"
        evname="accepted-"+mode+".json"
        evraw=u["local_file"](previous/evname,32768)
        ev=json.loads(evraw)
        raw=report(name);d=plistlib.loads(raw)
        require(accepted(ev,d,mode,pid,nonce,oldmanifest,raw,ns["passed"]),"recovery evidence mismatch: "+mode)
        require(d["started_at"]>=previous_end,"recovery chronology mismatch")
        previous_end=d["finished_at"]
        files[name]=raw;files[evname]=evraw
    raw=report("zfl-preview-report.plist");agg=plistlib.loads(raw)
    require(agg.get("active") is False and agg.get("launch_pid")==PIDS[-1] and all(type(agg.get(k)) is int and agg[k]==0 for k in COUNTERS),"final CI35 aggregate differs")
    require(agg.get("started_at")==1796287411.482678 and ns["correlated"](d,agg,MODES[-1]) and ev.get("aggregate_sha256")==sha(raw),"final CI35 aggregate not correlated")
    files["zfl-preview-report.plist"]=raw
    v["stopped"]();v["empty_session"](data);v["no_request"](data)
    return bundle,data,files

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--previous",type=Path,required=True)
    parser.add_argument("--stage",action="store_true",required=True)
    a=parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="zfl-p69-helpers-") as work:
        v,p,u,ns=helpers(Path(work))
        print("PASS: exact audited helpers",flush=True)
        bundle,data,files=checkpoint(v,p,u,ns,a.previous)
        rollback=u["local_file"](a.previous/"candidate.ipa",LIMIT)
        require(sha(rollback)==OLD_IPA,"rollback IPA mismatch")
        print("PASS: CI35 stopped; all eight accepted phases and historical reports intact",flush=True)
        raw,ipa,manifest=download_candidate(p)
        require(manifest["executable_sha256"]!=OLD_BIN,"candidate unchanged")
        directory=Path(tempfile.mkdtemp(prefix="zfl-p69-",dir=Path.home()))
        record=dict(schema=1,candidate=manifest,rollback_ipa_sha256=OLD_IPA,rollback_executable_sha256=OLD_BIN,
            prior_sha256={k:sha(b) for k,b in files.items()},previous_stage=str(a.previous),device_changed=False)
        for name,value in (("candidate.zip",raw),("candidate.ipa",ipa),("rollback.ipa",rollback),*files.items(),("manifest.json",(json.dumps(record,indent=2)+"\n").encode())):
            u["private_write"](directory/name,value)
        print(json.dumps(record,indent=2),flush=True)
        print("STAGED:",directory,flush=True)
        print("PASS: read-only staging; no device change",flush=True)
if __name__=="__main__":
    main()
