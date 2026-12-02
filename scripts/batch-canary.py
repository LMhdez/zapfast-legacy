#!/usr/bin/env python3
"""Verify the exact consolidated build; optionally install both independent apps.
No account operation, replacement of another build, or app-data export.
Explicit --headless requests offline launches and qualified display teardown.
"""
import argparse
import base64
import sys
import hashlib
import io
import json
import plistlib
import re
import secrets
import shlex
import struct
import subprocess
import tarfile
import time
import zipfile

REPO="LMhdez/zapfast-legacy"
RUNS={46922049516:"47bfd0bad3cb50c69aa55b4507fb4e8a54ee27cd",
      46922955147:"fbac357b9f5421de1731e02fe4bf7786b09af427",
      46925013790:"8e0c189cd63e6b6a39fbebafd40b56195fa890fe"}
REMOTE_RUN=46925013790
SCHEMES={"ZapFastLab":"zfl-lab-offline-8f31","ZapFastPreview":"zfl-preview-offline-8f31"}
DONOR="336fe613098e4cba5f14de50a2d422b3ce1f8f5e"
LIMIT=128*1024*1024
APPS=(("ZapFastLab","com.lmhdez.zapfast-legacy.lab","UI-SHA256SUMS"),
      ("ZapFastPreview","com.lmhdez.zapfast-legacy.preview","PREVIEW-SHA256SUMS"))
p=argparse.ArgumentParser()
p.add_argument("--run",type=int,choices=tuple(RUNS),default=REMOTE_RUN)
g=p.add_mutually_exclusive_group()
g.add_argument("--install",action="store_true")
g.add_argument("--headless",action="store_true",help="verify/install exact test apps and request offline launch via registered URL schemes")
g.add_argument("--report",action="store_true",help="read only aggregate Lab and Preview reports")
p.add_argument("ssh_args",nargs=argparse.REMAINDER)
a=p.parse_args()
RUN=a.run
HEAD=RUNS[RUN]
ssh=a.ssh_args[1:] if a.ssh_args and a.ssh_args[0]=="--" else a.ssh_args
if bool(ssh)!=bool(a.install or a.report or a.headless): p.error("provide SSH options after -- only for install/report/headless")
if a.headless and RUN!=REMOTE_RUN: p.error("headless requires the exact launch-enabled build")

def require(ok,reason):
    if not ok: raise RuntimeError(reason)

def sha(b): return hashlib.sha256(b).hexdigest()
def gh(path): return subprocess.check_output(["gh","api",f"repos/{REPO}/{path}"],timeout=240)
def get(path): return json.loads(gh(path))
def remote(command,**kw): return subprocess.run(["ssh",*ssh,command],**kw)
def read_remote(command,timeout=60): return remote(command,capture_output=True,timeout=timeout,check=True).stdout
q=shlex.quote

def target():
    machine=read_remote("/usr/sbin/sysctl -n hw.machine 2>/dev/null || sysctl -n hw.machine",15).strip()
    osver=plistlib.loads(read_remote("cat /System/Library/CoreServices/SystemVersion.plist",15))
    require(re.fullmatch(rb"iPad2,[1-4]",machine) and osver["ProductVersion"]=="9.3.5","unexpected iPad/OS")

def plists(command):
    raw=read_remote(command)
    with tarfile.open(fileobj=io.BytesIO(raw),mode="r:") as t:
        for m in t:
            if m.isfile():
                require(0<m.size<=1024*1024,"oversized metadata")
                yield m.name,plistlib.loads(t.extractfile(m).read())

if a.report:
    target()
    roots={bid:[] for _,bid,_ in APPS}
    for name,d in plists("cd / && tar -cf - private/var/mobile/Containers/Data/Application/*/.com.apple.mobile_container_manager.metadata.plist"):
        bid=d.get("MCMMetadataIdentifier")
        if bid in roots:
            require(re.fullmatch(r"private/var/mobile/Containers/Data/Application/[0-9A-Fa-f-]+/\.com\.apple\.mobile_container_manager\.metadata\.plist",name),"unexpected data path")
            roots[bid].append("/"+name.rsplit("/",1)[0])
    def report_for(bid,filename):
        require(len(roots[bid])==1,"data container not uniquely identified")
        path=roots[bid][0]+"/Documents/"+filename
        # The report consists only of numeric counters and fixed status strings.
        raw=read_remote(f"test -f {q(path)} && test ! -L {q(path)} && cat {q(path)}",20)
        require(len(raw)<=32768,"oversized diagnostic report")
        return plistlib.loads(raw)
    report=report_for(APPS[0][1],"zfl-offline-report.plist")
    keys=("result","failure","abi_version","startup_rss_bytes","engine_ready_rss_bytes","final_rss_bytes",
          "engine_ready","cancellation","main_run_loop","engine_cleanup","mock_backend_roundtrip")
    print("=== OFFLINE LAB ===")
    print(json.dumps({k:report[k] for k in keys if k in report},indent=2))
    ok=report.get("result")=="PASS" and report.get("abi_version")==1 and all(report.get(k) is True for k in
            ("engine_ready","cancellation","main_run_loop","engine_cleanup","mock_backend_roundtrip"))
    if RUN in (46922955147,REMOTE_RUN):
        print("=== PREVIEW AGGREGATE (current application launch) ===")
        try:
            preview=report_for(APPS[1][1],"zfl-preview-report.plist")
        except subprocess.CalledProcessError:
            print("Preview report not available; launch Preview first.")
            preview={}
        keys=("presentation_contract","launch_pid","started_at","active","connected","submitted","inbound_text","inbound_media","server_ack",
              "server_nack","receipt_events","clean_shutdown","uncertain_send","errors")
        print(json.dumps({k:preview[k] for k in keys if k in preview and type(preview[k]) in (int,bool,float)},indent=2))
        ok=ok and preview.get("presentation_contract") is True
    require(ok,"offline Lab or local presentation qualification not complete")
    print("PASS: offline UIKit/engine diagnostics and requested local presentation contract; visual and live acceptance separate.")
    raise SystemExit(0)

run=get(f"actions/runs/{RUN}")
require(run["head_sha"]==HEAD and run["head_branch"]=="main" and run["path"]==".github/workflows/zapfast-p43.yml" and run["status"]=="completed" and run["conclusion"]=="success","CI not qualified")
jobs=get(f"actions/runs/{RUN}/jobs")["jobs"]
require(any(j["name"]=="rust-armv7" and j["conclusion"]=="success" for j in jobs),"build not qualified")
arts=[x for x in get(f"actions/runs/{RUN}/artifacts")["artifacts"] if x["name"]=="zapfast-p43-evidence" and not x["expired"]]
require(len(arts)==1,"missing unique evidence")
art=arts[0]
require(0<art["size_in_bytes"]<=LIMIT and re.fullmatch(r"sha256:[0-9a-f]{64}",art["digest"]),"artifact metadata invalid")
raw=gh(f"actions/artifacts/{art['id']}/zip")
require(sha(raw)==art["digest"][7:],"archive digest mismatch")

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

candidates=[]
with zipfile.ZipFile(io.BytesIO(raw)) as z:
    require(z.read("donor-commit.txt").decode().strip()==DONOR,"donor revision mismatch")
    for app,bid,checksums in APPS:
        filename=app+".ipa"
        require(0<z.getinfo(filename).file_size<=LIMIT,"invalid IPA size")
        ipa=z.read(filename)
        require(z.read(checksums).decode().split()==[sha(ipa),filename],"IPA digest mismatch")
        base=f"Payload/{app}.app/"
        with zipfile.ZipFile(io.BytesIO(ipa)) as iz:
            require(sorted(iz.namelist())==sorted([base+"Info.plist",base+app,base+"Ninegram-LICENSE.txt"]),"unexpected IPA contents")
            require(all(0<x.file_size<=LIMIT for x in iz.infolist()),"invalid IPA entry size")
            info=plistlib.loads(iz.read(base+"Info.plist"))
            require(info["CFBundleIdentifier"]==bid and info["CFBundleExecutable"]==app and info["CFBundleVersion"]=="1" and info["MinimumOSVersion"]=="9.3" and info["CFBundlePackageType"]=="APPL" and 2 in info["UIDeviceFamily"],"bundle identity/OS mismatch")
            if RUN==REMOTE_RUN:
                require(info.get("CFBundleURLTypes")==[{"CFBundleURLName":"com.lmhdez.zapfast-legacy.offline-launch","CFBundleURLSchemes":[SCHEMES[app]]}],"launch scheme mismatch")
            require(b"MIT License" in iz.read(base+"Ninegram-LICENSE.txt"),"donor license missing")
            require(iz.getinfo(base+app).external_attr>>16&0o111!=0,"missing executable mode")
            binary=iz.read(base+app)
        check_macho(binary)
        candidates.append((app,bid,ipa,sha(binary)))
        print(f"VERIFIED {app} run={RUN} artifact={art['id']} ipa_sha256={sha(ipa)} executable_sha256={sha(binary)} bytes={len(binary)}",flush=True)

if not (a.install or a.headless):
    print("Both candidates verified; no device change.")
    raise SystemExit(0)

target()
remote("command -v appinst",capture_output=True,timeout=15,check=True)
def inventory():
    found={bid:[] for _,bid,_,_ in candidates}
    for name,d in plists("cd / && tar -cf - private/var/containers/Bundle/Application/*/*.app/Info.plist Applications/*.app/Info.plist"):
        bid=d.get("CFBundleIdentifier")
        if bid in found: found[bid].append((name,d))
    return found

def verify_installed(app,bid,expected,items):
    require(len(items)==1,f"{app}: installed bundle not unique")
    name,d=items[0]
    require(d.get("CFBundleExecutable")==app and d.get("CFBundleVersion")=="1","installed metadata mismatch")
    if RUN==REMOTE_RUN:
        require(d.get("CFBundleURLTypes")==[{"CFBundleURLName":"com.lmhdez.zapfast-legacy.offline-launch","CFBundleURLSchemes":[SCHEMES[app]]}],"installed launch scheme mismatch")
    require(re.fullmatch(r"private/var/containers/Bundle/Application/[0-9A-Fa-f-]+/"+re.escape(app)+r"\.app/Info\.plist",name),"unexpected installed path")
    path="/"+name.rsplit("/",1)[0]+"/"+app
    require(sha(read_remote("cat "+q(path),90))==expected,f"{app}: different installed binary, refusing replacement")

# Validate both existing installations before changing anything.
found=inventory()
for app,bid,ipa,expected in candidates:
    if found[bid]: verify_installed(app,bid,expected,found[bid])

root="/private/var/tmp/zfl-batch-"+secrets.token_hex(12)
remote(f"umask 077; mkdir {q(root)}",timeout=15,check=True)
try:
    for app,bid,ipa,expected in candidates:
        items=inventory()[bid]
        if items:
            verify_installed(app,bid,expected,items)
            print(f"{app}: exact candidate already installed.",flush=True)
            continue
        path=root+"/"+app+".ipa"
        remote(f"umask 077; cat > {q(path)}",input=ipa,timeout=120,check=True)
        require(sha(read_remote("cat "+q(path),120))==sha(ipa),"device transfer mismatch")
        require(not inventory()[bid],"bundle appeared before install; refusing replacement")
        remote("appinst "+q(path),timeout=180,check=True)
        verify_installed(app,bid,expected,inventory()[bid])
        print(f"PASS: {app} installed and executable verified.",flush=True)
        remote("rm -f "+q(path),timeout=15,check=True)
    print("PASS: both independent apps installed. No login or message sent.",flush=True)
finally:
    remote("rm -f "+" ".join(q(root+"/"+app+".ipa") for app,_,_,_ in candidates)+"; rmdir "+q(root),timeout=15,check=False)


if a.headless:
    # Old UIKitTools uiopen accepts URLs even where bundle-ID launch support
    # is absent. Only exact registered, inert launch schemes are used.
    remote("command -v uiopen",capture_output=True,timeout=15,check=True)
    def data_root(bid):
        roots=[]
        for name,d in plists("cd / && tar -cf - private/var/mobile/Containers/Data/Application/*/.com.apple.mobile_container_manager.metadata.plist"):
            if d.get("MCMMetadataIdentifier")==bid:
                require(re.fullmatch(r"private/var/mobile/Containers/Data/Application/[0-9A-Fa-f-]+/\.com\.apple\.mobile_container_manager\.metadata\.plist",name),"unexpected data path")
                roots.append("/"+name.rsplit("/",1)[0])
        require(len(roots)==1,"data container not uniquely identified")
        return roots[0]
    def safe_report(path):
        # No symlink traversal to a report outside this exact app container.
        raw=read_remote(f"if test -L {q(path)}; then exit 31; elif test -f {q(path)}; then cat {q(path)}; fi",20)
        if not raw:return None
        require(len(raw)<=32768,"oversized diagnostic report")
        d=plistlib.loads(raw)
        require(isinstance(d,dict),"invalid diagnostics plist")
        return d
    # No account data read: only refuse a foreground test when session exists.
    session=data_root(APPS[1][1])+"/Library/Application Support/ZapFastSession/zfl-session.sqlite"
    require(read_remote(f"if test -e {q(session)} || test -L {q(session)}; then echo EXISTS; else echo ABSENT; fi",15).strip()==b"ABSENT",
            "existing Preview session; refusing foreground test")
    # Resolve and verify the exact physically qualified sleep binary BEFORE
    # any UI request. No network download is needed after a launch attempt.
    ref="ca695d027fc9208b4f8b0b497ac8fc584ce8d1a8"
    source=base64.b64decode(get(f"contents/scripts/display-sleep.py?ref={ref}")["content"])
    require(hashlib.sha1(b"blob "+str(len(source)).encode()+b"\0"+source).hexdigest()=="65bb02232ea66fbcaa62439eed7df17781e341f6",
            "sleep module mismatch")
    ns={"__name__":"zfl_sleep"}
    exec(compile(source,"display-sleep.py","exec"),ns)
    fixed=ns["SSH"][1:]
    require(ssh==fixed or ssh==fixed[:-3]+fixed[-1:],
            "display teardown is qualified only for the configured SSH target/options")
    sleep_binary=ns["prepare"]()
    attempted=False
    try:
        for app,bid,_,expected in candidates:
            verify_installed(app,bid,expected,inventory()[bid])
            lab=app=="ZapFastLab"
            filename="zfl-offline-report.plist" if lab else "zfl-preview-report.plist"
            path=data_root(bid)+"/Documents/"+filename
            before=safe_report(path)
            # Compare using device wall clock, not the Pi clock.
            started=int(read_remote("date +%s",15).strip())
            print(f"Launching {app} (offline, no unlock or account operation)",flush=True)
            attempted=True
            remote("uiopen "+q(SCHEMES[app]+"://launch"),timeout=20,check=True)
            deadline=time.monotonic()+100
            passed=False
            while time.monotonic()<deadline:
                d=safe_report(path)
                if d and type(d.get("started_at")) in (int,float) and d["started_at"]>=started-1 and \
                        type(d.get("launch_pid")) is int and d["launch_pid"]>0 and \
                        (not before or (d["launch_pid"],d["started_at"])!=(before.get("launch_pid"),before.get("started_at"))):
                    pid=d["launch_pid"]
                    if lab and d.get("result")=="FAIL":
                        raise RuntimeError("Lab reported failure; collect --report (no automatic process termination)")
                    if lab and d.get("result")=="PASS":
                        require(d.get("abi_version")==1 and all(d.get(k) is True for k in
                            ("engine_ready","cancellation","main_run_loop","engine_cleanup","mock_backend_roundtrip")),"Lab contract incomplete")
                        require(type(d.get("finished_at")) in (int,float) and d["finished_at"]>=d["started_at"],"Lab finish timestamp invalid")
                        keys=("launch_pid","started_at","finished_at","startup_rss_bytes","engine_ready_rss_bytes","final_rss_bytes")
                        print(json.dumps({k:d[k] for k in keys if k in d and type(d[k]) in (int,float)},indent=2),flush=True)
                        passed=True
                    elif not lab and d.get("active") is True:
                        require(d.get("presentation_contract") is True,"Preview presentation contract failed")
                        require(all(d.get(k)==0 for k in ("connected","submitted","inbound_text","inbound_media")),"unexpected live activity")
                        print(json.dumps({"launch_pid":pid,"presentation_contract":True,"active":True},indent=2),flush=True)
                        passed=True
                    if passed:
                        # Report is evidence of execution; also verify process has
                        # not disappeared before marking the launch successful.
                        remote(f"kill -0 {pid}",timeout=15,check=True)
                        print(f"PASS: {app} fresh application report and process alive",flush=True)
                        break
                time.sleep(2)
            require(passed,f"{app}: no fresh successful launch report; may be locked, suspended, already running or launcher unavailable. No bypass attempted.")
    finally:
        if attempted:
            original=sys.exc_info()[0] is not None
            try:
                ns["sleep_display"](sleep_binary)
            except Exception as exc:
                print("Display teardown FAILED:",type(exc).__name__,file=sys.stderr,flush=True)
                if not original: raise
    print("PASS: SSH-only offline app launch and display teardown. Visual, touch and live messaging remain separate.",flush=True)
