#!/usr/bin/env python3
"""CI89 offline negative qualification. Explicitly stop only verified offline Preview processes, preserve evidence and ledger. No account actions or reinstall."""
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
p.add_argument("--identity-suite",action="store_true",required=True)
p.add_argument("ssh_args",nargs=argparse.REMAINDER)
os.umask(0o077)
a=p.parse_args()
ssh=a.ssh_args[1:] if a.ssh_args and a.ssh_args[0]=="--" else a.ssh_args
if not ssh or not a.wake_passcode_free:p.error("explicit passcode-free wake and SSH arguments required")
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
require(art["id"]==15632404734,"unexpected launcher artifact")
archive=gh(f"actions/artifacts/{art['id']}/zip")
require(sha(archive)==art["digest"][7:],"archive checksum mismatch")
with zipfile.ZipFile(io.BytesIO(archive)) as z:
    require(0<z.getinfo("ZFLLaunch").file_size<=1024*1024,"launcher size invalid")
    b=z.read("ZFLLaunch")
    require(z.read("SHA256SUMS").decode().split()==[sha(b),"ZFLLaunch"],"launcher checksum mismatch")
    require(plistlib.loads(z.read("signed-entitlements.plist"))=={"com.apple.springboard.launchapplications":True},"unexpected entitlement evidence")
require(len(b)>=28 and struct.unpack_from("<4I",b)==(0xfeedface,12,9,2),"not ARMv7 executable")
require(sha(b)=="8b5e557fb21f8bc5fca62fcdfa66c54a51d7175e8ac5eec0a6c5706c2b7e95b1","launcher hash mismatch")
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

codec=runpy.run_path(str(Path(__file__).with_name("p7-ssh-status.py")))
v=runpy.run_path(str(Path(__file__).with_name("preview-install-p68.py")))
data=roots[bid][0]
docs=data+"/Documents"
startup=docs+"/zfl-preview-report.plist"
request=docs+"/zfl-ssh-qualification-request.plist"
response=docs+"/zfl-ssh-qualification-response.plist"
ledger=docs+"/zfl-ssh-qualification-ledger"
COUNTERS=("connected","submitted","inbound_text","inbound_media","server_ack","server_nack","receipt_events","uncertain_send","errors","clean_shutdown")
prior=Path(__file__).resolve().parent/"ci89-first-status"
first=json.loads(local(prior/"result.json",32768))
original=codec["load_private"](prior/"request.plist")
original_response=codec["load_private"](prior/"response.plist")
require(first["result"]=="PASS" and first["installed_sha256"]==EXPECTED and first["launch_pid"]==15342 and
        first["started_at"]==1796383520.018497 and first["request_consumed"] is True and first["nonce_claimed"] is True,"initial evidence differs")
codec["verify"](original,original_response,first["launch_pid"],first["started_at"],original_response["observed_at"])
previous_suite=Path(__file__).resolve().parent/"ci89-negative-suite"
prior_results=json.loads(local(previous_suite/"result.json",32768))
require([r["case"] for r in prior_results]==["replay-nonce","expired","disallowed-mode","positive-control"] and
        all(r["result"]=="PASS" and r["active"] is False for r in prior_results),"prior suite not qualified")
last=prior_results[-1]
require(last["launch_pid"]==17559 and last["started_at"]==1796384264.250651 and last["claims"]==2,"prior positive checkpoint differs")
positive=previous_suite/"positive-control"
last_req=codec["load_private"](positive/"request.plist")
last_res=codec["load_private"](positive/"response.plist")
codec["verify"](last_req,last_res,last["launch_pid"],last["started_at"],last_res["observed_at"])
require(last_req["nonce"]!=original["nonce"],"duplicate prior nonce")
file_suite=Path(__file__).resolve().parent/"ci89-file-suite"
file_results=json.loads(local(file_suite/"result.json",32768))
require([r["case"] for r in file_results]==["malformed-plist","extra-key","wrong-mode","oversized","positive-control"] and
        all(r["result"]=="PASS" and r["active"] is False for r in file_results),"file suite not qualified")
last_file=file_results[-1]
require(last_file["launch_pid"]==20744 and last_file["started_at"]==1796384886.666836 and last_file["claims"]==3,"file positive checkpoint differs")
file_req=codec["load_private"](file_suite/"positive-control"/"request.plist")
file_res=codec["load_private"](file_suite/"positive-control"/"response.plist")
codec["verify"](file_req,file_res,last_file["launch_pid"],last_file["started_at"],file_res["observed_at"])
require(len({original["nonce"],last_req["nonce"],file_req["nonce"]})==3,"prior nonce set differs")
prefix="before-ci89-"
saved={x.name.removeprefix(prefix):sha(local(x,32768)) for x in stage.glob(prefix+"zfl-*.plist")}
require(len(saved)==15 and "zfl-preview-report.plist" in saved,"backup set differs")
post=json.loads(local(stage/"post-install-ci89.json",32768))
require(post["reports"]==saved and post["data_container"]==data and post["bundle"]==binary.rsplit("/",1)[0],"installation checkpoint differs")
def absent(path):
    require(read(f"test ! -e {q(path)} && test ! -L {q(path)} && echo ABSENT",15).strip()==b"ABSENT","unexpected file: "+path.rsplit("/",1)[-1])
def rawfile(path,limit=32768):
    raw=read(f"test ! -L {q(path)} && test -f {q(path)} && cat {q(path)}",15)
    require(0<len(raw)<=limit,"invalid file size")
    return raw
def metadata(path,mode,owner="mobile",links=1):
    row=read("LC_ALL=C ls -ld "+q(path),15).decode().split()
    require(len(row)>=4 and row[0][:10]==mode and row[2]==owner,"unsafe owner or mode")
    if mode.startswith("-"):require(row[1]==str(links),"unexpected link count")
def claims(expected):
    metadata(ledger,"drwx------")
    require(set(read("LC_ALL=C ls -A "+q(ledger),15).decode().splitlines())==expected,"ledger differs")
    for n in expected:
        path=ledger+"/"+n
        metadata(path,"-rw-------")
        require(read(f"test ! -L {q(path)} && test -f {q(path)} && test ! -s {q(path)} && echo EMPTY",15).strip()==b"EMPTY","invalid claim")
def reports(expect_response,expect_request=False):
    names=read("LC_ALL=C ls -A "+q(docs),15).decode().splitlines()
    actual={x for x in names if re.fullmatch(r"zfl-[A-Za-z0-9-]+[.]plist",x)}
    require(actual==set(saved)|({"zfl-ssh-qualification-response.plist"} if expect_response else set())|({"zfl-ssh-qualification-request.plist"} if expect_request else set()),"report names differ")
    require(not any(x.startswith((".zfl-ssh-response-",".zfl-ssh-request-")) for x in names),"stale qualification temporary file")
    for n,h in saved.items():
        if n!="zfl-preview-report.plist":require(sha(rawfile(docs+"/"+n))==h,"historical report differs")
def session():
    require(v["inventory"]()==(binary.rsplit("/",1)[0],data),"container changed")
    v["empty_session"](data);v["no_request"](data)
def processes():
    rows=read("ps ax -o pid,user,stat,comm",15).decode().splitlines()
    rows=[r.strip().split(None,3) for r in rows]
    rows=[r for r in rows if len(r)==4 and r[0].isdigit()]
    require(bool(rows),"process inventory unavailable")
    return [r for r in rows if r[3].rsplit("/",1)[-1]=="ZapFastPreview"]
def observation():
    d=plistlib.loads(rawfile(startup))
    require(type(d.get("launch_pid")) is int and d["launch_pid"]>0 and
            type(d.get("started_at")) in (int,float) and d.get("presentation_contract")==1 and
            d.get("lifecycle_contract") is True and type(d.get("active")) is bool and
            all(type(d.get(k)) is int and d[k]==0 for k in COUNTERS),"offline contract differs")
    return d
def identity(d):
    rows=processes()
    require(len(rows)==1 and rows[0][0]==str(d["launch_pid"]) and rows[0][1]=="mobile" and
            rows[0][3] in (binary,binary.removeprefix("/private")),"process identity differs")
    return rows[0]
def stop(d):
    session();absent(request)
    require(observation()==d and d["active"] is False,"offline checkpoint changed")
    row=identity(d);require(row[2].startswith("S"),"unexpected process state")
    pid=d["launch_pid"]
    sp=q(data+"/Library/Application Support/ZapFastSession")
    remote(f"""set -efu
test ! -L {sp} && test -d {sp}
entries=$(ls -A {sp})
test -z "$entries"
test ! -e {q(request)} && test ! -L {q(request)}
row=$(ps -p {pid} -o pid,user,stat,comm)
set -- $row
test "$#" -eq 8
shift 4
test "$1" = {pid}
test "$2" = mobile
case "$3" in S*) ;; *) exit 41;; esac
case "$4" in {q(binary)}|{q(binary.removeprefix("/private"))}) ;; *) exit 42;; esac
kill -TERM {pid}
""",timeout=15,check=True)
    for _ in range(10):
        if not processes():break
        time.sleep(1)
    require(not processes() and observation()==d,"offline stop not confirmed")
    session()
def save(path,raw):
    with path.open("xb") as f:f.write(raw);f.flush();os.fsync(f.fileno())
def publish(req,case,name):
    raw=plistlib.dumps(req,fmt=plistlib.FMT_XML)
    require(0<len(raw)<=4096,"invalid fixture bytes")
    save(case/"request.plist",raw)
    target=docs+"/.zfl-identity-fixture-"+req["nonce"]
    absent(target);absent(request)
    cmd=f"umask 077; set -C; cat > {q(target)} && chmod 0600 {q(target)}"
    remote("cd /; su mobile -c "+q(cmd),input=raw,timeout=15,check=True)
    metadata(target,"-rw-------")
    require(rawfile(target,4096)==raw,"fixture transfer differs")
    if name=="symlink":
        remote("cd /; su mobile -c "+q("ln -s "+q(target)+" "+q(request)),timeout=15,check=True)
    elif name=="hardlink":
        remote("cd /; su mobile -c "+q("ln "+q(target)+" "+q(request)),timeout=15,check=True)
    elif name=="wrong-owner":
        remote(f"chown root {q(target)} && ln {q(target)} {q(request)} && rm {q(target)}",timeout=15,check=True)
    else:
        remote("cd /; su mobile -c "+q(f"ln {q(target)} {q(request)} && rm {q(target)}"),timeout=15,check=True)
    return raw,target
def fixture_state(name,raw,target):
    if name=="symlink":
        require(read("test -L "+q(request)+" && readlink "+q(request),15).decode().strip()==target,"symlink fixture changed")
        metadata(target,"-rw-------")
        require(rawfile(target,4096)==raw,"symlink target changed")
    elif name=="hardlink":
        metadata(target,"-rw-------",links=2);metadata(request,"-rw-------",links=2)
        require(rawfile(target,4096)==raw and rawfile(request,4096)==raw,"hardlink fixture changed")
        a=read("LC_ALL=C ls -id "+q(target),15).split()[0]
        b=read("LC_ALL=C ls -id "+q(request),15).split()[0]
        require(a==b,"hardlink inode differs")
    elif name=="wrong-owner":
        absent(target);metadata(request,"-rw-------",owner="root")
        require(rawfile(request,4096)==raw,"root fixture changed")
    else:
        absent(target);absent(request)
def fresh(previous,issued):
    end=time.monotonic()+35
    while time.monotonic()<end:
        d=observation()
        if (d["launch_pid"],d["started_at"])!=(previous["launch_pid"],previous["started_at"]) and d["started_at"]>=issued and d["active"]:
            identity(d)
            return d
        time.sleep(1)
    raise RuntimeError("fresh foreground report absent")
def background(d):
    end=time.monotonic()+15
    while time.monotonic()<end:
        final=observation()
        require((final["launch_pid"],final["started_at"])==(d["launch_pid"],d["started_at"]),"launch changed")
        if final["active"] is False:
            identity(final);return final
        time.sleep(1)
    raise RuntimeError("background not confirmed")
expected={original["nonce"],last_req["nonce"],file_req["nonce"]}
session();absent(request);claims(expected);reports(True)
d=observation()
require(d["launch_pid"]==last_file["launch_pid"] and d["started_at"]==last_file["started_at"] and not d["active"],"initial offline process differs")
identity(d);metadata(response,"-rw-------")
initial_raw=rawfile(response,4096)
require(plistlib.loads(initial_raw)==file_res,"initial response differs")
read("command -v readlink && command -v ln && command -v chown",15)
require(not any(x.startswith(".zfl-identity-fixture-") for x in read("LC_ALL=C ls -A "+q(docs),15).decode().splitlines()),"stale identity fixture")
sleep_display,sleep_binary=prepare_teardown()
evidence=Path(__file__).resolve().parent/"ci89-identity-suite"
evidence.mkdir(mode=0o700)
save(evidence/"first-response-original.plist",initial_raw)
save(evidence/"first-startup.plist",rawfile(startup))
stop(d)
require(rawfile(response,4096)==initial_raw,"response changed before removal")
remote("cd /; su mobile -c "+q("rm "+q(response)),timeout=15,check=True)
absent(response);claims(expected);reports(False)
root="/private/var/tmp/zfl-launch-"+secrets.token_hex(12)
exe=root+"/ZFLLaunch"
remote(f"umask 077; mkdir {q(root)} && chmod 0711 {q(root)}",timeout=15,check=True)
results=[]
try:
    remote(f"umask 077; cat > {q(exe)} && chmod 0555 {q(exe)}",input=b,timeout=30,check=True)
    require(sha(read("cat "+q(exe),30))==sha(b),"launcher transfer differs")
    for name in ("symlink","hardlink","wrong-owner","positive-control"):
        case=evidence/name;case.mkdir(mode=0o700)
        session();require(not processes(),"unexpected running process")
        absent(request);absent(response);claims(expected)
        previous=observation()
        attempted=False
        try:
            attempted=True
            remote("uiopen "+q("prefs:"),timeout=20,check=True)
            time.sleep(2)
            require(not processes(),"unexpected launch before request")
            session()
            issued=int(read("date +%s",15).strip())
            req=codec["new_request"](issued)
            retained=name!="positive-control"
            fixture,target=publish(req,case,name)
            def request_state():
                fixture_state(name,fixture,target)
            result=remote("cd /; su mobile -c "+q(q(exe)+" preview"),timeout=30,capture_output=True)
            require(result.returncode==0 and b"ZFL LAUNCH REQUEST preview RESULT 0" in result.stdout,"SpringBoard launch failed")
            d=fresh(previous,issued)
            # Five-second app window has ended; prove same foreground launch
            # and consumed valid-file request, not merely missing response.
            time.sleep(7)
            latest=observation()
            require(latest["active"] and (latest["launch_pid"],latest["started_at"])==(d["launch_pid"],d["started_at"]),"foreground changed during test")
            identity(latest);request_state();session()
            if name=="positive-control":
                metadata(response,"-rw-------")
                raw=rawfile(response,4096)
                checked=codec["verify"](req,plistlib.loads(raw),latest["launch_pid"],latest["started_at"],int(read("date +%s",15).strip()))
                save(case/"response.plist",raw)
                expected.add(req["nonce"])
            else:
                absent(response)
            claims(expected);reports(name=="positive-control",retained)
            save(case/"foreground.plist",rawfile(startup))
        finally:
            if attempted:sleep_display(sleep_binary)
        final=background(latest)
        session();request_state();claims(expected);reports(name=="positive-control",retained)
        if name!="positive-control":absent(response)
        else:require(rawfile(response,4096)==raw,"positive response changed")
        save(case/"background.plist",rawfile(startup))
        if retained:
            # Remove only the exact synthetic file after checking bytes, mode,
            # owner, link count and confirmed background; no automatic cleanup
            # on failure. No account data or ledger entries are removed.
            request_state()
            if name=="wrong-owner":
                remote("rm "+q(request),timeout=15,check=True)
            else:
                remote("cd /; su mobile -c "+q("rm "+q(request)+" && rm "+q(target)),timeout=15,check=True)
            absent(request);absent(target);reports(False)
        record=dict(case=name,result="PASS",launch_pid=final["launch_pid"],started_at=final["started_at"],
                    request_consumed=not retained,fixture_removed_by_host=retained,response_present=name=="positive-control",claims=len(expected),active=False)
        save(case/"result.json",(json.dumps(record,indent=2)+"\n").encode())
        results.append(record);print(json.dumps(record),flush=True)
        if name!="positive-control":stop(final)
finally:
    remote(f"rm -f {q(exe)}; rmdir {q(root)}",timeout=15,check=True)
save(evidence/"result.json",(json.dumps(results,indent=2)+"\n").encode())
print("PASS: three file-identity negative cases and fresh positive control; ledger preserved; no account actions")
