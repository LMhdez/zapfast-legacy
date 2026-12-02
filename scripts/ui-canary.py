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
HEAD = "c0aab86324e40efdf2c32e784b5c93f889229259"
RUN = 46904145913
DONOR = "336fe613098e4cba5f14de50a2d422b3ce1f8f5e"
ID = "com.lmhdez.zapfast-legacy.ui-canary"
APP = "NinegramOffline"
IPA = APP + ".ipa"
LIMIT = 16 * 1024 * 1024

p = argparse.ArgumentParser()
p.add_argument("--install", action="store_true", help="explicitly install the independent offline test app")
p.add_argument("ssh_args", nargs=argparse.REMAINDER)
a = p.parse_args()
ssh = a.ssh_args
if ssh and ssh[0] == "--":
    ssh = ssh[1:]
if a.install and not ssh:
    p.error("provide SSH options and root@device after --")
if not a.install and ssh:
    p.error("SSH options require --install")

def require(condition, message):
    if not condition:
        raise RuntimeError(message)

def sha(data):
    return hashlib.sha256(data).hexdigest()

def gh(path):
    return subprocess.check_output(["gh", "api", f"repos/{REPO}/{path}"], timeout=180)

def get(path):
    return json.loads(gh(path))

run = get(f"actions/runs/{RUN}")
require(run["head_sha"] == HEAD and run["head_branch"] == "main" and
        run["path"] == ".github/workflows/zapfast-p41.yml" and
        run["status"] == "completed" and run["conclusion"] == "success", "CI not qualified")
jobs = get(f"actions/runs/{RUN}/jobs")["jobs"]
require(any(j["name"] == "ninegram-armv7" and j["conclusion"] == "success" for j in jobs), "build not qualified")
arts = [x for x in get(f"actions/runs/{RUN}/artifacts")["artifacts"]
        if x["name"] == "zapfast-p41-ninegram-offline" and not x["expired"]]
require(len(arts) == 1, "expected exactly one artifact")
art = arts[0]
require(0 < art["size_in_bytes"] <= LIMIT and re.fullmatch(r"sha256:[0-9a-f]{64}", art["digest"]), "artifact metadata invalid")
raw = gh(f"actions/artifacts/{art['id']}/zip")
require(sha(raw) == art["digest"][7:], "archive digest mismatch")
with zipfile.ZipFile(io.BytesIO(raw)) as z:
    require(z.read("donor-commit.txt").decode().strip() == DONOR, "donor revision mismatch")
    require(0 < z.getinfo(IPA).file_size <= LIMIT, "IPA size invalid")
    ipa = z.read(IPA)
    require(z.read("SHA256SUMS").decode().split() == [sha(ipa), IPA], "IPA digest mismatch")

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
print(f"P41 VERIFIED run={RUN} artifact={art['id']} ipa_sha256={sha(ipa)} executable_sha256={sha(binary)} bytes={len(binary)}",flush=True)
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
require(len(machine)==2 and machine[0]==b"armv7l" and re.fullmatch(rb"iPad2,[1-4]",machine[1]) and version["ProductVersion"]=="9.3.5",
        "unexpected device or OS")
remote("command -v appinst",capture_output=True,timeout=15,check=True)
require(not inventory(),"test bundle already installed; refusing replacement")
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
    require(re.fullmatch(r"private/var/containers/Bundle/Application/[0-9A-Fa-f-]+/NinegramOffline\.app/Info\.plist",name),
            "unexpected installed app path")
    exe="/"+name.rsplit("/",1)[0]+"/"+APP
    installed=remote(f"cat {q(exe)}",capture_output=True,timeout=60,check=True).stdout
    require(sha(installed)==sha(binary),"installed executable differs from candidate")
    print("PASS: P4.1 independent offline app installed and executable verified; launch and UI acceptance pending.",flush=True)
finally:
    remote(f"rm -f {q(path)}; rmdir {q(root)}",timeout=15,check=False)
