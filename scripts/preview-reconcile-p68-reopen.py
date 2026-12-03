#!/usr/bin/env python3
"""Read-only reconciliation of the observed P6.8 reopen attempt.
Never launch, stop, install, write requests, read fixture contents or use Keychain.
"""
import ast, hashlib, json, math, plistlib, re, runpy
from pathlib import Path
BASE=Path(__file__).parent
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
print(json.dumps({
    "preview":filtered(agg,("active","presentation_contract","launch_pid","started_at")+counters),
    "create":filtered(create,fields),"reopen":filtered(reopen,fields),"recover":filtered(recover,fields),
    "report_sha256":{"preview":aggsha,"create":createsha,"reopen":reopensha,"recover":recoversha},
    "fixture":fixture,"session":session,"request":request,"processes_before":before,"processes_after":after,
    "snapshot_stable":stable,
    "prior_paging_keychain_hashes_match":paging=="9b627120e2c03f37503c489510bad470d8b43764d8f307742f890812a0d4851d" and keychain=="ce1014c29a1225958a45ef0ab3fb0c890a856133c846098a5a8c39115dd0a73b",
    "create_matches_observed":bool(create and create.get("launch_pid")==1007 and create.get("request_nonce")=="7298db85c3965e1d7eb4a2152e2a9867" and ns["passed"](create,"persist-create")),
    "reopen_matches_observed":bool(reopen and agg and reopen.get("request_nonce")=="f1a5f0eb50541a176ed9a34d90f4e44e" and reopen.get("launch_pid")!=1007 and ns["correlated"](reopen,agg,"persist-reopen")),
    "reopen_native_contract_pass":bool(reopen and ns["passed"](reopen,"persist-reopen"))
},indent=2),flush=True)
print("READ-ONLY: no launch, signal, request write, fixture read or deletion performed")
