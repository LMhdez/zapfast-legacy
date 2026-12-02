#!/usr/bin/env python3
"""Read-only diagnosis of installed 46925013790 launch candidates."""
import argparse, io, json, plistlib, re, shlex, subprocess, tarfile
APPS={
 "ZapFastLab":("com.lmhdez.zapfast-legacy.lab","zfl-lab-offline-8f31","zfl-offline-report.plist"),
 "ZapFastPreview":("com.lmhdez.zapfast-legacy.preview","zfl-preview-offline-8f31","zfl-preview-report.plist"),
}
p=argparse.ArgumentParser()
p.add_argument("ssh_args",nargs=argparse.REMAINDER)
a=p.parse_args()
ssh=a.ssh_args[1:] if a.ssh_args and a.ssh_args[0]=="--" else a.ssh_args
if not ssh:p.error("provide SSH options after --")
q=shlex.quote
def call(cmd,timeout=30):
    return subprocess.run(["ssh",*ssh,cmd],capture_output=True,timeout=timeout)
def read(cmd,timeout=30):
    r=call(cmd,timeout)
    if r.returncode:raise RuntimeError("remote diagnostic command failed: "+str(r.returncode))
    return r.stdout
def records(command):
    raw=read(command,60)
    with tarfile.open(fileobj=io.BytesIO(raw),mode="r:") as t:
        for m in t:
            if not m.isfile():continue
            if not 0<m.size<=1024*1024:raise RuntimeError("unexpected plist size")
            yield m.name,plistlib.loads(t.extractfile(m).read())
model=read("/usr/sbin/sysctl -n hw.machine 2>/dev/null || sysctl -n hw.machine",15).strip()
version=plistlib.loads(read("cat /System/Library/CoreServices/SystemVersion.plist",15))
if not re.fullmatch(rb"iPad2,[1-4]",model) or version.get("ProductVersion")!="9.3.5":
    raise RuntimeError("unexpected device")
print("Device:",model.decode(),"iOS",version["ProductVersion"],flush=True)
print("Device epoch:",read("date +%s",15).decode().strip(),flush=True)
for command in ("uiopen","open","ps","launchctl"):
    r=call("command -v "+command,15)
    print("Tool",command,"available" if r.returncode==0 else "unavailable")
r=call("dpkg-query -W uikittools",15)
if r.returncode==0:
    line=r.stdout.decode(errors="replace").strip()
    if re.fullmatch(r"uikittools\s+[a-zA-Z0-9.+:~_-]+",line):print(line)
bids={v[0]:k for k,v in APPS.items()}
bundles={x:[] for x in APPS}
roots={x:[] for x in APPS}
for name,d in records("cd / && tar -cf - private/var/containers/Bundle/Application/*/*.app/Info.plist Applications/*.app/Info.plist"):
    app=bids.get(d.get("CFBundleIdentifier"))
    if app:bundles[app].append((name,d))
for name,d in records("cd / && tar -cf - private/var/mobile/Containers/Data/Application/*/.com.apple.mobile_container_manager.metadata.plist"):
    app=bids.get(d.get("MCMMetadataIdentifier"))
    if app:
        if not re.fullmatch(r"private/var/mobile/Containers/Data/Application/[0-9A-Fa-f-]+/\.com\.apple\.mobile_container_manager\.metadata\.plist",name):
            raise RuntimeError("unexpected data path")
        roots[app].append("/"+name.rsplit("/",1)[0])
processes={x:[] for x in APPS}
observed=False
for cmd in ("ps ax -o pid,stat,comm","ps -ax -o pid,stat,comm","ps -A -o pid,stat,comm"):
    r=call(cmd,15)
    if r.returncode:continue
    for line in r.stdout.decode(errors="replace").splitlines():
        fields=line.strip().split(None,2)
        if len(fields)!=3 or not fields[0].isdigit():continue
        observed=True
        name=fields[2].rsplit("/",1)[-1]
        if name in processes:
            processes[name].append({"pid":int(fields[0]),"state":fields[1]})
    if observed:break
print("Process snapshot available:",observed)
NUMERIC=("launch_pid","started_at","finished_at","abi_version","startup_rss_bytes","engine_ready_rss_bytes","final_rss_bytes",
         "connected","submitted","inbound_text","inbound_media","server_ack","server_nack","receipt_events","clean_shutdown","uncertain_send","errors")
BOOLEANS=("engine_ready","cancellation","main_run_loop","engine_cleanup","mock_backend_roundtrip","presentation_contract","active")
FAIL_REASONS={"ABI layout","scratch","scratch cwd","open","mock dialogs","mock history","mock send","mock reload","main thread","timeout","destroy","restore cwd","scratch cleanup","event status","ready/backpressure","probe/cancel","cancel completion","reuse/stop","stopped","unexpected phase"}
for app,(bid,scheme,filename) in APPS.items():
    print("\n===",app,"===",flush=True)
    print("Installed bundles:",len(bundles[app]),"data containers:",len(roots[app]))
    if len(bundles[app])==1:
        name,d=bundles[app][0]
        print("Bundle metadata matches:", d.get("CFBundleExecutable")==app and d.get("CFBundleVersion")=="1" and d.get("CFBundleURLTypes")==[{"CFBundleURLName":"com.lmhdez.zapfast-legacy.offline-launch","CFBundleURLSchemes":[scheme]}])
    print("Processes:",json.dumps(processes[app]))
    if len(roots[app])==1:
        path=roots[app][0]+"/Documents/"+filename
        raw=read("if test -L "+q(path)+"; then exit 31; elif test -f "+q(path)+"; then cat "+q(path)+"; fi",20)
        if not raw:
            print("Report: ABSENT")
        else:
            if len(raw)>32768:raise RuntimeError("oversized diagnostics report")
            d=plistlib.loads(raw)
            out={k:d[k] for k in NUMERIC if k in d and type(d[k]) in (int,float)}
            out.update({k:d[k] for k in BOOLEANS if k in d and type(d[k]) is bool})
            if d.get("result") in ("RUNNING","PASS","FAIL"):out["result"]=d["result"]
            if d.get("failure") in FAIL_REASONS:out["failure"]=d["failure"]
            print("Report:",json.dumps(out,indent=2))
    cmd=("for dir in /private/var/mobile/Library/Logs/CrashReporter "
         "/private/var/mobile/Library/Logs/CrashReporter/Retired "
         "/private/var/root/Library/Logs/CrashReporter "
         "/private/var/logs/CrashReporter; do "
         "for f in \"$dir\"/"+app+"*; do "
         "if test -f \"$f\"; then LC_ALL=C ls -ln \"$f\"; fi; done; done")
    r=call(cmd,20)
    lines=[x for x in r.stdout.decode(errors="replace").splitlines() if x.startswith("-")]
    print("Named crash log files:",len(lines)," (historical or recent; not proof of cause)")
    if lines:
        for line in lines[-3:]:print("Crash metadata:", " ".join(line.split()[:8]))
print("\nRead-only diagnosis complete. No application launched, terminated or replaced.")
