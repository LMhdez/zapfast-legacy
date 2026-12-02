#!/usr/bin/env python3
"""Launch only the two already installed test apps through SpringBoard.
No reinstall, unlock, account action, injected code or daemon. Sleep display
with the qualified helper after an attempted launch. Verify exact
temporary launcher and remove it after use. Negative results are not PASS.
"""
import argparse, base64, hashlib, sys, io, json, plistlib, re, secrets, shlex, struct, subprocess, tarfile, time, zipfile

REPO="LMhdez/zapfast-legacy"
RUN=46932577680
HEAD="aefb80315b59fa7cd3b61e3bbc5d66c3613231d4"
APPS=(
    ("lab","ZapFastLab","com.lmhdez.zapfast-legacy.lab","zfl-offline-report.plist"),
    ("preview","ZapFastPreview","com.lmhdez.zapfast-legacy.preview","zfl-preview-report.plist"),
)
p=argparse.ArgumentParser()
p.add_argument("ssh_args",nargs=argparse.REMAINDER)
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
# This does not re-download the already verified 31 MB app executables.
# It assumes the installed apps have not changed since the prior checkpoint.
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

# Refuse before any foreground action if Preview has a session.
session=roots[APPS[1][2]][0]+"/Library/Application Support/ZapFastSession/zfl-session.sqlite"
require(read(f"if test -e {q(session)} || test -L {q(session)}; then echo EXISTS; else echo ABSENT; fi").strip()==b"ABSENT","existing Preview session; refusing foreground test")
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
        if snapshot(app):
            print(f"{app}: already running; not relaunching.",flush=True)
            results.append(False)
            continue
        if mode=="preview":
            session=roots[bid][0]+"/Library/Application Support/ZapFastSession/zfl-session.sqlite"
            require(read(f"if test -e {q(session)} || test -L {q(session)}; then echo EXISTS; else echo ABSENT; fi").strip()==b"ABSENT","existing Preview session; refusing launch")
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
                    passed=d.get("presentation_contract") is True and all(d.get(k)==0 for k in ("connected","submitted","inbound_text","inbound_media"))
                    break
            time.sleep(2)
        processes=snapshot(app)
        if passed:
            passed=bool(processes and any(x["pid"]==latest["launch_pid"] for x in processes))
        print("Process snapshot:",json.dumps(processes),flush=True)
        if latest:
            keys=("launch_pid","started_at","finished_at","startup_rss_bytes","engine_ready_rss_bytes","final_rss_bytes","presentation_contract","active","connected","submitted")
            print(json.dumps({k:latest[k] for k in keys if k in latest and type(latest[k]) in (bool,int,float)},indent=2),flush=True)
            if latest.get("result") in ("PASS","FAIL","RUNNING"):print("Lab report:",latest["result"])
        else:print("Fresh report: ABSENT")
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
require(results==[True,True],"one or more launch/UI diagnostics not qualified; no automatic retry or bypass")
print("PASS: both app launches and offline diagnostics; visual/live acceptance still separate.")
