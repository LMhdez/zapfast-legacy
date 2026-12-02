#!/usr/bin/env python3
"""Read the target OS's description of error 3; no app launch or system change."""
import argparse, hashlib, io, json, plistlib, re, secrets, shlex, struct, subprocess, zipfile
p=argparse.ArgumentParser()
p.add_argument("ssh_args",nargs=argparse.REMAINDER)
a=p.parse_args()
ssh=a.ssh_args[1:] if a.ssh_args and a.ssh_args[0]=="--" else a.ssh_args
if not ssh:p.error("provide SSH arguments after --")
RUN=46932978615
HEAD="7aefebaab69d86ec6619ab72df06ec2ddd8f3883"
def require(ok,msg):
    if not ok:raise RuntimeError(msg)
def sha(b):return hashlib.sha256(b).hexdigest()
def gh(path):return subprocess.check_output(["gh","api","repos/LMhdez/zapfast-legacy/"+path],timeout=90)
def get(path):return json.loads(gh(path))
def remote(command,**kw):return subprocess.run(["ssh",*ssh,command],timeout=30,**kw)
def read(command):return remote(command,check=True,capture_output=True).stdout
q=shlex.quote
run=get(f"actions/runs/{RUN}")
require(run["head_sha"]==HEAD and run["path"]==".github/workflows/zapfast-launch-error.yml" and run["status"]=="completed" and run["conclusion"]=="success","decoder CI not qualified")
arts=[a for a in get(f"actions/runs/{RUN}/artifacts")["artifacts"] if a["name"]=="zapfast-launch-error" and not a["expired"]]
require(len(arts)==1,"expected one artifact")
art=arts[0]
require(0<art["size_in_bytes"]<=4*1024*1024 and re.fullmatch(r"sha256:[0-9a-f]{64}",art["digest"]),"invalid archive metadata")
archive=gh(f"actions/artifacts/{art['id']}/zip")
require(sha(archive)==art["digest"][7:],"archive checksum mismatch")
with zipfile.ZipFile(io.BytesIO(archive)) as z:
    require(0<z.getinfo("ZFLError").file_size<=1024*1024,"invalid executable size")
    b=z.read("ZFLError")
    require(z.read("SHA256SUMS").decode().split()==[sha(b),"ZFLError"],"executable checksum mismatch")
require(len(b)>=28 and struct.unpack_from("<4I",b)==(0xfeedface,12,9,2),"not ARMv7 executable")
require(read("/usr/sbin/sysctl -n hw.machine 2>/dev/null || sysctl -n hw.machine").strip()==b"iPad2,4","unexpected device")
require(plistlib.loads(read("cat /System/Library/CoreServices/SystemVersion.plist"))["ProductVersion"]=="9.3.5","unexpected iOS")
root="/private/var/tmp/zfl-error-"+secrets.token_hex(12)
exe=root+"/ZFLError"
remote(f"umask 077; mkdir {q(root)} && chmod 0711 {q(root)}",check=True)
try:
    remote(f"umask 077; cat > {q(exe)} && chmod 0555 {q(exe)}",input=b,check=True)
    require(sha(read("cat "+q(exe)))==sha(b),"transfer mismatch")
    print(f"Verified decoder run={RUN} artifact={art['id']} SHA256={sha(b)}",flush=True)
    remote("su mobile -c "+q(q(exe)),check=True)
finally:
    remote(f"rm -f {q(exe)}; rmdir {q(root)}",check=True)
