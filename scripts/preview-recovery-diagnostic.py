#!/usr/bin/env python3
"""One explicitly authorized CI35 recovery qualification phase; no automatic retry or cleanup."""
import argparse, base64, hashlib, sys, io, json, math, plistlib, re, secrets, shlex, struct, subprocess, tarfile, time, zipfile, runpy
from pathlib import Path

REPO="LMhdez/zapfast-legacy"
RUN=46932577680
HEAD="aefb80315b59fa7cd3b61e3bbc5d66c3613231d4"
APPS=(
    ("preview","ZapFastPreview","com.lmhdez.zapfast-legacy.preview","zfl-preview-report.plist"),
)
p=argparse.ArgumentParser()
SCENARIOS=("identity","key","archive","key-absent")
MODES=tuple("recover-test-"+s+suffix for s in SCENARIOS for suffix in ("","-cleanup"))
p.add_argument("--artifact",type=int,required=True)
p.add_argument("--digest",required=True)
p.add_argument("--staged",type=Path,required=True)
p.add_argument("--diagnostic",choices=MODES,required=True)
p.add_argument("--allow-recovery-test",action="store_true",required=True)
p.add_argument("--allow-recovery-delete",action="store_true",help="authorize deletion of only the interrupted synthetic fixture")
p.add_argument("--wake-passcode-free",action="store_true",help="operator confirms this iPad still has no passcode; use previously qualified uiopen prefs: before launch")
p.add_argument("ssh_args",nargs=argparse.REMAINDER)
a=p.parse_args()
ssh=a.ssh_args[1:] if a.ssh_args and a.ssh_args[0]=="--" else a.ssh_args
if not ssh:p.error("provide SSH arguments after --")
if a.diagnostic.endswith("-cleanup")!=a.allow_recovery_delete:p.error("recovery requires explicit --allow-recovery-delete; other phases must not include it")
q=shlex.quote
def require(ok,msg):
    if not ok:raise RuntimeError(msg)
def sha(b):return hashlib.sha256(b).hexdigest()
def gh(path):return subprocess.check_output(["gh","api",f"repos/{REPO}/{path}"],timeout=240)
def get(path):return json.loads(gh(path))
def remote(command,**kwargs):return subprocess.run(["ssh",*ssh,command],**kwargs)
def read(command,timeout=30):return remote(command,timeout=timeout,capture_output=True,check=True).stdout
def records(command):
    with tarfile.open(fileobj=io.BytesIO(read(command,60)),mode="r:") as t:
        for m in t:
            if m.isfile():
                require(0<m.size<=1024*1024,"oversized metadata")
                yield m.name,plistlib.loads(t.extractfile(m).read())

# Download the exact audited sleep module before any foreground request.
def prepare_teardown():
    ref="ca695d027fc9208b4f8b0b497ac8fc584ce8d1a8"
    raw=base64.b64decode(get(f"contents/scripts/display-sleep.py?ref={ref}")["content"])
    require(hashlib.sha1(b"blob "+str(len(raw)).encode()+b"\0"+raw).hexdigest()=="65bb02232ea66fbcaa62439eed7df17781e341f6","sleep module mismatch")
    ns={"__name__":"zfl_sleep"}
    exec(compile(raw,"display-sleep.py","exec"),ns)
    fixed=ns["SSH"][1:]
    legacy=fixed[:-3]+fixed[-1:]
    require(ssh==fixed or ssh==legacy,"display teardown is qualified only for the configured SSH target/options")
    return ns["sleep_display"],ns["prepare"]()

run=get(f"actions/runs/{RUN}")
require(run["head_sha"]==HEAD and run["head_branch"]=="main" and run["path"]==".github/workflows/zapfast-launch.yml" and run["status"]=="completed" and run["conclusion"]=="success","launcher CI not qualified")
jobs=get(f"actions/runs/{RUN}/jobs")["jobs"]
require(any(j["name"]=="launcher" and j["conclusion"]=="success" for j in jobs),"launcher job not qualified")
arts=[x for x in get(f"actions/runs/{RUN}/artifacts")["artifacts"] if x["name"]=="zapfast-launch-diagnostic" and not x["expired"]]
require(len(arts)==1 and arts[0]["id"]==15632404734,"expected exact physically qualified launcher artifact")
art=arts[0]
require(0<art["size_in_bytes"]<=4*1024*1024 and re.fullmatch(r"sha256:[0-9a-f]{64}",art["digest"]),"invalid artifact metadata")
archive=gh(f"actions/artifacts/{art['id']}/zip")
require(sha(archive)==art["digest"][7:],"archive checksum mismatch")
with zipfile.ZipFile(io.BytesIO(archive)) as z:
    require(0<z.getinfo("ZFLLaunch").file_size<=1024*1024,"launcher size invalid")
    b=z.read("ZFLLaunch")
    require(z.read("SHA256SUMS").decode().split()==[sha(b),"ZFLLaunch"],"launcher checksum mismatch")
    require(plistlib.loads(z.read("signed-entitlements.plist"))=={"com.apple.springboard.launchapplications":True},"unexpected entitlement evidence")
require(len(b)>=28 and struct.unpack_from("<4I",b)==(0xfeedface,12,9,2) and sha(b)=="8b5e557fb21f8bc5fca62fcdfa66c54a51d7175e8ac5eec0a6c5706c2b7e95b1","not exact qualified ARMv7 launcher")
print(f"Verified launcher run={RUN} artifact={art['id']} SHA256={sha(b)} bytes={len(b)}",flush=True)
machine=read("/usr/sbin/sysctl -n hw.machine 2>/dev/null || sysctl -n hw.machine",15).strip()
version=plistlib.loads(read("cat /System/Library/CoreServices/SystemVersion.plist",15))
require(machine==b"iPad2,4" and version.get("ProductVersion")=="9.3.5","unexpected target")
bids={bid:app for _,app,bid,_ in APPS}
bundles={bid:[] for bid in bids};roots={bid:[] for bid in bids}
for name,d in records("cd / && tar -cf - private/var/containers/Bundle/Application/*/*.app/Info.plist Applications/*.app/Info.plist"):
    bid=d.get("CFBundleIdentifier")
    if bid in bids:
        app=bids[bid]
        require(re.fullmatch(r"private/var/containers/Bundle/Application/[0-9A-Fa-f-]+/"+re.escape(app)+r"\.app/Info\.plist",name),"unexpected bundle path")
        require(d.get("CFBundleExecutable")==app and d.get("CFBundleVersion")=="1","unexpected installed bundle metadata")
        bundles[bid].append(name)
for name,d in records("cd / && tar -cf - private/var/mobile/Containers/Data/Application/*/.com.apple.mobile_container_manager.metadata.plist"):
    bid=d.get("MCMMetadataIdentifier")
    if bid in roots:
        require(re.fullmatch(r"private/var/mobile/Containers/Data/Application/[0-9A-Fa-f-]+/\.com\.apple\.mobile_container_manager\.metadata\.plist",name),"unexpected container path")
        roots[bid].append("/"+name.rsplit("/",1)[0])
for bid in bids:
    require(len(bundles[bid])==len(roots[bid])==1,"app or container not unique")
# Verify exact candidate and immutable historical archive before any launch.
def pinned(name,digest):
    path=Path(__file__).with_name(name)
    raw=path.read_bytes()
    require(hashlib.sha1(b"blob "+str(len(raw)).encode()+b"\0"+raw).hexdigest()==digest,"helper blob mismatch")
    return runpy.run_path(str(path))
v=pinned("preview-recovery-package.py","17e367b12f18f5c610d1a03f4287f3ff36012982")
u=pinned("preview-recovery-update.py","be156be1408091bf45b94a0d259efc1e0c5a9923")
def local_candidate(stage_dir,artifact,digest,v,u):
    # The complete evidence ZIP and both IPA were independently verified
    # at physical staging and again at install. Pin those observed values,
    # not whatever manifest happens to be present on disk.
    group={"keychain-access-groups":["com.lmhdez.zapfast-legacy.preview"]}
    manifest=dict(run=47057283634,head="e67b2916d6a7b2711207622e3e23a25c883c81d1",
        artifact=15695681522,artifact_digest="sha256:570d0c7f6edb0582c93b759e5166980ca7171f0e059f6043c7def1d98fb36154",
        ipa_sha256="c66f61e27bbfe062d322c1ff8f4804a905e8769886eaea9dea98d060a2d35b29",
        executable_sha256="14d1016d6e99a24a091b8b8151ed39440548235c13274fac426c464608f615cb",
        executable_bytes=33036224,embedded_entitlements=group,embedded_der_matches_xml=True)
    rollback=dict(run=46997815720,head="a80f128fc6bdfcea6900d035ffbd48d2c4ab335f",
        artifact=15667678454,artifact_digest="sha256:0d130c84ed2052d855645327f126eb41cf7078efdb06e66b810c2aff66767040",
        ipa_sha256="17835a7ef6d64057c79e6f7c539c2bc440d2f0231bf5607ee64a976c6e661d86",
        executable_sha256="97fa1423c2e7359ccbcc1266bcbfb202b967ded077e4732c269b052c61f0ffaf",
        executable_bytes=33035120,embedded_entitlements=group,embedded_der_matches_xml=True)
    require(type(artifact) is int and artifact==manifest["artifact"] and digest==manifest["artifact_digest"],"CI35 artifact pin mismatch")
    stage=u["local_stage"](stage_dir)
    require(stage==dict(schema=1,candidate=manifest,rollback=rollback,historical_sha256=u["HISTORY"],device_changed=False),"staging manifest mismatch")
    for name,pin in (("candidate.ipa",manifest),("rollback.ipa",rollback)):
        raw=u["local_file"](stage_dir/name,v["LIMIT"])
        require(sha(raw)==pin["ipa_sha256"],"staged IPA checksum mismatch: "+name)
        with zipfile.ZipFile(io.BytesIO(raw)) as z:
            binary=z.read("Payload/ZapFastPreview.app/ZapFastPreview")
        require(len(binary)==pin["executable_bytes"] and sha(binary)==pin["executable_sha256"],"staged executable checksum mismatch: "+name)
        v["check_macho"](binary)
        require(v["signed_entitlements"](binary)==group,"staged entitlement mismatch: "+name)
        del binary,raw
    for name,expected in u["HISTORY"].items():
        require(sha(u["local_file"](stage_dir/name,32768))==expected,"historical archive mismatch")
    return manifest

manifest=local_candidate(a.staged,a.artifact,a.digest,v,u)
EXPECTED=manifest["executable_sha256"]
check_macho=v["check_macho"]
signed_entitlements=v["signed_entitlements"]
ENTITLEMENTS=v["ENTITLEMENTS"]
print("PASS: verified local staged candidate and rollback; no CI35 artifact download",flush=True)
print("Verified exact CI35 diagnostic build:",EXPECTED,flush=True)
bid=APPS[0][2]
binary="/"+bundles[bid][0].rsplit("/",1)[0]+"/ZapFastPreview"
installed=read("cat "+q(binary),120)
require(sha(installed)==EXPECTED,"installed Preview hash mismatch")
check_macho(installed)
require(signed_entitlements(installed)==ENTITLEMENTS,"installed entitlement mismatch")
del installed
print("PASS: installed XML/DER entitlement group matches exact CI 35",flush=True)
def report(path):
    raw=read(f"if test -L {q(path)}; then exit 31; elif test -f {q(path)}; then cat {q(path)}; elif test -e {q(path)}; then exit 32; fi",15)
    if not raw:return None
    require(len(raw)<=32768,"oversized report")
    d=plistlib.loads(raw)
    require(isinstance(d,dict),"invalid report")
    return d
def snapshot(app):
    for cmd in ("ps ax -o pid,stat,comm","ps -ax -o pid,stat,comm","ps -A -o pid,stat,comm"):
        r=remote(cmd,capture_output=True,timeout=15)
        if r.returncode:continue
        rows=[x.strip().split(None,2) for x in r.stdout.decode(errors="replace").splitlines()]
        parsed=[x for x in rows if len(x)==3 and x[0].isdigit()]
        if parsed:return [{"pid":int(x[0]),"state":x[1]} for x in parsed if x[2].rsplit("/",1)[-1]==app]
    return None

# Refuse any session contents, including SQLite sidecars.
def empty_session():
    path=q(roots[APPS[0][2]][0]+"/Library/Application Support/ZapFastSession")
    require(read(f'if test -L {path}; then exit 31; elif test -d {path}; then entries=$(ls -A {path}) || exit 32; test -z "$entries"; else test ! -e {path}; fi && echo EMPTY',15).strip()==b"EMPTY","session directory not empty")
empty_session()
require(snapshot("ZapFastPreview")==[],"Preview already running or process inventory unavailable")
if a.wake_passcode_free:
    read("command -v uiopen",15)
sleep_display,sleep_binary=prepare_teardown()
read("command -v ln && command -v chown && command -v chmod",15)
docs=roots[bid][0]+"/Documents"
request=docs+"/zfl-qualification-request.plist"
require(read(f"test ! -L {q(docs)} && test -d {q(docs)} && test ! -e {q(request)} && test ! -L {q(request)} && echo ABSENT",15).strip()==b"ABSENT","prior request exists or documents unavailable")
# Only inspect file metadata, never read archive identity, database or key.
# Legacy iOS SSH may have neither id nor BSD stat. Use numeric POSIX ls
# and resolve the exact mobile account via the local passwd database.
support=roots[bid][0]+"/Library/Application Support"
scenario=a.diagnostic.removeprefix("recover-test-").removesuffix("-cleanup")
cleanup=a.diagnostic.endswith("-cleanup")
outer=support+"/ZFLRecoveryQualificationV1-"+scenario
fixture=outer+"/ZFLPersistenceFixtureV1"
def parse_metadata(raw):
    lines=raw.decode("ascii",errors="strict").splitlines()
    require(len(lines)==1,"expected one numeric metadata row")
    fields=lines[0].split(None,5)
    require(len(fields)==6,"malformed numeric metadata")
    mode,links,owner,group,size,_=fields
    require(re.fullmatch(r"[d-](?:[r-][w-][x-]){3}[@+.]?",mode) is not None,"unsupported file type or mode")
    require(all(re.fullmatch(r"[0-9]+",v) for v in (links,owner,group,size)),"nonnumeric metadata")
    bits=0
    for bit,c in enumerate(mode[1:10]):
        if c!="-":bits|=1<<(8-bit)
    require(int(links)>0,"invalid link count")
    return mode[0],bits,int(links),int(owner),int(size)
def metadata(path):
    p=q(path)
    return parse_metadata(read(f"test ! -L {p} && LC_ALL=C ls -ldn {p}",15))
def mobile_uid(raw):
    require(re.fullmatch(rb"[0-9]+\n",raw) is not None,"mobile account UID missing or ambiguous")
    uid=int(raw)
    require(0<uid<=2147483647,"invalid mobile account UID")
    return uid
uid=mobile_uid(read("""while IFS=: read -r account ignored uid rest; do
    if test "$account" = mobile; then printf '%s\\n' "$uid"; fi
done < /etc/passwd""",15))
# Exercise the exact metadata reader on real known directory and file
# before any request, key creation or foreground action.
home=metadata("/private/var/mobile")
document=metadata(docs)
sample=metadata(docs+"/zfl-preview-report.plist")
require(home[0]==document[0]=="d" and home[3]==document[3]==uid,"mobile directory ownership not corroborated")
require(sample[0]=="-" and sample[2]==1 and sample[3]==uid and 0<sample[4]<=32768,"mobile report metadata probe failed")
print("PASS: legacy numeric metadata reader; mobile UID",uid,flush=True)
def fixture_inventory():
    u["absent"](support+"/ZFLPersistenceFixtureV1")
    for other in SCENARIOS:
        if other!=scenario:u["absent"](support+"/ZFLRecoveryQualificationV1-"+other)
    outerq=q(outer)
    outerstate=read(f"if test -L {outerq}; then exit 31; elif test ! -e {outerq}; then echo ABSENT; elif test -d {outerq}; then echo PRESENT; else exit 32; fi",15).strip()
    if outerstate==b"ABSENT":return None
    require(outerstate==b"PRESENT","unexpected scenario root")
    kind,mode,links,owner,size=metadata(outer)
    require(kind=="d" and mode==0o700 and owner==uid,"unsafe scenario root")
    require(read(f"LC_ALL=C ls -A {outerq}",15).splitlines()==[b"ZFLPersistenceFixtureV1"],"unexpected outer entries")
    f=q(fixture)
    raw=read(f"if test -L {f}; then exit 31; elif test ! -e {f}; then echo ABSENT; elif test -d {f}; then echo PRESENT; else exit 32; fi",15).strip()
    require(raw!=b"ABSENT","incomplete scenario root")
    require(raw==b"PRESENT","invalid fixture directory state")
    kind,mode,links,owner,size=metadata(fixture)
    require(kind=="d" and mode==0o700 and owner==uid,"unsafe fixture directory")
    names=read(f"LC_ALL=C ls -A {f}",15).decode("ascii",errors="strict").splitlines()
    require(len(names)==len(set(names)) and set(names)<= {"archive-id","fixture.sqlite","fixture.sqlite-journal"} and "archive-id" in names,"unsafe fixture names")
    out={}
    for name in names:
        kind,mode,links,owner,count=metadata(fixture+"/"+name)
        require(kind=="-" and mode==0o600 and links==1 and owner==uid,"unsafe fixture file metadata")
        require((name=="archive-id" and count==32) or (name!="archive-id" and 0<=count<=2097152),"invalid fixture size")
        out[name]=count
    return out
def phase_report(mode):
    return report(docs+"/zfl-"+mode+".plist")
def normal_fixture(inv):
    return inv is not None and set(inv)=={"archive-id","fixture.sqlite"} and inv["archive-id"]==32 and 1<=inv["fixture.sqlite"]<=1048576
def exact_int(d,key,value):
    return type(d.get(key)) is int and d[key]==value
def correlated(d,agg,mode):
    return isinstance(d,dict) and exact_int(d,"schema",1) and d.get("mode")==mode and type(d.get("launch_pid")) is int and d["launch_pid"]>0 and d["launch_pid"]==agg.get("launch_pid") and isinstance(d.get("request_nonce"),str) and re.fullmatch(r"[0-9a-f]{32}",d["request_nonce"]) is not None and all(type(d.get(k)) in (int,float) and math.isfinite(d[k]) for k in ("started_at","finished_at")) and type(agg.get("started_at")) in (int,float) and math.isfinite(agg["started_at"]) and d["finished_at"]>=d["started_at"]>=agg["started_at"]-1
def lifecycle_ok(agg,detail,mode,nonce,started,previous_pid,processes):
    """Terminal native evidence does not require UIKit to remain foreground."""
    counters=("connected","submitted","inbound_text","inbound_media","server_ack","server_nack","receipt_events","errors")
    if not isinstance(agg,dict) or not isinstance(detail,dict):return False
    if not correlated(detail,agg,mode) or detail.get("request_nonce")!=nonce:return False
    if agg["launch_pid"]==previous_pid or agg["started_at"]<started-1 or detail["started_at"]<started-1:return False
    if type(agg.get("active")) is not bool:return False
    contract=agg.get("presentation_contract")
    if not (contract is True or (type(contract) is int and contract==1)):return False
    if not all(exact_int(agg,k,0) for k in counters):return False
    if not isinstance(processes,list):return False
    if not processes:return agg["active"] is False
    return len(processes)==1 and isinstance(processes[0],dict) and exact_int(processes[0],"pid",agg["launch_pid"])
def passed(d,mode):
    if not isinstance(d,dict) or mode not in MODES:return False
    scenario=mode.removeprefix("recover-test-").removesuffix("-cleanup")
    if mode.endswith("-cleanup"):
        expected=-25300 if scenario in ("identity","key-absent") else 0
        return d.get("result")=="PASS" and d.get("cleanup") is True and d.get("stage")=="complete" and exact_int(d,"delete_status",expected) and exact_int(d,"after_delete_status",-25300)
    if d.get("result")!="INJECTED" or d.get("cleanup") is not False:return False
    if scenario=="identity":
        return d.get("stage")=="after_identity" and d.get("created") is False and exact_int(d,"verified_rows",0) and exact_int(d,"key_status",-25300) and "native_status" not in d and "delete_status" not in d
    if d.get("created") is not True or not exact_int(d,"key_status",0):return False
    if scenario=="key":
        return d.get("stage")=="after_key" and exact_int(d,"verified_rows",0) and "native_status" not in d and "delete_status" not in d
    if not exact_int(d,"verified_rows",8) or not exact_int(d,"native_status",0):return False
    if scenario=="archive":return d.get("stage")=="after_archive" and "delete_status" not in d
    return d.get("stage")=="after_key_delete" and exact_int(d,"delete_status",0) and exact_int(d,"after_delete_status",-25300)
def expected_fixture(inv,scenario):
    if scenario in ("identity","key"):return inv=={"archive-id":32}
    return normal_fixture(inv)
def report_hash(name):
    path=q(docs+"/"+name)
    raw=read(f"test ! -L {path} && test -f {path} && cat {path}",15)
    require(0<len(raw)<=32768,"prior report unavailable")
    return sha(raw)
historical={name:digest for name,digest in u["HISTORY"].items() if name!="zfl-preview-report.plist"}
def preserve_history():
    require(all(report_hash(name)==digest for name,digest in historical.items()),"prior reports changed")
    u["absent"](docs+"/zfl-persistence-recover.plist")
preserve_history()
before=report(docs+"/zfl-preview-report.plist")
counters=("connected","submitted","inbound_text","inbound_media","server_ack","server_nack","receipt_events","errors")
require(before is not None and before.get("active") is False and all(exact_int(before,k,0) for k in counters),"prior report not inactive and zero-activity")
initial=before
prior={m:phase_report(m) for m in MODES}
inv=fixture_inventory()
index=MODES.index(a.diagnostic)
require(all(prior[m] is None for m in MODES[index:]),"current or future report already exists; no replay")
require(all(passed(prior[m],m) for m in MODES[:index]),"earlier scenario not qualified")
def evidence_path(m):
    return a.staged/("accepted-"+m+".json")
previous_evidence={}
for m in MODES[:index]:
    ev=json.loads(u["local_file"](evidence_path(m),32768))
    require(ev.get("schema")==1 and ev.get("mode")==m and ev.get("candidate")==manifest and ev.get("stopped") is True and ev.get("report_sha256")==report_hash("zfl-"+m+".plist"),"prior phase acceptance evidence mismatch")
    previous_evidence[m]=ev
for m in MODES[index:]:
    require(not evidence_path(m).exists() and not evidence_path(m).is_symlink(),"unexpected local evidence; no replay")
for n in range(0,index-1,2):
    x,y=prior[MODES[n]],prior[MODES[n+1]]
    require(x["launch_pid"]!=y["launch_pid"] and x["finished_at"]<=y["started_at"] and x["request_nonce"]!=y["request_nonce"],"previous scenario correlation mismatch")
if index==0:
    require(report_hash("zfl-preview-report.plist")==u["HISTORY"]["zfl-preview-report.plist"],"initial CI34 checkpoint mismatch")
else:
    require(correlated(prior[MODES[index-1]],before,MODES[index-1]) and report_hash("zfl-preview-report.plist")==previous_evidence[MODES[index-1]]["aggregate_sha256"],"prior phase not correlated to stopped aggregate")
if cleanup:require(expected_fixture(inv,scenario),"cleanup requires expected retained fixture")
else:require(inv is None,"new scenario must be absent")
print("Read-only fixture inventory:",json.dumps(inv),flush=True)
nonce=secrets.token_hex(16)
temp=docs+"/.zfl-request-"+nonce
request_bytes=None
request_staging=False
attempted=False
root="/private/var/tmp/zfl-launch-"+secrets.token_hex(12)
exe=root+"/ZFLLaunch"
remote(f"umask 077; mkdir {q(root)} && chmod 0711 {q(root)}",timeout=15,check=True)
results=[]
try:
    remote(f"umask 077; cat > {q(exe)} && chmod 0555 {q(exe)}",input=b,timeout=30,check=True)
    require(sha(read("cat "+q(exe),30))==sha(b),"launcher transfer checksum mismatch")
    for mode,app,bid,filename in APPS:
        path=roots[bid][0]+"/Documents/"+filename
        before=report(path)
        require(before==initial,"prior presentation report changed")
        require(before is not None and before.get("active") is False and all(type(before.get(k)) is int and before[k]==0 for k in ("connected","submitted","inbound_text","inbound_media","server_ack","server_nack","receipt_events","errors")),"prior report not inactive and zero-activity")
        # No activation of a potentially existing live session.
        require(snapshot(app)==[],"Preview process present or inventory unavailable")
        empty_session()
        if a.wake_passcode_free:
            # This is the operator-authorized ordinary URL request on this
            # passcode-free iPad. No passcode entry or security setting change.
            # Treat even a failed request as an attempted foreground action.
            attempted=True
            print("Requesting Settings foreground on passcode-free iPad",flush=True)
            remote("uiopen "+q("prefs:"),timeout=20,check=True)
            time.sleep(2)
            empty_session()
            require(snapshot(app)==[],"unexpected Preview process before launch")
        started=int(read("date +%s",15).strip())
        request_bytes=plistlib.dumps(dict(schema=1,nonce=nonce,mode=a.diagnostic,issued_at=started))
        require(read(f"test ! -L {q(docs)} && test -d {q(docs)} && test ! -e {q(request)} && test ! -L {q(request)} && echo ABSENT",15).strip()==b"ABSENT","prior request exists or documents unavailable")
        request_staging=True
        remote(f"set -C; umask 077; cat > {q(temp)}",input=request_bytes,timeout=15,check=True)
        require(sha(read("cat "+q(temp),15))==sha(request_bytes),"request transfer mismatch")
        remote(f"chown mobile {q(temp)} && chmod 0600 {q(temp)} && ln {q(temp)} {q(request)} && rm {q(temp)}",timeout=15,check=True)
        empty_session()
        require(snapshot(app)==[] and fixture_inventory()==inv,"unexpected Preview process or fixture before launch")
        require(report(path)==initial and all(phase_report(m)==d for m,d in prior.items()),"prior report changed before launch")
        preserve_history()
        print("Request:",a.diagnostic,nonce,flush=True)
        attempted=True
        result=remote("su mobile -c "+q(q(exe)+" "+mode),timeout=30,capture_output=True)
        print("Launcher exit:",result.returncode,flush=True)
        require(result.returncode==0,"SpringBoard launch rejected")
        deadline=time.monotonic()+80
        diagnostic=docs+"/zfl-"+a.diagnostic+".plist"
        latest=None;detail=None
        while time.monotonic()<deadline:
            d=report(path);t=report(diagnostic)
            if d and type(d.get("started_at")) in (int,float) and d["started_at"]>=started-1 and \
                type(d.get("launch_pid")) is int and d["launch_pid"]>0 and \
                (not before or (d["launch_pid"],d["started_at"])!=(before.get("launch_pid"),before.get("started_at"))):
                latest=d
                if t and t.get("request_nonce")==nonce and t.get("launch_pid")==d["launch_pid"]:
                    if t.get("result") in ("FAIL","CANCELLED","PASS","INJECTED") and correlated(t,d,a.diagnostic):
                        detail=t
                        break
            time.sleep(1)
        require(latest is not None and detail is not None,"fresh correlated reports absent")
        counters=("connected","submitted","inbound_text","inbound_media","server_ack","server_nack","receipt_events","errors")
        # Show correlated native evidence before the lifecycle gate.
        fields=("mode","result","stage","cleanup","created","verified_rows","key_status","native_status","delete_status","after_delete_status")
        print("Launch PID:",latest["launch_pid"],"started_at:",latest["started_at"],"active:",latest.get("active"),flush=True)
        print(json.dumps({k:detail[k] for k in fields if k in detail},indent=2),flush=True)
        require(lifecycle_ok(latest,detail,a.diagnostic,nonce,started,before.get("launch_pid"),snapshot(app)),"terminal lifecycle evidence not qualified; reconcile read-only, no retry")
        require(passed(detail,a.diagnostic),"phase failed; preserve fixture, no automatic recovery")
        post=fixture_inventory()
        require(post is None if cleanup else expected_fixture(post,scenario),"fixture postcondition failed")
        preserve_history()
        for previous,old in prior.items():
            if previous!=a.diagnostic:require(phase_report(previous)==old,"previous phase report changed")
        require(type(detail.get("finished_at")) in (int,float) and type(detail.get("started_at")) in (int,float) and detail["finished_at"]>=detail["started_at"]>=started-1,"diagnostic timestamps invalid")
        require(read(f"test ! -e {q(request)} && test ! -L {q(request)} && echo ABSENT",15).strip()==b"ABSENT","request not consumed")
        empty_session()
        results.append(True)

finally:
    original=sys.exc_info()[0] is not None
    failures=[]
    if request_staging:
        try:
            # Remove only this invocation's request. Never remove a different
            # pending request or any real application data.
            for item in (temp,request):
                raw=read(f"if test -L {q(item)}; then exit 31; elif test -f {q(item)}; then cat {q(item)}; fi",15)
                if raw:
                    require(raw==request_bytes,"foreign or partial request left untouched")
                    remote("rm "+q(item),timeout=15,check=True)
            print("Request cleanup: PASS",flush=True)
        except Exception as exc:
            failures.append(exc)
            print("Request cleanup FAILED:",type(exc).__name__,file=sys.stderr,flush=True)
    try:
        remote(f"rm -f {q(exe)}; rmdir {q(root)}",timeout=15,check=True)
    except Exception as exc:
        failures.append(exc)
        print("Launcher cleanup FAILED:",type(exc).__name__,file=sys.stderr,flush=True)
    if attempted:
        try:
            sleep_display(sleep_binary)
        except Exception as exc:
            failures.append(exc)
            print("Display teardown FAILED:",type(exc).__name__,file=sys.stderr,flush=True)
    if failures and not original:
        raise RuntimeError("One or more teardown operations failed") from failures[0]
require(results==[True],"diagnostic not qualified; no automatic retry")
# Successful phase only: require inactive zero-activity report following
# verified display teardown, and stop the exact correlated process.
deadline=time.monotonic()+10
while True:
    after=report(docs+"/zfl-preview-report.plist")
    running=snapshot("ZapFastPreview")
    require(lifecycle_ok(after,detail,a.diagnostic,nonce,started,before.get("launch_pid"),running) and after["started_at"]==latest["started_at"],"terminal evidence changed after display teardown; no signal")
    if after["active"] is False:break
    require(time.monotonic()<deadline,"inactive checkpoint not confirmed; do not stop automatically")
    time.sleep(1)
require(phase_report(a.diagnostic)==detail,"phase report changed")
pid=latest["launch_pid"]
running=snapshot("ZapFastPreview")
require(running is not None,"process inventory unavailable")
if running:
    require(len(running)==1 and running[0]["pid"]==pid,"unexpected process; no signal")
    empty_session()
    require(read(f"test ! -e {q(request)} && test ! -L {q(request)} && echo ABSENT",15).strip()==b"ABSENT","request remains before stop")
    require(fixture_inventory()==post,"fixture changed before stop")
    require(report(docs+"/zfl-preview-report.plist")==after and phase_report(a.diagnostic)==detail,"terminal reports changed before stop")
    command=f"""set -e
set -- $(ps -p {pid} -o pid,user,stat,comm)
test "$#" -eq 8
test "$5" = "{pid}"
test "$6" = mobile
case "$8" in {q(binary)}|{q(binary.removeprefix("/private"))}) ;; *) exit 33 ;; esac
kill -TERM {pid}
for i in 1 2 3 4 5 6 7 8 9 10; do
    if ! kill -0 {pid} 2>/dev/null; then exit 0; fi
    sleep 1
done
exit 34
"""
    remote(command,timeout=30,check=True)
require(snapshot("ZapFastPreview")==[],"Preview not stopped")
require(report(docs+"/zfl-preview-report.plist")==after and phase_report(a.diagnostic)==detail,"reports changed after stop")
require(fixture_inventory()==post,"fixture changed after stop")
empty_session()
preserve_history()
for previous,old in prior.items():
    if previous!=a.diagnostic:require(phase_report(previous)==old,"previous phase report changed after stop")
require(read(f"test ! -e {q(request)} && test ! -L {q(request)} && echo ABSENT",15).strip()==b"ABSENT","request remains")
for m,ev in previous_evidence.items():
    require(report_hash("zfl-"+m+".plist")==ev["report_sha256"],"prior recovery report bytes changed")
evidence={"schema":1,"candidate":manifest,"mode":a.diagnostic,"nonce":nonce,"pid":pid,"report_sha256":report_hash("zfl-"+a.diagnostic+".plist"),"aggregate_sha256":report_hash("zfl-preview-report.plist"),"stopped":True,"fixture":post}
require(report(docs+"/zfl-preview-report.plist")==after and phase_report(a.diagnostic)==detail,"report changed during acceptance")
u["private_write"](evidence_path(a.diagnostic),(json.dumps(evidence,indent=2)+"\n").encode())
print("PASS:",a.diagnostic,"correlated recovery checkpoint, display teardown and verified stop; no physical display-state claim",flush=True)
print("Local acceptance evidence:",evidence_path(a.diagnostic),flush=True)
