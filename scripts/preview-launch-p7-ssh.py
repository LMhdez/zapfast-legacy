#!/usr/bin/env python3
"""Launch only the verified CI 89 Preview through SpringBoard.
No reinstall, account action, injected code or daemon. Optional explicit
passcode-free wake via the previously qualified uiopen prefs: path. Sleep display
with the qualified helper after an attempted launch. Verify exact
temporary launcher and remove it after use. Negative results are not PASS.
"""
import argparse, base64, hashlib, sys, io, json, plistlib, re, secrets, shlex, struct, subprocess, tarfile, time, zipfile, runpy, os, stat
from pathlib import Path

REPO="LMhdez/zapfast-legacy"
RUN=46932577680
HEAD="aefb80315b59fa7cd3b61e3bbc5d66c3613231d4"
APPS=(
    ("preview","ZapFastPreview","com.lmhdez.zapfast-legacy.preview","zfl-preview-report.plist"),
)
p=argparse.ArgumentParser()
p.add_argument("--wake-passcode-free",action="store_true",help="operator confirms this iPad still has no passcode; use previously qualified uiopen prefs: before launch")
p.add_argument("ssh_args",nargs=argparse.REMAINDER)
os.umask(0o077)
a=p.parse_args()
ssh=a.ssh_args[1:] if a.ssh_args and a.ssh_args[0]=="--" else a.ssh_args
if not ssh:p.error("provide SSH arguments after --")
q=shlex.quote
def require(ok,msg):
    if not ok:raise RuntimeError(msg)
def sha(b):return hashlib.sha256(b).hexdigest()
def gh(path):return subprocess.check_output(["gh","api",f"repos/{REPO}/{path}"],timeout=90)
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
require(len(arts)==1,"expected one launcher artifact")
art=arts[0]
require(0<art["size_in_bytes"]<=4*1024*1024 and re.fullmatch(r"sha256:[0-9a-f]{64}",art["digest"]),"invalid artifact metadata")
archive=gh(f"actions/artifacts/{art['id']}/zip")
require(sha(archive)==art["digest"][7:],"archive checksum mismatch")
with zipfile.ZipFile(io.BytesIO(archive)) as z:
    require(0<z.getinfo("ZFLLaunch").file_size<=1024*1024,"launcher size invalid")
    b=z.read("ZFLLaunch")
    require(z.read("SHA256SUMS").decode().split()==[sha(b),"ZFLLaunch"],"launcher checksum mismatch")
    require(plistlib.loads(z.read("signed-entitlements.plist"))=={"com.apple.springboard.launchapplications":True},"unexpected entitlement evidence")
require(len(b)>=28 and struct.unpack_from("<4I",b)==(0xfeedface,12,9,2),"not ARMv7 executable")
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
# Verify the actual installed executable, not just the installation report.
EXPECTED="0089633cfcf723e856d584ea459437ce41edce1ec99a7ad8abcb80a3e8157de5"
bid=APPS[0][2]
binary="/"+bundles[bid][0].rsplit("/",1)[0]+"/ZapFastPreview"
installed=read("cat "+q(binary),120)
require(sha(installed)==EXPECTED,"installed Preview hash mismatch")
package=runpy.run_path(str(Path(__file__).with_name("preview-recovery-package.py")))
package["check_macho"](installed)
require(package["signed_entitlements"](installed)==package["ENTITLEMENTS"],"installed entitlement mismatch")
require(all(x in installed for x in (b"ZFL_SSH_QUALIFICATION_STATUS_V1",b"zfl-ssh-qualification-request.plist",b"zfl-ssh-qualification-response.plist",b"zfl-ssh-qualification-ledger")),"qualification markers missing")
info=plistlib.loads(read("cat "+q(binary.rsplit("/",1)[0]+"/Info.plist"),15))
require(info.get("ZFLSSHQualification") is True,"qualification flag missing")
del installed
require(roots[bid][0]=="/private/var/mobile/Containers/Data/Application/EE093BBB-A1C8-4F48-B326-AEAC46115E72","reconciled container changed")
stage=Path(__file__).resolve().parent/"ci89-stage-45on2vbs"
def local(path,limit):
    st=path.lstat()
    require(stat.S_ISREG(st.st_mode) and st.st_uid==os.getuid() and st.st_mode&0o077==0 and 0<st.st_size<=limit,"unsafe local evidence")
    return path.read_bytes()
require(sha(local(stage/"rollback-ci81.ipa",package["LIMIT"]))=="3aa9ae567f1cd73148c77cd8c52ea0e67d1f48cc64ca9de24d41406ee732b88d","rollback differs")
del package
def report_hashes():
    docs=roots[bid][0]+"/Documents"
    rows={}
    for name in read("LC_ALL=C ls -A "+q(docs),15).decode().splitlines():
        if not re.fullmatch(r"zfl-[A-Za-z0-9-]+[.]plist",name):continue
        path=q(docs+"/"+name)
        raw=read(f"test ! -L {path} && test -f {path} && cat {path}",15)
        require(0<len(raw)<=32768,"unsafe report")
        rows[name]=sha(raw)
    return rows
def backup_hashes(stage):
    prefix="before-ci89-"
    return {x.name.removeprefix(prefix):sha(local(x,32768)) for x in stage.glob(prefix+"zfl-*.plist")}
saved=backup_hashes(stage)
require(len(saved)==15,"expected 15 CI89 report backups, found "+str(len(saved)))
require(report_hashes()==saved,"reconciled report hashes differ")
pre=json.loads(local(stage/"pre-install-ci89.json",32768))
post=json.loads(local(stage/"post-install-ci89.json",32768))
require(pre["reports"]==post["reports"]==saved and post["data_container"]==roots[bid][0] and post["bundle"]==binary.rsplit("/",1)[0] and post["running"] is False,"persisted installation checkpoint differs")
codec=runpy.run_path(str(Path(__file__).with_name("p7-ssh-status.py")))
docs=roots[bid][0]+"/Documents"
reqpath=docs+"/zfl-ssh-qualification-request.plist"
respath=docs+"/zfl-ssh-qualification-response.plist"
ledger=docs+"/zfl-ssh-qualification-ledger"
def absent(path):
    require(read(f"test ! -e {q(path)} && test ! -L {q(path)} && echo ABSENT",15).strip()==b"ABSENT","unexpected existing qualification file")
for name in (reqpath,respath,ledger):absent(name)
require(not any(x.startswith(".zfl-ssh-response-") or x.startswith(".zfl-ssh-request-") for x in read("LC_ALL=C ls -A "+q(docs),15).decode().splitlines()),"stale temporary file")
evidence=Path(__file__).resolve().parent/"ci89-first-status"
evidence.mkdir(mode=0o700)
print("PASS: reconciled CI89, 15 prior reports and exact rollback",flush=True)
def report(path):
    raw=read(f"if test -L {q(path)}; then exit 31; elif test -f {q(path)}; then cat {q(path)}; fi",15)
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
request=q(roots[APPS[0][2]][0]+"/Documents/zfl-qualification-request.plist")
require(read(f"test ! -e {request} && test ! -L {request} && echo ABSENT",15).strip()==b"ABSENT","pending diagnostic request")
require(snapshot("ZapFastPreview")==[],"Preview already running or process inventory unavailable")
if a.wake_passcode_free:
    read("command -v uiopen",15)
sleep_display,sleep_binary=prepare_teardown()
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
        # No process kill, no activation of a potentially existing live session.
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
        require(report_hashes()==saved,"historical reports changed before request")
        for name in (reqpath,respath,ledger):absent(name)
        req=codec["new_request"](int(read("date +%s",15).strip()))
        codec["save_private"](evidence/"request.plist",req)
        raw=(evidence/"request.plist").read_bytes()
        tmp=docs+"/.zfl-ssh-request-"+req["nonce"]
        absent(tmp)
        # Exclusive publication as mobile, same directory, no overwrite.
        command=f"umask 077; set -C; cat > {q(tmp)} && chmod 0600 {q(tmp)} && ln {q(tmp)} {q(reqpath)} && rm {q(tmp)}"
        remote("su mobile -c "+q(command),input=raw,timeout=15,check=True)
        require(read("cat "+q(reqpath),15)==raw,"request transfer differs")
        started=int(read("date +%s",15).strip())
        print(f"=== {app}: SpringBoard bundle-ID request as mobile ===",flush=True)
        attempted=True
        result=remote("su mobile -c "+q(q(exe)+" "+mode),timeout=30,capture_output=True)
        lines=result.stdout.decode(errors="replace").splitlines()
        for line in lines:
            if re.fullmatch(r"ZFL LAUNCH REQUEST (lab|preview) RESULT -?\d+|ZFL LAUNCH (FRAMEWORK|SYMBOL) UNAVAILABLE",line):print(line,flush=True)
        print("Launcher exit:",result.returncode,flush=True)
        if result.returncode:
            print("Process snapshot:",json.dumps(snapshot(app)),flush=True)
            results.append(False)
            continue
        end=time.monotonic()+100
        passed=False
        latest=None
        while time.monotonic()<end:
            d=report(path)
            if d and type(d.get("started_at")) in (int,float) and d["started_at"]>=started-1 and \
                type(d.get("launch_pid")) is int and d["launch_pid"]>0 and \
                (not before or (d["launch_pid"],d["started_at"])!=(before.get("launch_pid"),before.get("started_at"))):
                latest=d
                if mode=="lab":
                    if d.get("result")=="FAIL":break
                    if d.get("result")=="PASS":
                        passed=d.get("abi_version")==1 and all(d.get(k) is True for k in ("engine_ready","cancellation","main_run_loop","engine_cleanup","mock_backend_roundtrip")) and type(d.get("finished_at")) in (int,float) and d["finished_at"]>=d["started_at"]
                        break
                elif d.get("active") is True:
                    # C logical && returns int, so NSNumber boxing on
                    # this build legitimately serializes the contract as 1.
                    contract=d.get("presentation_contract")
                    passed=(contract is True or (type(contract) is int and contract==1)) and d.get("lifecycle_contract") in (True,1) and all(type(d.get(k)) is int and d[k]==0 for k in ("connected","submitted","inbound_text","inbound_media","server_ack","server_nack","receipt_events","errors"))
                    if passed:
                        response=report(respath)
                        if response is not None:
                            # Correlate with fresh process and device time while still foreground.
                            verified=codec["verify"](req,response,d["launch_pid"],d["started_at"],int(read("date +%s",15).strip()))
                            codec["save_private"](evidence/"response.plist",response)
                            print("SSH status:",json.dumps(verified,indent=2),flush=True)
                            break
                        passed=False
                    else:break
            time.sleep(1)
        processes=snapshot(app)
        if passed:
            passed=bool(processes and len(processes)==1 and processes[0]["pid"]==latest["launch_pid"])
            rows=read(f"ps -p {latest['launch_pid']} -o pid,user,stat,comm",15).decode().splitlines()
            matches=[r.split(None,3) for r in rows if r.strip().split()[0:1]==[str(latest["launch_pid"])]]
            require(len(matches)==1 and len(matches[0])==4 and matches[0][1]=="mobile" and matches[0][3] in (binary,binary.removeprefix("/private")),"response process identity differs")
            absent(reqpath)
            marker=ledger+"/"+req["nonce"]
            require(read(f"test ! -L {q(ledger)} && test -d {q(ledger)} && test ! -L {q(marker)} && test -f {q(marker)} && test ! -s {q(marker)} && echo CLAIMED",15).strip()==b"CLAIMED","nonce claim absent")
            require(read("LC_ALL=C ls -A "+q(ledger),15).decode().splitlines()==[req["nonce"]],"unexpected ledger entries")
        print("Process snapshot:",json.dumps(processes),flush=True)
        if latest:
            keys=("launch_pid","started_at","finished_at","startup_rss_bytes","engine_ready_rss_bytes","final_rss_bytes","presentation_contract","lifecycle_contract","foreground_rss_bytes","active","connected","submitted","errors")
            print(json.dumps({k:latest[k] for k in keys if k in latest and type(latest[k]) in (bool,int,float)},indent=2),flush=True)
            if latest.get("result") in ("PASS","FAIL","RUNNING"):print("Lab report:",latest["result"])
        else:print("Fresh report: ABSENT")
        if passed: empty_session()
        print(("PASS: " if passed else "UNQUALIFIED: ")+app,flush=True)
        results.append(passed)
        if mode=="lab" and latest and latest.get("result")=="RUNNING":
            print("Lab still running; not backgrounding it to launch Preview.",flush=True)
            break
finally:
    original=sys.exc_info()[0] is not None
    failures=[]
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
require(results==[True],"CI 89 Preview launch not qualified; no automatic retry or bypass")
end=time.monotonic()+15
while time.monotonic()<end:
    final=report(path)
    if final and final.get("launch_pid")==latest["launch_pid"] and final.get("active") is False:break
    time.sleep(1)
else:raise RuntimeError("background lifecycle report not confirmed")
require(final.get("lifecycle_contract") in (True,1) and final.get("presentation_contract") in (True,1),"final contract differs")
require(all(type(final.get(k)) is int and final[k]==0 for k in ("connected","submitted","inbound_text","inbound_media","server_ack","server_nack","receipt_events","errors")),"unexpected activity")
empty_session()
require(read(f"test ! -e {request} && test ! -L {request} && echo ABSENT",15).strip()==b"ABSENT","pending diagnostic request")
after=report_hashes()
require(set(after)==set(saved)|{"zfl-ssh-qualification-response.plist"} and all(after[k]==saved[k] for k in saved if k!="zfl-preview-report.plist"),"historical reports changed")
absent(reqpath)
require(report(respath)==codec["load_private"](evidence/"response.plist"),"response changed after background")
with (evidence/"result.json").open("x") as f:
    json.dump(dict(schema=1,installed_sha256=EXPECTED,result="PASS",status_only=True,launch_pid=final["launch_pid"],started_at=final["started_at"],historical_reports_preserved=14,request_consumed=True,nonce_claimed=True,display_blank_event=True),f,indent=2)
    f.write("\n");f.flush();os.fsync(f.fileno())
print("Final offline metrics:",json.dumps({k:final[k] for k in ("launch_pid","started_at","active","lifecycle_contract","startup_rss_bytes","foreground_rss_bytes","background_rss_bytes","foreground_events","background_events") if k in final},indent=2))
print("PASS: CI89 first status request, fresh PID, consumed request and nonce claim, offline lifecycle and display teardown; 14 historical reports unchanged. Live acceptance separate.")
