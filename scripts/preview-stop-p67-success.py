#!/usr/bin/env python3
"""Stop only the observed offline CI 32 successful Keychain diagnostic process. No installation or wake."""
import hashlib, io, os, plistlib, re, shlex, subprocess, tarfile
APP="ZapFastPreview"
BID="com.lmhdez.zapfast-legacy.preview"
EXPECTED="f9cdd0c83993091d4b591bbd5458d16b80105aa3a455f1aba984854a7ec4202f"
PID=7472
STARTED=1796254693.1650891
NONCE="3accc9a366b844d42b3592e2cdb6a3d3"
SSH=["ssh","-T","-p","22","-i",os.path.expanduser("~/.ssh/ipad2-revival"),"-o","IdentitiesOnly=yes","-o","HostKeyAlgorithms=+ssh-rsa","-o","HostKeyAlias=[192.168.1.76]:2222","-o","StrictHostKeyChecking=yes","-o","BatchMode=yes","-o","ConnectTimeout=10","root@192.168.1.76"]
q=shlex.quote

def require(ok,msg):
    if not ok: raise RuntimeError(msg)
def sha(b): return hashlib.sha256(b).hexdigest()
def remote(cmd,**kw): return subprocess.run(SSH+[cmd],**kw)
def read(cmd,timeout=60): return remote(cmd,capture_output=True,check=True,timeout=timeout).stdout
def records(cmd):
    with tarfile.open(fileobj=io.BytesIO(read(cmd)),mode="r:") as t:
        for m in t:
            if m.isfile():
                require(0<m.size<=1024*1024,"invalid metadata size")
                yield m.name,plistlib.loads(t.extractfile(m).read())
def inventory():
    bundles=[];roots=[]
    for name,d in records("cd / && tar -cf - private/var/containers/Bundle/Application/*/*.app/Info.plist Applications/*.app/Info.plist"):
        if d.get("CFBundleIdentifier")==BID:
            require(re.fullmatch(r"private/var/containers/Bundle/Application/[0-9A-Fa-f-]+/ZapFastPreview\.app/Info\.plist",name),"bundle path mismatch")
            require(d.get("CFBundleExecutable")==APP and d.get("CFBundleVersion")=="1","bundle identity mismatch")
            bundles.append("/"+name.rsplit("/",1)[0])
    for name,d in records("cd / && tar -cf - private/var/mobile/Containers/Data/Application/*/.com.apple.mobile_container_manager.metadata.plist"):
        if d.get("MCMMetadataIdentifier")==BID:
            require(re.fullmatch(r"private/var/mobile/Containers/Data/Application/[0-9A-Fa-f-]+/\.com\.apple\.mobile_container_manager\.metadata\.plist",name),"container path mismatch")
            roots.append("/"+name.rsplit("/",1)[0])
    require(len(bundles)==len(roots)==1,"bundle or data container not unique")
    return bundles[0],roots[0]
def stopped():
    for cmd in ("ps ax -o pid,stat,comm","ps -ax -o pid,stat,comm","ps -A -o pid,stat,comm"):
        try: lines=read(cmd,15).decode(errors="replace").splitlines()
        except subprocess.CalledProcessError: continue
        rows=[line.strip().split(None,2) for line in lines]
        rows=[r for r in rows if len(r)==3 and r[0].isdigit()]
        if rows:
            require(not any(r[2].rsplit("/",1)[-1]==APP for r in rows),"Preview process present; no automatic stop")
            return
    raise RuntimeError("process inventory unavailable")
def empty_session(root):
    path=q(root+"/Library/Application Support/ZapFastSession")
    require(read(f'if test -L {path}; then exit 31; elif test -d {path}; then entries=$(ls -A {path}) || exit 32; test -z "$entries"; else test ! -e {path}; fi && echo EMPTY',15).strip()==b"EMPTY","session directory not empty")
def no_request(root):
    path=q(root+"/Documents/zfl-qualification-request.plist")
    require(read(f"test ! -e {path} && test ! -L {path} && echo ABSENT",15).strip()==b"ABSENT","pending diagnostic request")
def aggregate_report(root):
    path=q(root+"/Documents/zfl-preview-report.plist")
    raw=read(f"if test -L {path}; then exit 31; elif test -f {path}; then cat {path}; else exit 32; fi",15)
    require(0<len(raw)<=32768,"invalid report size")
    d=plistlib.loads(raw)
    require(isinstance(d,dict) and d.get("active") is False,"Preview not reported inactive")
    require(all(type(d.get(k)) is int and d[k]==0 for k in ("connected","submitted","inbound_text","inbound_media","server_ack","server_nack","receipt_events","errors")),"unexpected activity")
    return sha(raw)

def main():
    require(read("sysctl -n hw.machine",15).strip()==b"iPad2,4","wrong device")
    require(plistlib.loads(read("cat /System/Library/CoreServices/SystemVersion.plist",15))["ProductVersion"]=="9.3.5","wrong OS")
    bundle,data=inventory()
    executable=bundle+"/"+APP
    require(sha(read("cat "+q(executable),120))==EXPECTED,"unexpected installed executable")
    empty_session(data);no_request(data)
    report_hash=aggregate_report(data)
    d=plistlib.loads(read("cat "+q(data+"/Documents/zfl-preview-report.plist"),15))
    require(d.get("launch_pid")==PID and type(d.get("started_at")) in (float,int) and abs(d["started_at"]-STARTED)<0.001,"not the observed Keychain launch")
    detail=q(data+"/Documents/zfl-keychain-report.plist")
    raw=read(f"test ! -L {detail} && test -f {detail} && cat {detail}",15)
    require(0<len(raw)<=32768,"invalid Keychain report size")
    p=plistlib.loads(raw)
    require(p.get("launch_pid")==PID and p.get("request_nonce")==NONCE and p.get("result")=="PASS","not the observed successful Keychain test")
    require(all(p.get(k) is True for k in ("creation_attempted","created","cleanup","roundtrip_equal")),"Keychain lifecycle incomplete")
    require(all(type(p.get(k)) is int and p[k]==v for k,v in (("missing_status",-25300),("create_status",0),("open_status",0),("duplicate_status",-25299),("delete_status",0),("after_delete_status",-25300))),"Keychain statuses not qualified")
    paging=q(data+"/Documents/zfl-demo-report.plist")
    prior=read(f"test ! -L {paging} && test -f {paging} && cat {paging}",15)
    require(0<len(prior)<=32768,"invalid paging report size")
    prev=plistlib.loads(prior)
    require(prev.get("launch_pid")==6516 and prev.get("request_nonce")=="bf148201c2471d134eeb069d5e55f154" and prev.get("result")=="PASS" and prev.get("closed") is True and prev.get("rows_after_close")==0,"prior paging report not qualified")
    # If iOS already reclaimed the process, do not signal anything.
    existing=remote(f"ps -p {PID} -o pid,user,stat,comm",capture_output=True,timeout=15)
    if existing.returncode!=0:
        stopped()
        print("PASS: Preview already stopped; no signal or screen action")
        return
    session=q(data+"/Library/Application Support/ZapFastSession")
    request=q(data+"/Documents/zfl-qualification-request.plist")
    command=f"""set -e
test ! -L {session}
if test -d {session}; then
    entries=$(ls -A {session}) || exit 32
    test -z "$entries"
else
    test ! -e {session}
fi
test ! -e {request}
test ! -L {request}
set -- $(ps -p {PID} -o pid,user,stat,comm)
test "$#" -eq 8
test "$5" = "{PID}"
test "$6" = mobile
case "$8" in {q(executable)}|{q(executable.removeprefix("/private"))}) ;; *) exit 33 ;; esac
echo "PASS: exact successful Keychain diagnostic process identified"
kill -TERM {PID}
for i in 1 2 3 4 5 6 7 8 9 10; do
    if ! kill -0 {PID} 2>/dev/null; then exit 0; fi
    sleep 1
done
exit 34
"""
    remote(command,timeout=30,check=True)
    stopped();empty_session(data);no_request(data)
    require(aggregate_report(data)==report_hash,"offline report changed on stop")
    require(read("cat "+detail,15)==raw,"Keychain report changed on stop")
    require(read("cat "+paging,15)==prior,"paging report changed on stop")
    print("PASS: Preview stopped; all three reports retained; no installation or screen action")
if __name__=="__main__":
    main()
