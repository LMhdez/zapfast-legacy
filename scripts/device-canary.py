#!/usr/bin/env python3
"""Download a successful CI probe, verify provenance/bytes, then run as mobile.
No package install, account interaction, or persistent system changes.
Run from an SSH administration host with authenticated gh and Python 3.
"""
import argparse
import hashlib
import getpass
import io
import http.server
import threading
import time
import json
import plistlib
import re
import secrets
import shlex
import shutil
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
P011_ARTIFACT = 15549739178
P011_DIGEST = "sha256:f8a41c880f8fcde39722df9f05624b57ae9ad28ed3eb9917d9dc8dff61d52953"
P012_RUN = 46769455011
P012_HEAD = "db0546e90d361971cc2b8551616aa309adf5bca8"
P012_ARTIFACT = 15551463272
P012_DIGEST = "sha256:2d1e6ae2adbb7fc5fa21226c4c2bb24159d9f32d519a92560cc5db46f798e09f"
P012_CODE_RUN = 46837075869
P012_CODE_HEAD = "207f77b655385f4be216bb1ea17855bf015e0485"
P1_HEAD = "1966a90ce64d23bbef607e9859f7a96b196f217f"
P12_RESTART_HEAD = "25e39a9c7fa3ebf89d83c08f8b90cab5c86d8717"
P13_HEAD = "4d0590a9ba4619249256db3564224001cec521cf"
P13_RX_HEAD = "18d5b874afc9846b70ce2b9159f563a4a6c64b83"
P14_HEAD = "93a42f2b7985a9968cd56bf189ce80c4f211f7f7"
P15_HEAD = "84cefef5e87869a1f05634a2f54fe97680bdbd00"
P2_RELEASE_HEAD = "7e738fbe27216a6bb989670ab940bec42321ac8e"
P2_THIN_HEAD = "8c8194d04da24a8e4d1b5f86e98c67d7f0c42b54"
P31_HEAD = "22059d1ec1338aa8bb91b0990cf133d6f90a18dd"
P43_RUN = 46922049516
P43_HEAD = "47bfd0bad3cb50c69aa55b4507fb4e8a54ee27cd"
P61_RUN = 46922955147
P61_HEAD = "fbac357b9f5421de1731e02fe4bf7786b09af427"
P62_RUN = 46925013790
P62_HEAD = "8e0c189cd63e6b6a39fbebafd40b56195fa890fe"
P43_HEADS = {P43_RUN: P43_HEAD, P61_RUN: P61_HEAD, P62_RUN: P62_HEAD}
P63_RUN = 46956961758
P63_HEAD = "f8128b56c18569b2959cbac9447b5ad27ae0131d"
P63_ARTIFACT = 15647226694
P63_DIGEST = "sha256:6b4962fd95b914c2be8f30f0dfd8fb234bbe3811c2cd04e1c558d4d0d0a098e4"
MAX_SIZE = 128 * 1024 * 1024

# Candidate is never inferred from "latest". Require the exact full-green
# host and ARMv7 runs plus the expected artifact identity from the operator.
def media_candidate(r, jobs, regression, regression_jobs, art, run, head, artifact, digest):
    branch = "qualification/p69-archive-identity"
    def exact(obj, expected_run, path):
        return (obj.get("id") == expected_run and obj.get("head_sha") == head
                and obj.get("head_branch") == branch and obj.get("path") == path
                and obj.get("event") == "push"
                and obj.get("status") == "completed" and obj.get("conclusion") == "success")
    def passed(rows, names):
        return all(len([j for j in rows if j.get("name") == name
                       and j.get("status") == "completed" and j.get("conclusion") == "success"]) == 1
                   and len([j for j in rows if j.get("name") == name]) == 1 for name in names)
    origin = art.get("workflow_run") or {}
    return (re.fullmatch(r"[0-9a-f]{40}", head) is not None
            and re.fullmatch(r"sha256:[0-9a-f]{64}", digest) is not None
            and exact(r, run, ".github/workflows/zapfast-p43.yml")
            and exact(regression, regression.get("id"), ".github/workflows/zapfast-p69-identity.yml")
            and passed(jobs, ("gate", "rust-armv7"))
            and passed(regression_jobs, ("identity", "codecs", "upstream-media"))
            and art.get("id") == artifact and art.get("digest") == digest
            and art.get("name") == "zapfast-p43-evidence" and art.get("expired") is False
            and origin.get("id") == run and origin.get("head_sha") == head)

p = argparse.ArgumentParser()
p.add_argument("--resume-crash", nargs=4, metavar=("DIR", "PID", "LAST", "CEILING"),
               help="resume only an observed exit-137 synthetic crash; supply original PID and counters from transcript")
p.add_argument("--candidate-head")
p.add_argument("--candidate-artifact", type=int)
p.add_argument("--candidate-digest")
p.add_argument("--candidate-regression-run", type=int)
p.add_argument("--allow-media-canary", action="store_true", help="explicitly run synthetic media probe; never install or link an account")
p.add_argument("mode", choices=["native", "integrated", "p09", "p010", "p011", "p012", "p012-live", "p012-code", "p1", "p12-restart", "p13-self", "p13-rx", "p14-reconnect", "p15-crash", "p2-release", "p2-thin", "p3-abi", "p63-archive", "p69-media"])
p.add_argument("run", type=int)
p.add_argument("ssh_args", nargs=argparse.REMAINDER)
a = p.parse_args()
resume = a.resume_crash
if a.mode == "p69-media":
    if (not a.allow_media_canary or not a.candidate_head or not a.candidate_digest
            or not a.candidate_artifact or not a.candidate_regression_run or resume):
        p.error("exact candidate pins, green regression run and explicit offline permission required")
elif any((a.candidate_head, a.candidate_digest, a.candidate_artifact, a.candidate_regression_run, a.allow_media_canary)):
    p.error("candidate pins are only for p69-media")
if resume:
    directory, pid, last, ceiling = resume
    if (a.mode != "p15-crash" or not re.fullmatch(r"/private/var/tmp/zapfast-p0-[0-9a-f]{24}", directory)
            or not all(re.fullmatch(r"[0-9]{1,10}", v) for v in (pid, last, ceiling))
            or not (int(pid) > 0 and 0 <= int(last) < int(ceiling) <= 4294967295)):
        p.error("invalid isolated crash resume arguments")
ssh_args = a.ssh_args
if ssh_args and ssh_args[0] == "--":
    ssh_args = ssh_args[1:]
if not ssh_args:
    p.error("provide SSH options and root@device after --")
if a.mode == "p63-archive" and a.run != P63_RUN:
    p.error(f"P6.3 archive is pinned to run {P63_RUN}")
if a.mode == "p63-archive" and resume:
    p.error("P6.3 never resumes an existing directory")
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
if a.mode in ("p012", "p012-live") and a.run != P012_RUN:
    p.error(f"P0.12 is pinned to run {P012_RUN}")
phone = None
challenge = None
prior = None
if a.mode in ("p13-rx", "p14-reconnect"):
    if not sys.stdin.isatty() or not sys.stdout.isatty():
        p.error("private interactive terminal required")
    print("Existing diagnostic link only; no new pairing or outbound chat message. Normal protocol acknowledgements remain possible. Account restriction risk remains.")
    word = "RECONNECT" if a.mode == "p14-reconnect" else "RECEIVE"
    if a.mode == "p14-reconnect":
        print("One deliberate WebSocket closure and bounded automatic reconnect on this client only; two manual self-chat messages from phone.")
    if input(f"Authorize the existing linked-session test? Type {word}: ") != word:
        p.error("live test not authorized")
    prior = input("Previous diagnostic directory: ").strip()
    if not re.fullmatch(r"/private/var/tmp/zapfast-p0-[0-9a-f]{24}", prior):
        p.error("invalid diagnostic directory")
    challenge = secrets.token_hex(6)
if a.mode == "p012-code" and a.run != P012_CODE_RUN:
    p.error(f"Phone-code pairing is pinned to run {P012_CODE_RUN}")
if a.mode in ("p012-live", "p012-code", "p13-self"):
    if not sys.stdin.isatty() or not sys.stdout.isatty():
        p.error("live pairing requires a private interactive terminal; do not pipe or record")
    if not shutil.which("timeout") or (a.mode == "p012-live" and not shutil.which("qrencode")):
        p.error("live pairing requires qrencode and timeout on the SSH administration host")
    if a.mode == "p13-self":
        print("Unofficial client: personal account may be restricted. Fresh diagnostic link; one synthetic message to own chat only; manual reply on phone. Other incoming traffic may receive normal protocol acknowledgements. Unlink afterwards.")
        if input("Authorize this specific account and self-chat send? Type SELF: ") != "SELF":
            p.error("live self-chat not authorized")
        challenge = secrets.token_hex(6)
    elif input("Dedicated authorized test account only. Type TEST to proceed: ") != "TEST":
        p.error("live pairing not authorized")
    if a.mode in ("p012-code", "p13-self"):
        phone = getpass.getpass("Authorized account international phone number (digits, country code, no +): ")
        if not re.fullmatch(r"[1-9][0-9]{7,14}", phone):
            p.error("invalid international phone number")
ssh = ["ssh", *ssh_args]

def gh(path):
    return subprocess.check_output(["gh", "api", f"repos/{REPO}/{path}"], timeout=180)

def get(path):
    return json.loads(gh(path))

r = get(f"actions/runs/{a.run}")
batch = (a.mode == "p3-abi" and a.run in P43_HEADS) or a.mode in ("p63-archive", "p69-media")
expected_path = ".github/workflows/zapfast-p43.yml" if batch else f".github/workflows/zapfast-p0{'6' if a.mode == 'native' else '7'}.yml"
assert r["path"] == expected_path and r["head_branch"] == ("qualification/p69-archive-identity" if a.mode == "p69-media" else "main")
assert r["status"] == "completed" and r["conclusion"] == "success", "CI not qualified"
if a.mode == "native":
    assert r["head_sha"] == NATIVE_HEAD
elif a.mode == "p69-media":
    assert r["head_sha"] == a.candidate_head
else:
    assert r["head_sha"] == {"integrated": INTEGRATED_HEAD, "p09": P09_HEAD, "p010": P010_HEAD, "p011": P011_HEAD, "p012": P012_HEAD, "p012-live": P012_HEAD, "p012-code": P012_CODE_HEAD, "p1": P1_HEAD, "p12-restart": P12_RESTART_HEAD, "p13-self": P13_HEAD, "p13-rx": P13_RX_HEAD, "p14-reconnect": P14_HEAD, "p15-crash": P15_HEAD, "p2-release": P2_RELEASE_HEAD, "p2-thin": P2_THIN_HEAD, "p3-abi": P43_HEADS.get(a.run, P31_HEAD), "p63-archive": P63_HEAD}[a.mode]
jobs = get(f"actions/runs/{a.run}/jobs")["jobs"]
assert any(j["name"] == "rust-armv7" and j["conclusion"] == "success" for j in jobs), "build job skipped or failed"
name = "zapfast-p43-evidence" if batch else "zapfast-p06-evidence" if a.mode == "native" else "zapfast-p07-evidence"
filename = "native-control" if a.mode == "native" else "legacy-arch-probe"
arts = [x for x in get(f"actions/runs/{a.run}/artifacts")["artifacts"] if x["name"] == name and not x["expired"]]
assert len(arts) == 1
art = arts[0]
if a.mode == "p69-media":
    regression = get(f"actions/runs/{a.candidate_regression_run}")
    regression_jobs = get(f"actions/runs/{a.candidate_regression_run}/jobs")["jobs"]
    if regression.get("id") != a.candidate_regression_run or not media_candidate(
            r, jobs, regression, regression_jobs, art, a.run, a.candidate_head,
            a.candidate_artifact, a.candidate_digest):
        raise RuntimeError("media candidate provenance or cumulative CI gate failed")
if a.mode == "p63-archive":
    assert art["id"] == P63_ARTIFACT and art["digest"] == P63_DIGEST
if a.mode == "integrated":
    assert art["id"] == INTEGRATED_ARTIFACT and art["digest"] == INTEGRATED_DIGEST
if a.mode == "p09":
    assert art["id"] == P09_ARTIFACT and art["digest"] == P09_DIGEST
if a.mode == "p010":
    assert art["id"] == P010_ARTIFACT and art["digest"] == P010_DIGEST
if a.mode == "p011":
    assert art["id"] == P011_ARTIFACT and art["digest"] == P011_DIGEST
if a.mode in ("p012", "p012-live"):
    assert art["id"] == P012_ARTIFACT and art["digest"] == P012_DIGEST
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
d = resume[0] if resume else "/private/var/tmp/zapfast-p0-" + secrets.token_hex(12)
b = d + "/probe"
tmp = d + "/scratch"
q = shlex.quote
created = False
finished = False
qr_server = None
qr_thread = None
qr_png = None
qr_path = "/" + secrets.token_urlsafe(24)

class PrivateQRHandler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_GET(self):
        if self.headers.get("Host") != "127.0.0.1:8765":
            self.send_error(403)
            return
        png = qr_png
        if self.path == qr_path:
            image = '<img src="' + qr_path + '/qr.png" alt="Pairing QR">' if png else '<p>Waiting for pairing challenge...</p>'
            body = ('<!doctype html><html><head><meta charset="utf-8">'
                    '<meta http-equiv="refresh" content="2">'
                    '<title>ZapFast Legacy - private pairing</title>'
                    '<style>body{background:white;color:black;text-align:center;font:18px sans-serif}'
                    'img{width:min(90vw,520px);height:auto;image-rendering:pixelated}</style>'
                    '</head><body><h2>ZapFast Legacy - private pairing</h2>'
                    + image + '<p>Scan using your authorized test account. Do not share.</p></body></html>').encode()
            content_type = "text/html; charset=utf-8"
        elif self.path == qr_path + "/qr.png" and png:
            body, content_type = png, "image/png"
        else:
            self.send_error(404)
            return
        self.send_response(200)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store, max-age=0")
        self.send_header("Referrer-Policy", "no-referrer")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Content-Security-Policy", "default-src 'none'; img-src 'self'; style-src 'unsafe-inline'; frame-ancestors 'none'")
        self.end_headers()
        self.wfile.write(body)

try:
    if resume:
        checks = [f"test -d {q(d)}", f"test ! -L {q(d)}", f"test -d {q(tmp)}", f"test ! -L {q(tmp)}",
                  f"test -f {q(b)}", f"test ! -L {q(b)}"]
        for name in ("p12-restart.sqlite", "p12-consumed.bin"):
            f = tmp + "/" + name
            checks += [f"test -f {q(f)}", f"test ! -L {q(f)}"]
        for suffix in ("-wal", "-shm", "-journal"):
            checks += [f"test ! -L {q(tmp + '/p12-restart.sqlite' + suffix)}"]
        remote(" && ".join(checks), timeout=15, check=True)
        copy = remote(f"cat {q(b)}", capture_output=True, timeout=180, check=True).stdout
        if hashlib.sha256(copy).hexdigest() != sha:
            raise RuntimeError("retained probe does not match verified CI executable")
        del copy
        print("Resuming previously observed SIGKILL fixture; no new preparation or database replacement", flush=True)
    else:
        remote(f"umask 077; mkdir {q(d)}", timeout=15, check=True)
        created = True
        print("Transferring verified executable to iPad", flush=True)
        remote(f"umask 077; cat > {q(b)} && chmod 0555 {q(b)} && mkdir {q(tmp)} && chown mobile {q(tmp)} && chmod 0700 {q(tmp)} && chmod 0711 {q(d)}",
               input=binary, timeout=180, check=True)
        print("Verifying transferred bytes", flush=True)
        copy = remote(f"cat {q(b)}", capture_output=True, timeout=180, check=True).stdout
        assert hashlib.sha256(copy).hexdigest() == sha, "device byte verification failed"
        command = f"cd {q(tmp)} && unset ZAPFAST_P012 ZAPFAST_P12_RESTART ZAPFAST_P13_RX && umask 077 && TMPDIR={q(tmp)} HOME=/var/mobile {q(b)}"
        if a.mode in ("p63-archive", "p69-media"):
            command = f"cd {q(tmp)} && unset ZAPFAST_P3_ABI ZAPFAST_P012 ZAPFAST_P12_RESTART ZAPFAST_P13_RX && umask 077 && TMPDIR={q(tmp)} HOME={q(tmp)} {q(b)}"
        print("Executing as mobile, no real account or messages", flush=True)
        result = remote("cd / && su mobile -c " + q(command), timeout=240 if a.mode in ("p1", "p12-restart", "p13-self", "p13-rx", "p14-reconnect", "p15-crash", "p2-release", "p2-thin", "p3-abi", "p63-archive", "p69-media") else 120,
                        stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        sys.stdout.buffer.write(result.stdout)
        sys.stdout.flush()
        finished = True
        print(f"device_exit={result.returncode}", flush=True)
        if result.returncode:
            raise SystemExit(result.returncode if result.returncode > 0 else 1)
        if a.mode in ("p09", "p010", "p011", "p012", "p012-live", "p012-code", "p1", "p12-restart", "p13-self", "p13-rx", "p14-reconnect", "p15-crash", "p2-release", "p2-thin", "p3-abi"):
            expected_markers = [b"P08 TLS PASS 3/3", b"P09 WSS PASS cycle=0",
                                b"P09 WSS PASS cycle=1", b"P09 WSS PASS cycle=2",
                                b"P09 WSS PASS 3/3", b"P07 18 cleanup returned"]
            if a.mode in ("p010", "p011", "p012", "p012-live", "p012-code", "p1", "p12-restart", "p13-self", "p13-rx", "p14-reconnect", "p15-crash", "p2-release", "p2-thin", "p3-abi"):
                expected_markers += [b"P010 DB02 scope isolation PASS",
                                     b"P010 DB04 identity and opaque session reopen PASS",
                                     b"P010 PASS isolated scopes and database reopen"]
            if a.mode in ("p011", "p012", "p012-live", "p012-code", "p1", "p12-restart", "p13-self", "p13-rx", "p14-reconnect", "p15-crash", "p2-release", "p2-thin", "p3-abi"):
                expected_markers += [b"P011 NOISE transcript PASS",
                                     b"P011 CERT strict rejection PASS 4/4",
                                     b"P011 SIGNAL historical sessions and tamper rejection PASS",
                                     b"P011 PASS offline protocol vectors"]
            if a.mode in ("p1", "p12-restart", "p13-self", "p13-rx", "p14-reconnect", "p15-crash", "p2-release", "p2-thin", "p3-abi"):
                expected_markers += [b"P11 IDENTITIES PASS",
                                     b"P11 FRESH SESSION BIDIRECTIONAL PASS 20/20",
                                     b"P11 TAMPER STATE UNCHANGED PASS 10/10",
                                     b"P11 OUT OF ORDER PASS 10/10",
                                     b"P11 DUPLICATE PASS",
                                     b"P11 PASS fresh Signal message exchange",
                                     b"P12 SQLITE genuine session records reopen PASS",
                                     b"P12 POST REOPEN BIDIRECTIONAL PASS 2/2"]
            if batch and a.run in (P61_RUN, P62_RUN):
                expected_markers.append(b"P61 INLINE MEDIA CONTRACT PASS")
            lines = result.stdout.splitlines()
            if any(lines.count(marker) != 1 for marker in expected_markers):
                raise RuntimeError(f"Missing or repeated {a.mode} qualification markers")
        if a.mode in ("p63-archive", "p69-media"):
            expected = [b"P61 INLINE MEDIA CONTRACT PASS", b"P46 DIRECT ROUTING CONTRACT PASS",
                        b"P47 RECEIPT ROUTING CONTRACT PASS", b"P48 OUTBOUND CORRELATION CONTRACT PASS",
                        b"P49 TIMER OBSERVATION CONTRACT PASS", b"P50 HISTORY METADATA CONTRACT PASS",
                        b"P54 HISTORY STAGE CONTRACT PASS", b"P55 HISTORY TRANSFER CONTRACT PASS",
                        b"P57 ARCHIVE CRYPTO CONTRACT PASS", b"P59 ARCHIVE WRITER CONTRACT PASS",
                        b"P60 ARCHIVE PAGE CONTRACT PASS", b"P07 18 cleanup returned"]
            if a.mode == "p69-media":
                expected += [b"MEDIA REFERENCE CONTRACT PASS", b"HISTORY IMPORT CONTRACT PASS",
                    b"OLDER REQUEST CONTRACT PASS", b"DIRECT SEND CONTRACT PASS",
                    b"OUTBOUND LARGE CONTRACT PASS", b"FILE FORMATS CONTRACT PASS",
                    b"P68 ARCHIVE PERSISTENCE CONTRACT PASS", b"DISK UPLOAD CONTRACT PASS",
                    b"FILE ABI CONTRACT PASS", b"PERSONAL HISTORY CONTRACT PASS"]
            lines = result.stdout.splitlines()
            if any(lines.count(marker) != 1 for marker in expected):
                raise RuntimeError("Missing or repeated cumulative qualification markers")
        print(f"PASS: {a.mode} offline canary returned 0 (not full application acceptance)", flush=True)
    if a.mode in ("p15-crash", "p2-release", "p2-thin", "p3-abi"):
        finished = False
        pids = [resume[1].encode()] if resume else []
        values = {"LAST WIRE COUNTER": int(resume[2]), "LEASE CEILING": int(resume[3])} if resume else {}
        metric_rows = {}
        dbfiles = [tmp + "/p12-restart.sqlite" + suffix for suffix in ("", "-wal", "-shm", "-journal")]
        files = dbfiles + [tmp + "/p12-consumed.bin"]
        def disk_snapshot(label):
            total = 0
            try:
                for f in files:
                    result = remote(f"if test -f {q(f)}; then LC_ALL=C ls -ln {q(f)}; else echo MISSING; fi",
                                    timeout=15, check=True, capture_output=True)
                    line = result.stdout.strip()
                    if line == b"MISSING":
                        continue
                    fields = line.split()
                    if len(fields) < 6 or not fields[0].startswith(b"-") or not fields[4].isdigit():
                        raise ValueError("unrecognized ls metadata")
                    total += int(fields[4])
                print(f"P16 DISK {label} logical_bytes={total}", flush=True)
            except (subprocess.SubprocessError, OSError, ValueError):
                print(f"P16 DISK {label} unavailable; continuing qualification", flush=True)
        if resume:
            disk_snapshot("retained-crash")
        print(f"P2 BUILD {a.mode} executable_bytes={len(binary)}", flush=True)
        phases = [
            ("crash", 137, [b"P15 DURABLE RECEIVER PASS 5/5", b"P15 SIGKILL BEGIN"]),
            ("crash-recover", 0, [b"P12 RESTART IDENTITIES AND SESSIONS PASS",
                                 b"P12 RESTART DUPLICATE PASS", b"P15 COUNTER GAP PASS",
                                 b"P12 RESTART BIDIRECTIONAL PASS 2/2",
                                 b"P12 RESTART RECOVER PASS", b"P15 RECOVERY PASS"]),
        ]
        for phase, expected_exit, required in phases[1:] if resume else phases:
            print(f"P15 isolated phase: {phase}", flush=True)
            command = (f"cd {q(tmp)} && unset ZAPFAST_P012 ZAPFAST_P13_RX && umask 077 && "
                       f"HOME={q(tmp)} TMPDIR={q(tmp)} ZAPFAST_P12_RESTART={phase} {q(b)}; "
                       "rc=$?; printf 'P15 WAIT STATUS %s\\n' \"$rc\"; exit \"$rc\"")
            started = time.monotonic()
            outcome = remote("cd / && su mobile -c " + q(command), timeout=120,
                             stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
            elapsed = time.monotonic() - started
            sys.stdout.buffer.write(outcome.stdout)
            sys.stdout.flush()
            print(f"P16 WALL {phase} seconds={elapsed:.3f}", flush=True)
            print(f"P15 {phase} exit={outcome.returncode}", flush=True)
            lines = outcome.stdout.splitlines()
            pid_lines = [m for line in lines if (m := re.fullmatch(rb"P12 RESTART PID ([1-9][0-9]*)", line))]
            status = f"P15 WAIT STATUS {expected_exit}".encode()
            if outcome.returncode != expected_exit or lines.count(status) != 1 or len(pid_lines) != 1 or any(lines.count(m) != 1 for m in required):
                raise RuntimeError(f"P1.5 {phase} did not qualify")
            if phase == "crash" and b"P12 RESTART PREPARE PASS" in lines:
                raise RuntimeError("prepare unexpectedly exited gracefully")
            pids.append(pid_lines[0].group(1))
            for line in lines:
                match = re.fullmatch(rb"P15 (LEASE CEILING|LAST WIRE COUNTER|RESUMED COUNTER) ([0-9]+)", line)
                if match:
                    key = match.group(1).decode()
                    if key in values:
                        raise RuntimeError("repeated counter marker")
                    values[key] = int(match.group(2))
                m = re.fullmatch(rb"P16 METRICS stage=([0-3]) rss_bytes=([0-9]+) peak_rss_bytes=([0-9]+) user_us=([0-9]+) sys_us=([0-9]+)", line)
                if m:
                    stage, rss, peak, user, kernel = map(int, m.groups())
                    key = (phase, stage)
                    if key in metric_rows:
                        raise RuntimeError("repeated resource sample")
                    metric_rows[key] = (rss, peak, user, kernel)
            disk_snapshot(phase)
        if pids[0] == pids[1]:
            raise RuntimeError("expected separate process IDs")
        if not (values["LAST WIRE COUNTER"] < values["LEASE CEILING"] == values["RESUMED COUNTER"]):
            raise RuntimeError("counter lease boundary mismatch")
        print("PASS: P1.5 SIGKILL and durable lease recovery" + (" (crash evidence from prior operator transcript)" if resume else ""), flush=True)
        required_metrics = {("crash", 0), ("crash", 1), ("crash", 2),
                            ("crash-recover", 0), ("crash-recover", 3)}
        if required_metrics.issubset(metric_rows) and all(metric_rows[k][0] > 0 for k in required_metrics):
            idle_start, idle_end = metric_rows[("crash", 1)], metric_rows[("crash", 2)]
            cpu_us = (idle_end[2] + idle_end[3]) - (idle_start[2] + idle_start[3])
            print(f"P16 IDLE CPU delta_us={cpu_us} nominal_window_s=2", flush=True)
            print("PASS: P1.6 offline resource samples collected", flush=True)
        else:
            print("P16 resource sampling incomplete; crash result remains independent", flush=True)
        if a.mode in ("p2-release", "p2-thin", "p3-abi"):
            if not required_metrics.issubset(metric_rows) or not all(metric_rows[k][0] > 0 for k in required_metrics):
                raise RuntimeError("release resource comparison incomplete")
            print({"p2-release": "PASS: P2.1 release offline qualification", "p2-thin": "PASS: P2.2 Thin LTO offline qualification", "p3-abi": "PASS: P3.1 core offline regressions"}[a.mode], flush=True)
        if resume:
            print(f"Recovered synthetic fixture retained for audit: {d}; do not rerun recovery on advanced state.", flush=True)
        else:
            remote("rm -f " + " ".join(q(f) for f in files), timeout=15, check=True)
        finished = True
    if a.mode == "p3-abi":
        finished = False
        command = (f"cd {q(tmp)} && unset ZAPFAST_P012 ZAPFAST_P13_RX ZAPFAST_P12_RESTART && umask 077 && "
                   f"HOME={q(tmp)} TMPDIR={q(tmp)} ZAPFAST_P3_ABI=1 {q(b)}")
        outcome = remote("cd / && su mobile -c " + q(command), timeout=240,
                         stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        sys.stdout.buffer.write(outcome.stdout)
        sys.stdout.flush()
        print(f"P31 device_exit={outcome.returncode}", flush=True)
        required = [b"P31 ABI LAYOUT AND INPUT PASS",
                    b"P31 BOUNDED QUEUE AND CANCELLATION PASS",
                    b"P31 EXISTING DATABASE REFUSAL PASS",
                    b"P31 MAIN THREAD POLLING PASS", b"P31 PASS"]
        required += [f"P31 LIFECYCLE PASS cycle={i}".encode() for i in range(3)]
        lines = outcome.stdout.splitlines()
        if outcome.returncode != 0 or any(lines.count(m) != 1 for m in required):
            raise RuntimeError("P3.1 native ABI not qualified")
        files = [f"{tmp}/p3-abi-{i}.sqlite{suffix}" for i in range(3)
                 for suffix in ("", "-wal", "-shm", "-journal")]
        remote("rm -f " + " ".join(q(f) for f in files), timeout=15, check=True)
        finished = True
        print("PASS: P3.1 native Rust/Objective-C offline ABI", flush=True)
    if a.mode == "p12-restart":
        finished = False
        pids = []
        for phase, required in [
            ("prepare", [b"P12 RESTART PREPARE PASS"]),
            ("recover", [b"P12 RESTART IDENTITIES AND SESSIONS PASS",
                         b"P12 RESTART DUPLICATE PASS",
                         b"P12 RESTART BIDIRECTIONAL PASS 2/2",
                         b"P12 RESTART RECOVER PASS"]),
        ]:
            print(f"P12 independent process: {phase}", flush=True)
            cmd = (f"cd {q(tmp)} && unset ZAPFAST_P012 && umask 077 && "
                   f"HOME={q(tmp)} TMPDIR={q(tmp)} ZAPFAST_P12_RESTART={phase} {q(b)}")
            outcome = remote("cd / && su mobile -c " + q(cmd),
                             timeout=120, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
            sys.stdout.buffer.write(outcome.stdout)
            sys.stdout.flush()
            print(f"P12 {phase} exit={outcome.returncode}", flush=True)
            lines = outcome.stdout.splitlines()
            pid_lines = [m for line in lines if (m := re.fullmatch(rb"P12 RESTART PID ([1-9][0-9]*)", line))]
            if outcome.returncode != 0 or len(pid_lines) != 1 or any(lines.count(m) != 1 for m in required):
                raise RuntimeError(f"P1.2 {phase} did not qualify")
            pids.append(pid_lines[0].group(1))
        if pids[0] == pids[1]:
            raise RuntimeError("expected separate process IDs")
        # No recursive deletion, only files created by the two offline phases.
        files = [tmp + "/p12-restart.sqlite" + suffix for suffix in ("", "-wal", "-shm", "-journal")]
        files.append(tmp + "/p12-consumed.bin")
        remote("rm -f " + " ".join(q(f) for f in files), timeout=15, check=True)
        finished = True
        print("PASS: P1.2 separate-process identity and Signal session recovery", flush=True)
    if a.mode in ("p13-rx", "p14-reconnect"):
        old = prior + "/scratch"
        db = old + "/p012-private.sqlite"
        # Require the known prior diagnostic executable and a non-symlink
        # directory/database. Never copy session data off device.
        check = " && ".join(
            [f"test -d {q(prior)}", f"test ! -L {q(prior)}",
             f"test -d {q(old)}", f"test ! -L {q(old)}",
             f"test -f {q(db)}", f"test ! -L {q(db)}",
             f"test -f {q(prior + '/probe')}", f"test ! -L {q(prior + '/probe')}"]
            + [f"test ! -L {q(db + suffix)}" for suffix in ("-wal", "-shm", "-journal")]
        )
        remote(check, timeout=15, check=True)
        old_binary = remote(f"cat {q(prior + '/probe')}", capture_output=True, timeout=180, check=True).stdout
        if hashlib.sha256(old_binary).hexdigest() != "7a1568ac628c7368fbb5ba8c7345f2df29df64937d45ead6e250e40951e5b21d":
            raise RuntimeError("previous diagnostic executable identity mismatch")
        del old_binary
        reconnect = a.mode == "p14-reconnect"
        rx_mode = "reconnect" if reconnect else "1"
        live = (f"cd {q(old)} && unset ZAPFAST_P012 ZAPFAST_P12_RESTART && umask 077 && "
                f"TMPDIR={q(old)} HOME={q(old)} ZAPFAST_P13_RX={rx_mode} {q(b)}")
        cmd = ["timeout", "660s" if reconnect else "340s", *ssh, "cd / && su mobile -c " + q(live)]
        allowed = {"P13 RX CONNECTING", "P13 RX AUTHENTICATED", "P13 RX AUTH FAIL",
                   "P13 RX READY", "P13 RX STORE FAIL", "P13 RX BUILD FAIL",
                   "P13 RX SHUTDOWN FAIL", "P13 RX SHUTDOWN PASS",
                   "P13 RX MATCH NOT OBSERVED", "P13 RX PASS",
                   "P14 BEFORE PASS", "P14 TRANSPORT CUT BEGIN", "P14 DISCONNECTED PASS",
                   "P14 NEW TRANSPORT PASS", "P14 REAUTHENTICATED PASS", "P14 RECONNECT FAIL",
                   "P14 AFTER READY", "P14 AFTER PASS", "P14 PASS"}
        seen = set()
        finished = False
        with subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              stderr=subprocess.STDOUT, text=True, errors="replace", bufsize=1) as proc:
            proc.stdin.write(challenge + "\n")
            proc.stdin.flush()
            proc.stdin.close()
            for line in proc.stdout:
                line = line.rstrip("\r\n")
                if line in allowed:
                    seen.add(line)
                    print(line, flush=True)
                    if line == "P13 RX READY":
                        print("Send ONLY this text from your phone in your own WhatsApp chat:", flush=True)
                        print("ZFL-" + challenge, flush=True)
                    elif line == "P14 AFTER READY":
                        print("Reconnected. Send ONLY this second text in your own chat:", flush=True)
                        print("ZFL-" + challenge + "-B", flush=True)
                elif re.fullmatch(r"P14 RECONNECT MS [0-9]+", line):
                    print(line, flush=True)
                elif re.fullmatch(r"P13 RX COUNT (decoded|own_chat|own_from_me|exact_any|exact_own|own_filtered|enc_fail|own_enc_fail|decrypted_enc|own_decrypted_enc) [0-9]+", line):
                    print(line, flush=True)
            rc = proc.wait()
        finished = "P13 RX SHUTDOWN PASS" in seen
        print(f"P13 RX exit={rc}", flush=True)
        print("Existing private session remains on device; unlink after test.", flush=True)
        required = {"P13 RX AUTHENTICATED", "P13 RX READY", "P13 RX SHUTDOWN PASS"}
        if reconnect:
            required.update({"P14 BEFORE PASS", "P14 TRANSPORT CUT BEGIN", "P14 DISCONNECTED PASS",
                             "P14 NEW TRANSPORT PASS", "P14 REAUTHENTICATED PASS", "P14 AFTER READY",
                             "P14 AFTER PASS", "P14 PASS"})
        else:
            required.add("P13 RX PASS")
        if rc != 0 or not required.issubset(seen):
            raise RuntimeError("Live diagnostic not qualified; inspect aggregate counts")
        print("PASS: P1.4 automatic reconnect and inbound before/after" if reconnect else
              "PASS: P1.3 live inbound self-chat", flush=True)
    if a.mode == "p13-self":
        finished = False
        live = (f"cd {q(tmp)} && unset ZAPFAST_P12_RESTART && umask 077 && "
                f"TMPDIR={q(tmp)} HOME={q(tmp)} ZAPFAST_P012=self {q(b)}")
        cmd = ["timeout", "560s", *ssh, "cd / && su mobile -c " + q(live)]
        allowed = {"P012 CONNECTING", "P012 AUTHENTICATED", "P012 AUTH FAIL",
                   "P012 AUTH TIMEOUT", "P012 AUTH NEGATIVE", "P012 CODE REQUEST FAIL",
                   "P012 STORE FAIL", "P012 BUILD FAIL", "P012 SHUTDOWN FAIL", "P012 SHUTDOWN PASS",
                   "P13 SEND BEGIN", "P13 SEND RETURN PASS", "P13 PHONE REPLY REQUIRED",
                   "P13 SEND FAIL", "P13 OWN IDENTITY FAIL", "P13 SERVER NACK",
                   "P13 SERVER ACK PASS", "P13 SERVER ACK NOT OBSERVED",
                   "P13 INBOUND PASS", "P13 INBOUND NOT OBSERVED",
                   "P13 DELIVERY PASS", "P13 DELIVERY NOT OBSERVED",
                   "P13 READ EVENT OBSERVED", "P13 READ NOT OBSERVED", "P13 SELF CHAT PASS"}
        seen = set()
        with subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              stderr=subprocess.STDOUT, text=True, errors="replace", bufsize=1) as proc:
            proc.stdin.write(phone + "\n" + challenge + "\n")
            proc.stdin.flush()
            phone = challenge = None
            proc.stdin.close()
            for line in proc.stdout:
                line = line.rstrip("\r\n")
                if line.startswith("P012 PRIVATE_CODE "):
                    code = line.removeprefix("P012 PRIVATE_CODE ")
                    if re.fullmatch(r"[1-9ABCDEFGHJKLMNPQRSTVWXYZ]{8}", code):
                        print("Private pairing code: " + code[:4] + "-" + code[4:], flush=True)
                        print("WhatsApp > Linked devices > Link a device > Link with phone number instead.", flush=True)
                elif re.fullmatch(r"P012 CODE TTL [0-9]+", line):
                    print(line, flush=True)
                elif line in allowed:
                    seen.add(line)
                    print(line, flush=True)
                    if line == "P13 PHONE REPLY REQUIRED":
                        print("Open your own WhatsApp chat on the phone and manually send exactly the reply requested in the iPad test message.", flush=True)
            rc = proc.wait()
        print(f"P13 self exit={rc}", flush=True)
        required = {"P012 AUTHENTICATED", "P012 SHUTDOWN PASS", "P13 SEND RETURN PASS",
                    "P13 SERVER ACK PASS", "P13 INBOUND PASS", "P13 SELF CHAT PASS"}
        if rc != 0 or not required.issubset(seen):
            raise RuntimeError("P1.3 self-chat did not fully qualify; do not retry blindly")
        finished = True
        print("PASS: P1.3 live self-chat send, server ack and inbound", flush=True)
        print("Unlink the diagnostic device from WhatsApp. Delivery/read events are reported separately.", flush=True)
    if a.mode == "p012-code":
        finished = False
        for phase in ("code", "resume"):
            live = (f"cd {q(tmp)} && umask 077 && TMPDIR={q(tmp)} HOME={q(tmp)} "
                    f"ZAPFAST_P012={phase} {q(b)}")
            cmd = ["timeout", "360s", *ssh, "cd / && su mobile -c " + q(live)]
            allowed = {"P012 CONNECTING", "P012 AUTHENTICATED", "P012 AUTH FAIL",
                       "P012 AUTH TIMEOUT", "P012 AUTH NEGATIVE", "P012 CODE REQUEST FAIL",
                       "P012 STORE FAIL", "P012 BUILD FAIL", "P012 SHUTDOWN FAIL",
                       "P012 SHUTDOWN PASS", "P012 PAIR PASS", "P012 RESUME PASS"}
            seen = set()
            with subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  stderr=subprocess.STDOUT, text=True, errors="replace", bufsize=1) as proc:
                if phase == "code":
                    proc.stdin.write(phone + "\n")
                    proc.stdin.flush()
                    phone = None
                proc.stdin.close()
                for line in proc.stdout:
                    line = line.rstrip("\r\n")
                    if phase == "code" and line.startswith("P012 PRIVATE_CODE "):
                        code = line.removeprefix("P012 PRIVATE_CODE ")
                        if re.fullmatch(r"[1-9ABCDEFGHJKLMNPQRSTVWXYZ]{8}", code):
                            print("Private pairing code: " + code[:4] + "-" + code[4:], flush=True)
                            print("Enter in WhatsApp > Linked devices > Link a device > Link with phone number instead.", flush=True)
                    elif re.fullmatch(r"P012 CODE TTL [0-9]+", line):
                        print(line, flush=True)
                    elif line in allowed:
                        seen.add(line)
                        print(line, flush=True)
                rc = proc.wait()
            label = "PAIR" if phase == "code" else "RESUME"
            print(f"P012 {phase} exit={rc}", flush=True)
            required = {"P012 AUTHENTICATED", "P012 SHUTDOWN PASS", f"P012 {label} PASS"}
            if rc != 0 or not required.issubset(seen):
                raise RuntimeError(f"P0.12 {phase} did not qualify")
        finished = True
        print("PASS: P012 pair and fresh-process resume", flush=True)
        print("Unlink the diagnostic device from the dedicated phone account.", flush=True)
    if a.mode == "p012-live":
        finished = False
        # Both invocations share only this fresh 0700 scratch directory.
        # Raw QR payload travels only over SSH and stdin of local qrencode.
        # No raw upstream logs, QR payloads or account identifiers are printed.
        qr_server = http.server.ThreadingHTTPServer(("127.0.0.1", 8765), PrivateQRHandler)
        qr_thread = threading.Thread(target=qr_server.serve_forever, daemon=True)
        qr_thread.start()
        print("Private browser QR (SSH tunnel required):", flush=True)
        print("http://127.0.0.1:8765" + qr_path, flush=True)
        print("Open this URL in your computer browser. Scan with the dedicated account.", flush=True)
        for phase in ("pair", "resume"):
            live = (f"cd {q(tmp)} && umask 077 && TMPDIR={q(tmp)} HOME={q(tmp)} "
                    f"ZAPFAST_P012={phase} {q(b)}")
            cmd = ["timeout", "270s", *ssh, "cd / && su mobile -c " + q(live)]
            allowed = {"P012 CONNECTING", "P012 AUTHENTICATED", "P012 AUTH FAIL",
                       "P012 STORE FAIL", "P012 BUILD FAIL", "P012 SHUTDOWN FAIL",
                       "P012 SHUTDOWN PASS", "P012 PAIR PASS", "P012 RESUME PASS"}
            seen = set()
            with subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                  text=True, errors="replace", bufsize=1) as proc:
                for line in proc.stdout:
                    line = line.rstrip("\r\n")
                    if phase == "pair" and line.startswith("P012 PRIVATE_QR "):
                        payload = line.removeprefix("P012 PRIVATE_QR ")
                        if 0 < len(payload) <= 4096:
                            qr_png = subprocess.run(
                                ["qrencode", "-t", "PNG", "-s", "8", "-m", "4", "-o", "-"],
                                input=payload.encode(), stdout=subprocess.PIPE,
                                stderr=subprocess.DEVNULL, check=True, timeout=5).stdout
                            assert qr_png.startswith(b"\x89PNG\r\n\x1a\n")
                            print("P012 QR READY (browser refreshed automatically)", flush=True)
                    elif line in allowed:
                        if line in ("P012 AUTHENTICATED", "P012 AUTH FAIL", "P012 SHUTDOWN FAIL"):
                            qr_png = None
                        seen.add(line)
                        print(line, flush=True)
                rc = proc.wait()
            qr_png = None
            print(f"P012 {phase} exit={rc}", flush=True)
            required = {"P012 AUTHENTICATED", "P012 SHUTDOWN PASS", f"P012 {phase.upper()} PASS"}
            if rc != 0 or not required.issubset(seen):
                raise RuntimeError(f"P0.12 {phase} did not qualify")
        finished = True
        print("PASS: P012 pair and fresh-process resume", flush=True)
        print("Unlink the diagnostic device from the dedicated phone account.", flush=True)
        print(f"Private test database retained at {tmp}/p012-private.sqlite; do not upload it.", flush=True)
finally:
    qr_png = None
    if qr_server is not None:
        if qr_thread is not None and qr_thread.is_alive():
            qr_server.shutdown()
        qr_server.server_close()
    if created and a.mode in ("p012-live", "p012-code", "p13-self"):
        print(f"Private diagnostic directory retained: {d}; unlink on phone before deleting it.", file=sys.stderr)
    elif created and finished:
        # Only the unique probe files; never recursively delete device data.
        c = remote(f"rm -f {q(b)}; rmdir {q(tmp)} {q(d)}", timeout=15)
        if c.returncode:
            print(f"Temporary diagnostics remain: {d}", file=sys.stderr)
    elif created:
        print(f"Probe not confirmed stopped; temporary diagnostics retained: {d}", file=sys.stderr)
