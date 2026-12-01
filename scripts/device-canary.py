#!/usr/bin/env python3
"""Download a successful CI probe, verify provenance/bytes, then run as mobile.
No package install, account interaction, or persistent system changes.
Run from an SSH administration host with authenticated gh and Python 3.
"""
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
import sys
import zipfile

REPO = "LMhdez/zapfast-legacy"
NATIVE_RUN = 46733194249
NATIVE_HEAD = "e034274489de7f006b3f897b37fbb11ea87357a8"
INTEGRATED_RUN = 46753367000
INTEGRATED_HEAD = "e72c808e4c803bd141a3ed12e5243c67f940f7f1"
INTEGRATED_ARTIFACT = 15545067218
INTEGRATED_DIGEST = "sha256:9171fe9c7608e1b923adaa9da13695dc5d2559b37fc53a0fa2c1aa0b33cdf0c0"
P09_RUN = 46762858712
P09_HEAD = "33711988989b8ab63bbcb89d481e9ee1f545dda2"
P09_ARTIFACT = 15548623721
P09_DIGEST = "sha256:e37ab96adf51b745ed65f7eb055e27c1467a9e4e1b48131f361a0c626a5657f0"
P010_RUN = 46765906963
P010_HEAD = "d0ebef34062fbbf6ac745f37d4884a7d06f4a78c"
P010_ARTIFACT = 15550843226
P010_DIGEST = "sha256:8d87b5d7cbeec7ebdc29a32915b78ef0ac86ab735a55ae4b2ee0d7aacd200622"
P011_RUN = 46767586266
P011_HEAD = "64ee5ea6e5f2e22a4dd8bfa0a5b6d3a68d6f91ed"
MAX_SIZE = 128 * 1024 * 1024

p = argparse.ArgumentParser()
p.add_argument("mode", choices=["native", "integrated", "p09", "p010", "p011"])
p.add_argument("run", type=int)
p.add_argument("ssh_args", nargs=argparse.REMAINDER)
a = p.parse_args()
ssh_args = a.ssh_args
if ssh_args and ssh_args[0] == "--":
    ssh_args = ssh_args[1:]
if not ssh_args:
    p.error("provide SSH options and root@device after --")
if a.mode == "native" and a.run != NATIVE_RUN:
    p.error("native control is pinned to P0.6 run 46733194249")
if a.mode == "integrated" and a.run != INTEGRATED_RUN:
    p.error("integrated control is pinned to P0.7 run 46753367000")
if a.mode == "p09" and a.run != P09_RUN:
    p.error(f"P0.9 is pinned to run {P09_RUN}")
if a.mode == "p010" and a.run != P010_RUN:
    p.error(f"P0.10 is pinned to run {P010_RUN}")
if a.mode == "p011" and a.run != P011_RUN:
    p.error(f"P0.11 is pinned to run {P011_RUN}")
ssh = ["ssh", *ssh_args]

def gh(path):
    return subprocess.check_output(["gh", "api", f"repos/{REPO}/{path}"], timeout=180)

def get(path):
    return json.loads(gh(path))

r = get(f"actions/runs/{a.run}")
expected_path = f".github/workflows/zapfast-p0{'6' if a.mode == 'native' else '7'}.yml"
assert r["path"] == expected_path and r["head_branch"] == "main"
assert r["status"] == "completed" and r["conclusion"] == "success", "CI not qualified"
if a.mode == "native":
    assert r["head_sha"] == NATIVE_HEAD
else:
    assert r["head_sha"] == {"integrated": INTEGRATED_HEAD, "p09": P09_HEAD, "p010": P010_HEAD, "p011": P011_HEAD}[a.mode]
jobs = get(f"actions/runs/{a.run}/jobs")["jobs"]
assert any(j["name"] == "rust-armv7" and j["conclusion"] == "success" for j in jobs), "build job skipped or failed"
name = "zapfast-p06-evidence" if a.mode == "native" else "zapfast-p07-evidence"
filename = "native-control" if a.mode == "native" else "legacy-arch-probe"
arts = [x for x in get(f"actions/runs/{a.run}/artifacts")["artifacts"] if x["name"] == name and not x["expired"]]
assert len(arts) == 1
art = arts[0]
if a.mode == "integrated":
    assert art["id"] == INTEGRATED_ARTIFACT and art["digest"] == INTEGRATED_DIGEST
if a.mode == "p09":
    assert art["id"] == P09_ARTIFACT and art["digest"] == P09_DIGEST
if a.mode == "p010":
    assert art["id"] == P010_ARTIFACT and art["digest"] == P010_DIGEST
assert 0 < art["size_in_bytes"] <= MAX_SIZE
digest = art["digest"]
assert re.fullmatch(r"sha256:[0-9a-f]{64}", digest)
raw = gh(f"actions/artifacts/{art['id']}/zip")
assert hashlib.sha256(raw).hexdigest() == digest[7:], "archive digest mismatch"
with zipfile.ZipFile(io.BytesIO(raw)) as z:
    info = z.getinfo(filename)
    assert 0 < info.file_size <= MAX_SIZE
    binary = z.read(info)
    if a.mode != "native":
        expected = z.read("device-probe.sha256").decode().split()
        assert expected == [hashlib.sha256(binary).hexdigest(), filename]

# Require an actual signed ARMv7 executable, deployment target 9.0.
magic, cpu, subtype, kind, ncmd, cmdsize, flags = struct.unpack_from("<7I", binary)
assert (magic,cpu,subtype & 0xffffff,kind) == (0xfeedface,12,9,2)
assert 0 < ncmd <= cmdsize // 8 and 28 + cmdsize <= len(binary)
pos = 28
versions = []
signed = False
for _ in range(ncmd):
    cmd, size = struct.unpack_from("<II", binary, pos)
    assert 8 <= size <= 28 + cmdsize - pos
    if cmd == 0x25:
        assert size >= 16
        versions.append(struct.unpack_from("<I", binary, pos + 8)[0])
    if cmd == 0x32:
        raise RuntimeError("unexpected modern build version command")
    if cmd == 0x1d:
        assert size >= 16
        offset, count = struct.unpack_from("<II", binary, pos + 8)
        signed = 0 < offset < offset + count <= len(binary)
    pos += size
assert pos == 28 + cmdsize and versions == [0x90000] and signed
sha = hashlib.sha256(binary).hexdigest()
print(f"Verified run={a.run} artifact={art['id']} SHA256={sha} bytes={len(binary)}", flush=True)

def remote(command, **kwargs):
    return subprocess.run([*ssh, command], **kwargs)

# Check exact OS/model without exposing device identifiers or account information.
pre = remote("uname -m; /usr/sbin/sysctl -n hw.machine 2>/dev/null || sysctl -n hw.machine",
             capture_output=True, timeout=15, check=True)
version = remote("cat /System/Library/CoreServices/SystemVersion.plist",
                 capture_output=True, timeout=15, check=True)
assert b"iPad2," in pre.stdout and plistlib.loads(version.stdout)["ProductVersion"] == "9.3.5", "unexpected device or OS"
d = "/private/var/tmp/zapfast-p0-" + secrets.token_hex(12)
b = d + "/probe"
tmp = d + "/scratch"
q = shlex.quote
created = False
finished = False
try:
    remote(f"umask 077; mkdir {q(d)}", timeout=15, check=True)
    created = True
    remote(f"umask 077; cat > {q(b)} && chmod 0555 {q(b)} && mkdir {q(tmp)} && chown mobile {q(tmp)} && chmod 0700 {q(tmp)} && chmod 0711 {q(d)}",
           input=binary, timeout=180, check=True)
    copy = remote(f"cat {q(b)}", capture_output=True, timeout=180, check=True).stdout
    assert hashlib.sha256(copy).hexdigest() == sha, "device byte verification failed"
    command = f"cd {q(tmp)} && TMPDIR={q(tmp)} HOME=/var/mobile {q(b)}"
    print("Executing as mobile, no real account or messages", flush=True)
    result = remote("cd / && su mobile -c " + q(command), timeout=120,
                    stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    sys.stdout.buffer.write(result.stdout)
    sys.stdout.flush()
    finished = True
    print(f"device_exit={result.returncode}", flush=True)
    if result.returncode:
        raise SystemExit(result.returncode if result.returncode > 0 else 1)
    if a.mode in ("p09", "p010", "p011"):
        expected_markers = [b"P08 TLS PASS 3/3", b"P09 WSS PASS cycle=0",
                            b"P09 WSS PASS cycle=1", b"P09 WSS PASS cycle=2",
                            b"P09 WSS PASS 3/3", b"P07 18 cleanup returned"]
        if a.mode in ("p010", "p011"):
            expected_markers += [b"P010 DB02 scope isolation PASS",
                                 b"P010 DB04 identity and opaque session reopen PASS",
                                 b"P010 PASS isolated scopes and database reopen"]
        if a.mode == "p011":
            expected_markers += [b"P011 NOISE transcript PASS",
                                 b"P011 CERT strict rejection PASS 4/4",
                                 b"P011 SIGNAL historical sessions and tamper rejection PASS",
                                 b"P011 PASS offline protocol vectors"]
        lines = result.stdout.splitlines()
        if any(lines.count(marker) != 1 for marker in expected_markers):
            raise RuntimeError(f"Missing or repeated {a.mode} qualification markers")
    print(f"PASS: {a.mode} device canary returned 0 (not full application acceptance)", flush=True)
finally:
    if created and finished:
        # Only the unique probe files; never recursively delete device data.
        c = remote(f"rm -f {q(b)}; rmdir {q(tmp)} {q(d)}", timeout=15)
        if c.returncode:
            print(f"Temporary diagnostics remain: {d}", file=sys.stderr)
    elif created:
        print(f"Probe not confirmed stopped; temporary diagnostics retained: {d}", file=sys.stderr)
