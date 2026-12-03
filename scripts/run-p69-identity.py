#!/usr/bin/env python3
"""Two sequential CI37 identity lab phases; no cleanup, retry or account access."""
import argparse, base64, hashlib, sys, io, json, math, plistlib, re, secrets, shlex, struct, subprocess, tarfile, time, zipfile, runpy
from pathlib import Path
import os, stat, tempfile

REPO="LMhdez/zapfast-legacy"
RUN=46932577680
HEAD="aefb80315b59fa7cd3b61e3bbc5d66c3613231d4"
APPS=(
    ("preview","ZapFastPreview","com.lmhdez.zapfast-legacy.preview","zfl-preview-report.plist"),
)
p=argparse.ArgumentParser()
SCENARIOS=("identity","key","archive","key-absent")
MODES=("identity-lab-create","identity-lab-resume")
p.add_argument("--staged",type=Path,required=True)
action=p.add_mutually_exclusive_group(required=True)
action.add_argument("--run-both",action="store_true")
action.add_argument("--reconcile-create",action="store_true",help="accept only observed PID9905 creation; no new launch")
action.add_argument("--diagnostic",choices=MODES)
p.add_argument("--allow-identity-lab",action="store_true",required=True)
p.add_argument("--wake-passcode-free",action="store_true",required=True)
a=p.parse_args()
if str(a.staged)!="/home/luis/zfl-p69-gp_pj9ct":p.error("unexpected staging directory")
if a.run_both:
    for mode in MODES:
        f=a.staged/("accepted-"+mode+".json")
        if f.exists() or f.is_symlink():p.error("identity acceptance exists; reconcile, do not replay")
    for mode in MODES:
        print("\n========== "+mode+" ==========",flush=True)
        subprocess.run([sys.executable,__file__,"--staged",str(a.staged),"--diagnostic",mode,
            "--allow-identity-lab","--wake-passcode-free"],check=True)
    print("PASS: BOTH IDENTITY LAB PHASES",flush=True)
    sys.exit(0)
ssh=["-T","-p","22","-i",str(Path.home()/".ssh/ipad2-revival"),"-o","IdentitiesOnly=yes",
    "-o","HostKeyAlgorithms=+ssh-rsa","-o","HostKeyAlias=[192.168.1.76]:2222",
    "-o","StrictHostKeyChecking=yes","-o","BatchMode=yes","-o","ConnectTimeout=10","root@192.168.1.76"]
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
def load_pinned(path,digest):
    raw=path.read_bytes()
    require(hashlib.sha1(b"blob "+str(len(raw)).encode()+b"\0"+raw).hexdigest()==digest,"helper blob mismatch")
    return runpy.run_path(str(path))
stage=load_pinned(Path.home()/"zfl-p69.py","a99d691d1b143dbfc441e37e4167d25ebf5b59f3")
install=load_pinned(Path.home()/"zfl-p69-install.py","a821669522d8f2e5728f7f47c3855573229115d3")
work=tempfile.TemporaryDirectory(prefix="zfl-p69-diag-")
_,v,u,_=stage["helpers"](Path(work.name))
def local_candidate(directory):
    st=directory.lstat()
    require(stat.S_ISDIR(st.st_mode) and st.st_uid==os.getuid() and st.st_mode&0o077==0,"unsafe staging directory")
    local=u["local_file"]
    record=json.loads(local(directory/"manifest.json",32768))
    manifest=dict(run=47073228567,head="5e02576ed123470f502b25866b6599da18b58c91",
        artifact=15704166381,artifact_digest="sha256:a64057828f57e6202d26381e9b3fded06a718541f707d63b12a5a4eee5b7b937",
        ipa_sha256=install["NEW_IPA"],executable_sha256=install["NEW_BIN"],executable_bytes=33071440,
        embedded_entitlements=v["ENTITLEMENTS"],embedded_der_matches_xml=True)
    require(install["valid_stage"](record,manifest,stage["OLD_IPA"],stage["OLD_BIN"]),"staged manifest mismatch")
    require(json.loads(local(directory/"installed.json",32768))==dict(schema=1,candidate=manifest,
        prior_sha256=install["PRIOR"],stopped=True,fixture_absent=True,request_absent=True),"installation acceptance mismatch")
    for name,pin,size,digest in (("candidate.ipa",install["NEW_IPA"],33071440,install["NEW_BIN"]),
        ("rollback.ipa",stage["OLD_IPA"],33036224,stage["OLD_BIN"])):
        raw=local(directory/name,v["LIMIT"])
        require(sha(raw)==pin,"staged IPA checksum mismatch")
        with zipfile.ZipFile(io.BytesIO(raw)) as z:
            binary=z.read("Payload/ZapFastPreview.app/ZapFastPreview")
        require(len(binary)==size and sha(binary)==digest,"staged executable mismatch")
        v["check_macho"](binary)
        require(v["signed_entitlements"](binary)==v["ENTITLEMENTS"],"staged entitlement mismatch")
        del raw,binary
    install["check_evidence"]({k:local(directory/k,32768) for k in install["PRIOR"]})
    return manifest
manifest=local_candidate(a.staged)
EXPECTED=manifest["executable_sha256"]
check_macho=v["check_macho"];signed_entitlements=v["signed_entitlements"];ENTITLEMENTS=v["ENTITLEMENTS"]
print("PASS: verified local CI37 and CI35 IPA, installation evidence, and 21 historical files; no artifact download",flush=True)
bid=APPS[0][2]
binary="/"+bundles[bid][0].rsplit("/",1)[0]+"/ZapFastPreview"
installed=read("cat "+q(binary),120)
require(sha(installed)==EXPECTED,"installed Preview hash mismatch")
check_macho(installed)
require(signed_entitlements(installed)==ENTITLEMENTS,"installed entitlement mismatch")
del installed
print("PASS: installed XML/DER entitlement group matches exact CI 37",flush=True)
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
if not a.reconcile_create:require(snapshot("ZapFastPreview")==[],"Preview already running or process inventory unavailable")
if not a.reconcile_create:
    if a.wake_passcode_free:read("command -v uiopen",15)
    sleep_display,sleep_binary=prepare_teardown()
read("command -v ln && command -v chown && command -v chmod",15)
docs=roots[bid][0]+"/Documents"
request=docs+"/zfl-qualification-request.plist"
require(read(f"test ! -L {q(docs)} && test -d {q(docs)} && test ! -e {q(request)} && test ! -L {q(request)} && echo ABSENT",15).strip()==b"ABSENT","prior request exists or documents unavailable")
# Only inspect file metadata, never read archive identity, database or key.
# Legacy iOS SSH may have neither id nor BSD stat. Use numeric POSIX ls
# and resolve the exact mobile account via the local passwd database.
support=roots[bid][0]+"/Library/Application Support"
outer=support+"/ZFLArchiveIdentityQualificationV1"
fixture=outer+"/ZFLArchiveIdentityLabV1"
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
    for other in SCENARIOS:u["absent"](support+"/ZFLRecoveryQualificationV1-"+other)
    outerq=q(outer)
    state=read(f"if test -L {outerq}; then exit 31; elif test ! -e {outerq}; then echo ABSENT; elif test -d {outerq}; then echo PRESENT; else exit 32; fi",15).strip()
    if state==b"ABSENT":return None
    require(state==b"PRESENT","unexpected identity root")
    for path in (outer,fixture):
        kind,mode,links,owner,size=metadata(path)
        require(kind=="d" and mode==0o700 and owner==uid,"unsafe identity directory")
    require(set(read(f"LC_ALL=C ls -A {outerq}",15).splitlines())=={b"ZFLArchiveIdentityLabV1",b"archive-id"},"unexpected outer entries")
    require(read(f"LC_ALL=C ls -A {q(fixture)}",15).splitlines()==[b"archive.sqlite"],"unexpected archive entries")
    # Read only the explicitly synthetic ID and bounded synthetic database
    # to compute hashes. Never read or export Keychain contents.
    out={}
    for name,path,lo,hi in (("archive-id",outer+"/archive-id",32,32),("archive.sqlite",fixture+"/archive.sqlite",1,1048576)):
        kind,mode,links,owner,count=metadata(path)
        require(kind=="-" and mode==0o600 and links==1 and owner==uid and lo<=count<=hi,"unsafe lab file metadata")
        raw=read("cat "+q(path),30)
        require(len(raw)==count and metadata(path)==(kind,mode,links,owner,count),"lab file changed during read")
        out[name]={"bytes":count,"sha256":sha(raw)}
    return out
def phase_report(mode):
    return report(docs+"/zfl-"+mode+".plist")
def normal_fixture(inv):
    return isinstance(inv,dict) and set(inv)=={"archive-id","archive.sqlite"} and all(
        isinstance(inv[k],dict) and set(inv[k])=={"bytes","sha256"} and
        type(inv[k]["bytes"]) is int and lo<=inv[k]["bytes"]<=hi and
        isinstance(inv[k]["sha256"],str) and re.fullmatch(r"[0-9a-f]{64}",inv[k]["sha256"])
        for k,lo,hi in (("archive-id",32,32),("archive.sqlite",1,1048576)))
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
    if d.get("result")!="PASS" or d.get("stage")!="complete" or d.get("cleanup") is not False or not exact_int(d,"key_status",0) or not exact_int(d,"native_status",0):return False
    if mode==MODES[0]:
        return d.get("created") is True and (d.get("read_only") is False or exact_int(d,"read_only",0)) and exact_int(d,"key_readback_status",0) and "wrong_key_status" not in d
    return d.get("created") is False and (d.get("read_only") is True or exact_int(d,"read_only",1)) and exact_int(d,"wrong_key_status",-4) and "key_readback_status" not in d
def report_hash(name):
    path=q(docs+"/"+name)
    raw=read(f"test ! -L {path} && test -f {path} && cat {path}",15)
    require(0<len(raw)<=32768,"prior report unavailable")
    return sha(raw)
historical={name:digest for name,digest in install["PRIOR"].items() if name.endswith(".plist") and name!="zfl-preview-report.plist"}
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
# Reconcile only the operator-observed terminal create report, not any
# arbitrary prior run. The native operation is NOT invoked again.
if a.reconcile_create:
    mode=MODES[0]
    pid=9905
    nonce="97b41eb7433dc7f9c1c5cbb60758e138"
    started=1796292508.3129668
    detail=prior[mode]
    require(prior[MODES[1]] is None,"resume report already exists")
    for m in MODES:
        f=a.staged/("accepted-"+m+".json")
        require(not f.exists() and not f.is_symlink(),"acceptance already exists; no replay")
    require(before.get("active") is False and before.get("started_at")==started and before.get("launch_pid")==pid,"observed creation aggregate mismatch")
    running=snapshot("ZapFastPreview")
    require(passed(detail,mode) and lifecycle_ok(before,detail,mode,nonce,started,8519,running),"observed creation contract mismatch")
    require(normal_fixture(inv),"retained identity lab invalid")
    hashes=(report_hash("zfl-"+mode+".plist"),report_hash("zfl-preview-report.plist"))
    def stable_create():
        empty_session()
        u["absent"](request)
        preserve_history()
        require(fixture_inventory()==inv and phase_report(mode)==detail and phase_report(MODES[1]) is None and report(docs+"/zfl-preview-report.plist")==before,"creation state changed")
        require(hashes==(report_hash("zfl-"+mode+".plist"),report_hash("zfl-preview-report.plist")),"creation report bytes changed")
    stable_create()
    require(snapshot("ZapFastPreview")==running,"process inventory changed; no signal")
    if running:
        require(len(running)==1 and running[0]["pid"]==pid,"unexpected process; no signal")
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
    stable_create()
    evidence=dict(schema=1,candidate=manifest,mode=mode,nonce=nonce,pid=pid,
        report_sha256=hashes[0],aggregate_sha256=hashes[1],stopped=True,fixture=inv)
    u["private_write"](a.staged/("accepted-"+mode+".json"),(json.dumps(evidence,indent=2)+"\n").encode())
    print("PASS: reconciled exact PID9905 creation; verified stopped; synthetic archive retained; no relaunch or screen action",flush=True)
    print("Read-only lab inventory:",json.dumps({k:x["bytes"] for k,x in inv.items()}),flush=True)
    sys.exit(0)
index=MODES.index(a.diagnostic)
require(all(prior[m] is None for m in MODES[index:]),"current or future report already exists; no replay")
require(all(passed(prior[m],m) for m in MODES[:index]),"earlier scenario not qualified")
def evidence_path(m):
    return a.staged/("accepted-"+m+".json")
previous_evidence={}
for m in MODES[:index]:
    ev=json.loads(u["local_file"](evidence_path(m),32768))
    require(ev.get("schema")==1 and ev.get("mode")==m and ev.get("candidate")==manifest and ev.get("stopped") is True and ev.get("report_sha256")==report_hash("zfl-"+m+".plist") and ev.get("pid")==prior[m].get("launch_pid") and ev.get("nonce")==prior[m].get("request_nonce"),"prior phase acceptance evidence mismatch")
    previous_evidence[m]=ev
for m in MODES[index:]:
    require(not evidence_path(m).exists() and not evidence_path(m).is_symlink(),"unexpected local evidence; no replay")
if index==0:
    require(inv is None,"new identity lab must be absent")
    require(report_hash("zfl-preview-report.plist")==install["PRIOR"]["zfl-preview-report.plist"],"initial CI35 checkpoint mismatch")
else:
    ev=previous_evidence[MODES[0]]
    require(normal_fixture(inv) and inv==ev.get("fixture"),"retained synthetic archive differs from accepted creation")
    require(correlated(prior[MODES[0]],before,MODES[0]) and report_hash("zfl-preview-report.plist")==ev["aggregate_sha256"],"prior phase not correlated to stopped aggregate")
print("Read-only lab inventory:",json.dumps(None if inv is None else {k:x["bytes"] for k,x in inv.items()}),flush=True)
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
        fields=("mode","result","stage","cleanup","created","read_only","key_status","key_readback_status","native_status","wrong_key_status")
        print("Launch PID:",latest["launch_pid"],"started_at:",latest["started_at"],"active:",latest.get("active"),flush=True)
        print(json.dumps({k:detail[k] for k in fields if k in detail},indent=2),flush=True)
        require(lifecycle_ok(latest,detail,a.diagnostic,nonce,started,before.get("launch_pid"),snapshot(app)),"terminal lifecycle evidence not qualified; reconcile read-only, no retry")
        require(passed(detail,a.diagnostic),"phase failed; preserve fixture, no automatic recovery")
        post=fixture_inventory()
        require(normal_fixture(post),"identity lab postcondition failed")
        if index==1:require(post==inv,"read-only resume changed synthetic identity or database")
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
print("PASS:",a.diagnostic,"correlated identity checkpoint, display teardown and verified stop; no physical display-state claim",flush=True)
if index==1:print("PASS: synthetic ID and SQLite byte-identical across resume; wrong key rejected",flush=True)
print("Local acceptance evidence:",evidence_path(a.diagnostic),flush=True)
