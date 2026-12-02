#!/usr/bin/env python3
"""Verify and optionally install the independent offline Ninegram donor IPA."""
import argparse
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
import zipfile

REPO = "LMhdez/zapfast-legacy"
HEAD = "c6cb56d2c2ffebc8ab8234cd411c24abd87e0a5b"
RUN = 46905822666
DONOR = "336fe613098e4cba5f14de50a2d422b3ce1f8f5e"
ID = "com.lmhdez.zapfast-legacy.lab"
APP = "ZapFastLab"
IPA = APP + ".ipa"
LIMIT = 128 * 1024 * 1024

p = argparse.ArgumentParser()
g = p.add_mutually_exclusive_group()
g.add_argument("--install", action="store_true", help="explicitly install the independent offline lab app")
g.add_argument("--report", action="store_true", help="read only the lab aggregate report after manual test")
p.add_argument("ssh_args", nargs=argparse.REMAINDER)
a = p.parse_args()
ssh = a.ssh_args
if ssh and ssh[0] == "--":
    ssh = ssh[1:]
if (a.install or a.report) and not ssh:
    p.error("provide SSH options and root@device after --")
if not (a.install or a.report) and ssh:
    p.error("SSH options require --install or --report")

def require(condition, message):
    if not condition:
        raise RuntimeError(message)

def sha(data):
    return hashlib.sha256(data).hexdigest()

def gh(path):
    return subprocess.check_output(["gh", "api", f"repos/{REPO}/{path}"], timeout=180)

def get(path):
    return json.loads(gh(path))

if a.report:
    # Search only container identity metadata, then read only this app's
    # aggregate diagnostics plist; no chat data, database or credentials.
    def remote_report(command):
        return subprocess.check_output(["ssh",*ssh,command],timeout=45)
    raw = remote_report("cd / && tar -cf - private/var/mobile/Containers/Data/Application/*/.com.apple.mobile_container_manager.metadata.plist")
    roots=[]
    with tarfile.open(fileobj=io.BytesIO(raw),mode="r:") as t:
        for m in t:
            if not m.isfile():
                continue
            require(m.size <= 1024*1024,"oversized container metadata")
            d=plistlib.loads(t.extractfile(m).read())
            if d.get("MCMMetadataIdentifier")==ID:
                require(re.fullmatch(r"private/var/mobile/Containers/Data/Application/[0-9A-Fa-f-]+/\.com\.apple\.mobile_container_manager\.metadata\.plist",m.name),"unexpected container path")
                roots.append("/"+m.name.rsplit("/",1)[0])
    require(len(roots)==1,"lab data container not uniquely identified")
    path=roots[0]+"/Documents/zfl-offline-report.plist"
    report=plistlib.loads(remote_report(f"test -f {shlex.quote(path)} && test ! -L {shlex.quote(path)} && cat {shlex.quote(path)}"))
    keys=("result","failure","abi_version","startup_rss_bytes","engine_ready_rss_bytes",
          "final_rss_bytes","engine_ready","cancellation","main_run_loop","engine_cleanup","mock_backend_roundtrip")
    print(json.dumps({k:report[k] for k in keys if k in report},indent=2))
    require(report.get("result")=="PASS" and report.get("abi_version")==1 and all(report.get(k) is True for k in
            ("engine_ready","cancellation","main_run_loop","engine_cleanup","mock_backend_roundtrip")),"lab qualification not complete")
    print("PASS: integrated offline UIKit/engine diagnostics (visual and live tests remain separate)")
    raise SystemExit(0)

run = get(f"actions/runs/{RUN}")
require(run["head_sha"] == HEAD and run["head_branch"] == "main" and
        run["path"] == ".github/workflows/zapfast-p43.yml" and
        run["status"] == "completed" and run["conclusion"] == "success", "CI not qualified")
jobs = get(f"actions/runs/{RUN}/jobs")["jobs"]
require(any(j["name"] == "rust-armv7" and j["conclusion"] == "success" for j in jobs), "build not qualified")
arts = [x for x in get(f"actions/runs/{RUN}/artifacts")["artifacts"]
        if x["name"] == "zapfast-p43-evidence" and not x["expired"]]
require(len(arts) == 1, "expected exactly one artifact")
art = arts[0]
require(0 < art["size_in_bytes"] <= LIMIT and re.fullmatch(r"sha256:[0-9a-f]{64}", art["digest"]), "artifact metadata invalid")
raw = gh(f"actions/artifacts/{art['id']}/zip")
require(sha(raw) == art["digest"][7:], "archive digest mismatch")
with zipfile.ZipFile(io.BytesIO(raw)) as z:
    require(z.read("donor-commit.txt").decode().strip() == DONOR, "donor revision mismatch")
    require(0 < z.getinfo(IPA).file_size <= LIMIT, "IPA size invalid")
    ipa = z.read(IPA)
    require(z.read("UI-SHA256SUMS").decode().split() == [sha(ipa), IPA], "IPA digest mismatch")

base = f"Payload/{APP}.app/"
with zipfile.ZipFile(io.BytesIO(ipa)) as z:
    require(sorted(z.namelist()) == sorted([base+"Info.plist", base+APP, base+"Ninegram-LICENSE.txt"]), "unexpected IPA contents")
    require(all(0 < x.file_size <= LIMIT for x in z.infolist()), "IPA entry too large")
    info = plistlib.loads(z.read(base+"Info.plist"))
    require(info["CFBundleIdentifier"] == ID and info["CFBundleExecutable"] == APP and
            info["MinimumOSVersion"] == "9.3" and info["CFBundlePackageType"] == "APPL" and 2 in info["UIDeviceFamily"], "bundle identity or OS mismatch")
    require(b"MIT License" in z.read(base+"Ninegram-LICENSE.txt"), "license missing")
    binary = z.read(base+APP)
    require(z.getinfo(base+APP).external_attr >> 16 & 0o111 != 0, "missing executable mode")

magic,cpu,sub,kind,ncmd,cmdsize,flags = struct.unpack_from("<7I",binary)
require((magic,cpu,sub&0xffffff,kind)==(0xfeedface,12,9,2), "not ARMv7 executable")
require(0<ncmd<=cmdsize//8 and 28+cmdsize<=len(binary), "invalid load commands")
pos=28
versions=[]
signed=0
for _ in range(ncmd):
    cmd,size=struct.unpack_from("<II",binary,pos)
    require(8<=size<=28+cmdsize-pos, "invalid load command")
    if cmd==0x25:
        require(size>=16,"invalid version command")
        versions.append(struct.unpack_from("<I",binary,pos+8)[0])
    if cmd==0x32:
        raise RuntimeError("modern build version command")
    if cmd==0x1d:
        require(size>=16,"invalid signature command")
        offset,count=struct.unpack_from("<II",binary,pos+8)
        require(0<offset<offset+count<=len(binary),"invalid signature bounds")
        signed+=1
    pos+=size
require(pos==28+cmdsize and versions==[0x90300] and signed==1,"deployment or signature mismatch")
print(f"LAB VERIFIED run={RUN} artifact={art['id']} ipa_sha256={sha(ipa)} executable_sha256={sha(binary)} bytes={len(binary)}",flush=True)
if not a.install:
    print("Verification only; no device change.")
    raise SystemExit(0)

def remote(command, **kwargs):
    return subprocess.run(["ssh", *ssh, command], **kwargs)

def inventory():
    # Only Info.plist records; do not read app data or print other bundle IDs.
    out = remote("cd / && tar -cf - private/var/containers/Bundle/Application/*/*.app/Info.plist Applications/*.app/Info.plist",
                 capture_output=True, timeout=60, check=True).stdout
    matches=[]
    with tarfile.open(fileobj=io.BytesIO(out),mode="r:") as t:
        for m in t:
            if not m.isfile():
                continue
            require(m.size <= 1024*1024,"oversized Info.plist")
            d=plistlib.loads(t.extractfile(m).read())
            if d.get("CFBundleIdentifier")==ID:
                matches.append((m.name,d))
    return matches

machine=remote("uname -m; /usr/sbin/sysctl -n hw.machine 2>/dev/null || sysctl -n hw.machine",
               capture_output=True,timeout=15,check=True).stdout.splitlines()
version=plistlib.loads(remote("cat /System/Library/CoreServices/SystemVersion.plist",capture_output=True,timeout=15,check=True).stdout)
require(len(machine)==2 and re.fullmatch(rb"iPad2,[1-4]",machine[1]) and version["ProductVersion"]=="9.3.5",
        "unexpected device or OS")
remote("command -v appinst",capture_output=True,timeout=15,check=True)
existing=inventory()
if existing:
    require(len(existing)==1,"test bundle duplicated")
    name,d=existing[0]
    require(d.get("CFBundleExecutable")==APP and re.fullmatch(r"private/var/containers/Bundle/Application/[0-9A-Fa-f-]+/ZapFastLab\.app/Info\.plist",name),"unexpected installed app")
    exe="/"+name.rsplit("/",1)[0]+"/"+APP
    require(sha(remote(f"cat {shlex.quote(exe)}",capture_output=True,timeout=60,check=True).stdout)==sha(binary),"different candidate installed; refusing replacement")
    print("Exact lab candidate already installed. No replacement.",flush=True)
    raise SystemExit(0)
root="/private/var/tmp/zfl-ui-"+secrets.token_hex(12)
q=shlex.quote
remote(f"umask 077; mkdir {q(root)}",timeout=15,check=True)
path=root+"/"+IPA
try:
    remote(f"umask 077; cat > {q(path)}",input=ipa,timeout=60,check=True)
    require(sha(remote(f"cat {q(path)}",capture_output=True,timeout=60,check=True).stdout)==sha(ipa),"device transfer mismatch")
    require(not inventory(),"test bundle appeared before install; refusing replacement")
    print("Installing independent offline app; existing applications are not replaced.",flush=True)
    remote(f"appinst {q(path)}",timeout=120,check=True)
    matches=inventory()
    require(len(matches)==1,"installed bundle not uniquely found")
    name,d=matches[0]
    require(d.get("CFBundleExecutable")==APP and d.get("CFBundleVersion")=="1","installed metadata mismatch")
    require(re.fullmatch(r"private/var/containers/Bundle/Application/[0-9A-Fa-f-]+/ZapFastLab\.app/Info\.plist",name),
            "unexpected installed app path")
    exe="/"+name.rsplit("/",1)[0]+"/"+APP
    installed=remote(f"cat {q(exe)}",capture_output=True,timeout=60,check=True).stdout
    require(sha(installed)==sha(binary),"installed executable differs from candidate")
    print("PASS: independent ZapFast Lab installed and executable verified; open Diagnostics to run offline qualification.",flush=True)
finally:
    remote(f"rm -f {q(path)}; rmdir {q(root)}",timeout=15,check=False)
