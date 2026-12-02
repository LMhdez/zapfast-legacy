#!/usr/bin/env python3
"""Temporary display-sleep request; no persistent device changes."""
import hashlib, io, json, plistlib, re, secrets, shlex, struct, subprocess, zipfile

REPO="LMhdez/zapfast-legacy"
HEAD="2cd8d6fbce146d7d29905f576c3649ee07c5e7c8"
SSH=["ssh","-T","-p","22","-i",__import__("os").path.expanduser("~/.ssh/ipad2-revival"),"-o","IdentitiesOnly=yes","-o","HostKeyAlgorithms=+ssh-rsa","-o","HostKeyAlias=[192.168.1.76]:2222","-o","StrictHostKeyChecking=yes","-o","BatchMode=yes","-o","ConnectTimeout=10","root@192.168.1.76"]
def require(ok,msg):
    if not ok: raise SystemExit(msg)
def gh(path):
    return subprocess.check_output(["gh","api","repos/"+REPO+"/"+path],timeout=90)
def get(path): return json.loads(gh(path))
def sha(b): return hashlib.sha256(b).hexdigest()
def remote(cmd,**kw): return subprocess.run(SSH+[cmd],timeout=30,**kw)
def read(cmd): return remote(cmd,check=True,capture_output=True).stdout
runs=json.loads(subprocess.check_output(["gh","run","list","-R",REPO,"-w","zapfast-display-sleep.yml","-L","20","--json","databaseId,headSha,status,conclusion"],timeout=30))
runs=[x for x in runs if x["headSha"]==HEAD and x["status"]=="completed" and x["conclusion"]=="success"]
require(runs,"No successful exact workflow run")
run=runs[0]["databaseId"]
meta=get(f"actions/runs/{run}")
require(meta["head_sha"]==HEAD and meta["head_branch"]=="main" and meta["path"]==".github/workflows/zapfast-display-sleep.yml" and meta["conclusion"]=="success","Run identity mismatch")
jobs=get(f"actions/runs/{run}/jobs")["jobs"]
require(any(x["name"]=="launcher" and x["conclusion"]=="success" for x in jobs),"Build job not successful")
arts=[x for x in get(f"actions/runs/{run}/artifacts")["artifacts"] if x["name"]=="zapfast-display-sleep" and not x["expired"]]
require(len(arts)==1,"Expected one artifact")
a=arts[0]
require(0<a["size_in_bytes"]<=4*1024*1024 and re.fullmatch(r"sha256:[0-9a-f]{64}",a.get("digest","")),"Invalid artifact metadata")
archive=gh(f"actions/artifacts/{a['id']}/zip")
require(sha(archive)==a["digest"][7:],"Archive digest mismatch")
with zipfile.ZipFile(io.BytesIO(archive)) as z:
    require(0<z.getinfo("ZFLSleep").file_size<=1024*1024,"Unexpected binary size")
    b=z.read("ZFLSleep")
    require(z.read("SHA256SUMS").decode().split()==[sha(b),"ZFLSleep"],"Binary digest mismatch")
    require(plistlib.loads(z.read("signed-entitlements.plist"))=={"com.apple.springboard.lockDevice":True},"Unexpected entitlement")
require(len(b)>=28 and struct.unpack_from("<4I",b)==(0xfeedface,12,9,2),"Unexpected executable format")
print(f"Verified run={run} artifact={a['id']} SHA256={sha(b)}",flush=True)
require(read("sysctl -n hw.machine").strip()==b"iPad2,4","Unexpected device")
require(plistlib.loads(read("cat /System/Library/CoreServices/SystemVersion.plist")).get("ProductVersion")=="9.3.5","Unexpected iOS")
root="/private/var/tmp/zfl-sleep-"+secrets.token_hex(12)
exe=root+"/ZFLSleep"
q=shlex.quote
remote(f"umask 077; mkdir {q(root)} && chmod 0711 {q(root)}",check=True)
try:
    remote(f"umask 077; cat > {q(exe)} && chmod 0555 {q(exe)}",input=b,check=True)
    require(sha(read("cat "+q(exe)))==sha(b),"Transfer mismatch")
    result=remote("cd /; su mobile -c "+q(exe))
    print("Helper exit:",result.returncode,flush=True)
    remote("echo SSH_OK",check=True)
finally:
    remote(f"rm -f {q(exe)}; rmdir {q(root)}",check=True)
require(result.returncode==0,"Display blank event not qualified")
print("PASS: helper observed notification; persistent screen state not independently verified")
