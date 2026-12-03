#!/usr/bin/env python3
"""Explicit guarded stop of the exact accepted P6.8 reopen process.
No launch, installation, request write, fixture read or Keychain operation.
"""
import argparse, ast, hashlib, json, math, plistlib, re, runpy
from pathlib import Path
BASE=Path(__file__).parent
p=argparse.ArgumentParser()
p.add_argument("--stop",action="store_true",required=True)
p.parse_args()
def pinned(name,digest):
    path=BASE/name
    raw=path.read_bytes()
    if hashlib.sha1(b"blob "+str(len(raw)).encode()+b"\0"+raw).hexdigest()!=digest:
        raise RuntimeError("local helper blob mismatch")
    return path,raw
installer,_=pinned("preview-install-p68.py","e364823878c60e256e6e23a291575e39528ca7e2")
_,raw=pinned("preview-diagnostic-p68.py","44be7f3e408c30e8d3c4b0553c8424e5d6b5baab")
v=runpy.run_path(str(installer))
require,read,sha,q=(v[k] for k in ("require","read","sha","q"))
remote=v["remote"]
# Reuse only the audited pure parsing and reporting predicates, not runner
# top-level code (which would launch the app).
names={"parse_metadata","exact_int","correlated","passed"}
defs=[n for n in ast.parse(raw).body if isinstance(n,ast.FunctionDef) and n.name in names]
require(len(defs)==len(names),"helper definitions missing")
ns={"require":require,"re":re,"math":math}
exec(compile(ast.Module(body=defs,type_ignores=[]),"pure-contracts","exec"),ns)
require(read("sysctl -n hw.machine",15).strip()==b"iPad2,4","wrong device")
require(plistlib.loads(read("cat /System/Library/CoreServices/SystemVersion.plist",15))["ProductVersion"]=="9.3.5","wrong OS")
bundle,data=v["inventory"]()
require(sha(read("cat "+q(bundle+"/ZapFastPreview"),120))=="97fa1423c2e7359ccbcc1266bcbfb202b967ded077e4732c269b052c61f0ffaf","unexpected executable")
docs=data+"/Documents"
def metadata(path):
    p=q(path)
    return ns["parse_metadata"](read(f"test ! -L {p} && LC_ALL=C ls -ldn {p}",15))
def exists(path):
    p=q(path)
    x=read(f"if test -L {p}; then echo SYMLINK; elif test -e {p}; then echo PRESENT; else echo ABSENT; fi",15).strip()
    require(x in (b"SYMLINK",b"PRESENT",b"ABSENT"),"unknown path state")
    return x.decode()
def report(name):
    path=docs+"/"+name
    state=exists(path)
    if state=="ABSENT":return None,None
    require(state=="PRESENT","unsafe report path")
    kind,mode,links,owner,size=metadata(path)
    require(kind=="-" and links==1 and owner==501 and 0<size<=32768,"unsafe report metadata")
    raw=read("cat "+q(path),15)
    require(len(raw)==size,"report changed during read")
    d=plistlib.loads(raw)
    require(isinstance(d,dict),"invalid report")
    return d,sha(raw)
def processes():
    for cmd in ("ps ax -o pid,stat,comm","ps -ax -o pid,stat,comm","ps -A -o pid,stat,comm"):
        r=remote(cmd,capture_output=True,timeout=15)
        if r.returncode:continue
        rows=[x.strip().split(None,2) for x in r.stdout.decode(errors="replace").splitlines()]
        parsed=[x for x in rows if len(x)==3 and x[0].isdigit()]
        if parsed:return [{"pid":int(x[0]),"state":x[1]} for x in parsed if x[2].rsplit("/",1)[-1]=="ZapFastPreview"]
    return None
def fixture_state():
    path=data+"/Library/Application Support/ZFLPersistenceFixtureV1"
    state=exists(path)
    if state!="PRESENT":return {"state":state}
    meta=metadata(path)
    require(meta[0]=="d","fixture not directory")
    entries=read("LC_ALL=C ls -A "+q(path),15).decode("ascii").splitlines()
    known={"archive-id","fixture.sqlite","fixture.sqlite-journal"}
    out={"state":state,"metadata":meta,"unknown_entries":sum(x not in known for x in entries),"known_entries":{}}
    for name in sorted(known.intersection(entries)):
        item=path+"/"+name
        state=exists(item)
        out["known_entries"][name]={"state":state,"metadata":metadata(item) if state=="PRESENT" else None}
    return out
counters=("connected","submitted","inbound_text","inbound_media","server_ack","server_nack","receipt_events","errors")
fields=("schema","mode","request_nonce","launch_pid","started_at","finished_at","result","stage","cleanup","created","verified_rows","key_status","native_status","delete_status","after_delete_status")
def filtered(d,keys):
    if d is None:return None
    return {k:d[k] for k in keys if k in d and type(d[k]) in (str,int,float,bool)}
before=processes()
agg,aggsha=report("zfl-preview-report.plist")
create,createsha=report("zfl-persistence-create.plist")
reopen,reopensha=report("zfl-persistence-reopen.plist")
recover,recoversha=report("zfl-persistence-recover.plist")
_,paging=report("zfl-demo-report.plist")
_,keychain=report("zfl-keychain-report.plist")
fixture=fixture_state()
session=read(f'if test -L {q(data+"/Library/Application Support/ZapFastSession")}; then echo BLOCKED; elif test -d {q(data+"/Library/Application Support/ZapFastSession")}; then entries=$(ls -A {q(data+"/Library/Application Support/ZapFastSession")}) || exit 32; if test -z "$entries"; then echo EMPTY; else echo BLOCKED; fi; elif test -e {q(data+"/Library/Application Support/ZapFastSession")}; then echo BLOCKED; else echo ABSENT; fi',15).decode().strip()
request=exists(docs+"/zfl-qualification-request.plist")
after=processes()
stable=all(report(name)[1]==digest for name,digest in (("zfl-preview-report.plist",aggsha),("zfl-persistence-create.plist",createsha),("zfl-persistence-reopen.plist",reopensha),("zfl-persistence-recover.plist",recoversha),("zfl-demo-report.plist",paging),("zfl-keychain-report.plist",keychain))) and fixture_state()==fixture
expected={
    "zfl-preview-report.plist":"44fb8666b6ad4259829077a8d0aeec92e73f122a72e2e83c63227ed1ecd0c9b2",
    "zfl-persistence-create.plist":"73bb312e8258fd4863d6573080588abc524c8589d0455f4c5862b952ea3a5d65",
    "zfl-persistence-reopen.plist":"59e8cb8c6a85d84835a95a8be7589d04b696f74ced6f2ac8bc9bdf4d1501960d",
    "zfl-persistence-recover.plist":None,
    "zfl-demo-report.plist":"9b627120e2c03f37503c489510bad470d8b43764d8f307742f890812a0d4851d",
    "zfl-keychain-report.plist":"ce1014c29a1225958a45ef0ab3fb0c890a856133c846098a5a8c39115dd0a73b",
}
require(stable and before==after and before is not None,"unstable evidence")
require(agg and agg.get("active") is False and agg.get("launch_pid")==1497 and agg.get("started_at")==1796281399.35161 and all(ns["exact_int"](agg,k,0) for k in counters),"inactive checkpoint mismatch")
require(agg.get("presentation_contract")==1,"presentation mismatch")
require(create and create.get("launch_pid")==1007 and create.get("request_nonce")=="7298db85c3965e1d7eb4a2152e2a9867" and ns["passed"](create,"persist-create"),"create checkpoint mismatch")
require(reopen and reopen.get("launch_pid")==1497 and reopen.get("request_nonce")=="f1a5f0eb50541a176ed9a34d90f4e44e" and ns["correlated"](reopen,agg,"persist-reopen") and ns["passed"](reopen,"persist-reopen"),"reopen checkpoint mismatch")
def check_state():
    require(all(report(name)[1]==digest for name,digest in expected.items()),"observed report hashes changed")
    require(fixture_state()=={"state":"ABSENT"},"fixture not absent")
    v["empty_session"](data)
    v["no_request"](data)
check_state()
if before:
    require(before==[{"pid":1497,"state":"Ss"}],"unexpected process or state; no signal")
    require(processes()==before,"process changed before stop")
    binary=bundle+"/ZapFastPreview"
    session=q(data+"/Library/Application Support/ZapFastSession")
    request_path=q(docs+"/zfl-qualification-request.plist")
    fixture_path=q(data+"/Library/Application Support/ZFLPersistenceFixtureV1")
    check_state()
    cmd=f"""set -e
test ! -L {session}
if test -d {session}; then
    entries=$(ls -A {session}) || exit 32
    test -z "$entries"
else
    test ! -e {session}
fi
test ! -e {request_path}
test ! -L {request_path}
test ! -e {fixture_path}
test ! -L {fixture_path}
set -- $(ps -p 1497 -o pid,user,stat,comm)
test "$#" -eq 8
test "$5" = 1497
test "$6" = mobile
test "$7" = Ss
case "$8" in {q(binary)}|{q(binary.removeprefix("/private"))}) ;; *) exit 33 ;; esac
echo "PASS: exact inactive completed reopen process identified"
kill -TERM 1497
for i in 1 2 3 4 5 6 7 8 9 10; do
    if ! kill -0 1497 2>/dev/null; then exit 0; fi
    sleep 1
done
exit 34
"""
    remote(cmd,timeout=30,check=True)
else:
    print("Preview already stopped; no signal")
require(processes()==[],"Preview not stopped")
check_state()
print("PASS: Preview stopped; five reports byte-identical; fixture/request absent; session empty; no launch or screen action")
