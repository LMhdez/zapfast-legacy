#!/usr/bin/env python3
"""Run one explicitly selected synthetic diagnostic on the exact P6.7 build.
No install, process kill, account action or new service. Mandatory display teardown.
"""
import argparse, base64, hashlib, sys, io, json, math, plistlib, re, secrets, shlex, struct, subprocess, tarfile, time, zipfile

REPO="LMhdez/zapfast-legacy"
RUN=46932577680
HEAD="aefb80315b59fa7cd3b61e3bbc5d66c3613231d4"
APPS=(
    ("preview","ZapFastPreview","com.lmhdez.zapfast-legacy.preview","zfl-preview-report.plist"),
)
p=argparse.ArgumentParser()
p.add_argument("--run",type=int,choices=[46983585697],required=True,help="successful exact P6.7 CI run")
p.add_argument("--diagnostic",choices=("paging","keychain"),required=True)
p.add_argument("--allow-keychain-fixture",action="store_true")
p.add_argument("--wake-passcode-free",action="store_true",help="operator confirms this iPad still has no passcode; use previously qualified uiopen prefs: before launch")
p.add_argument("ssh_args",nargs=argparse.REMAINDER)
a=p.parse_args()
ssh=a.ssh_args[1:] if a.ssh_args and a.ssh_args[0]=="--" else a.ssh_args
if not ssh:p.error("provide SSH arguments after --")
if (a.diagnostic=="keychain")!=a.allow_keychain_fixture:p.error("Keychain requires explicit --allow-keychain-fixture; paging must not include it")
q=shlex.quote
def require(ok,msg):
    if not ok:raise RuntimeError(msg)
def sha(b):return hashlib.sha256(b).hexdigest()
def gh(path):return subprocess.check_output(["gh","api",f"repos/{REPO}/{path}"],timeout=240)
def get(path):return json.loads(gh(path))
def remote(command,**kwargs):return subprocess.run(["ssh",*ssh,command],**kwargs)
def read(command,timeout=30):return remote(command,timeout=timeout,capture_output=True,check=True).stdout
def records(command):
    with tarfile.open(fileobj=io.BytesIO(read(command,60)),mode="r:") as t:
        for m in t:
            if m.isfile():
                require(0<m.size<=1024*1024,"oversized metadata")
                yield m.name,plistlib.loads(t.extractfile(m).read())

# Download the exact audited sleep module before any foreground request.
def prepare_teardown():
    ref="ca695d027fc9208b4f8b0b497ac8fc584ce8d1a8"
    raw=base64.b64decode(get(f"contents/scripts/display-sleep.py?ref={ref}")["content"])
    require(hashlib.sha1(b"blob "+str(len(raw)).encode()+b"\0"+raw).hexdigest()=="65bb02232ea66fbcaa62439eed7df17781e341f6","sleep module mismatch")
    ns={"__name__":"zfl_sleep"}
    exec(compile(raw,"display-sleep.py","exec"),ns)
    fixed=ns["SSH"][1:]
    legacy=fixed[:-3]+fixed[-1:]
    require(ssh==fixed or ssh==legacy,"display teardown is qualified only for the configured SSH target/options")
    return ns["sleep_display"],ns["prepare"]()

run=get(f"actions/runs/{RUN}")
require(run["head_sha"]==HEAD and run["head_branch"]=="main" and run["path"]==".github/workflows/zapfast-launch.yml" and run["status"]=="completed" and run["conclusion"]=="success","launcher CI not qualified")
jobs=get(f"actions/runs/{RUN}/jobs")["jobs"]
require(any(j["name"]=="launcher" and j["conclusion"]=="success" for j in jobs),"launcher job not qualified")
arts=[x for x in get(f"actions/runs/{RUN}/artifacts")["artifacts"] if x["name"]=="zapfast-launch-diagnostic" and not x["expired"]]
require(len(arts)==1,"expected one launcher artifact")
art=arts[0]
require(0<art["size_in_bytes"]<=4*1024*1024 and re.fullmatch(r"sha256:[0-9a-f]{64}",art["digest"]),"invalid artifact metadata")
archive=gh(f"actions/artifacts/{art['id']}/zip")
require(sha(archive)==art["digest"][7:],"archive checksum mismatch")
with zipfile.ZipFile(io.BytesIO(archive)) as z:
    require(0<z.getinfo("ZFLLaunch").file_size<=1024*1024,"launcher size invalid")
    b=z.read("ZFLLaunch")
    require(z.read("SHA256SUMS").decode().split()==[sha(b),"ZFLLaunch"],"launcher checksum mismatch")
    require(plistlib.loads(z.read("signed-entitlements.plist"))=={"com.apple.springboard.launchapplications":True},"unexpected entitlement evidence")
require(len(b)>=28 and struct.unpack_from("<4I",b)==(0xfeedface,12,9,2),"not ARMv7 executable")
print(f"Verified launcher run={RUN} artifact={art['id']} SHA256={sha(b)} bytes={len(b)}",flush=True)
machine=read("/usr/sbin/sysctl -n hw.machine 2>/dev/null || sysctl -n hw.machine",15).strip()
version=plistlib.loads(read("cat /System/Library/CoreServices/SystemVersion.plist",15))
require(machine==b"iPad2,4" and version.get("ProductVersion")=="9.3.5","unexpected target")
bids={bid:app for _,app,bid,_ in APPS}
bundles={bid:[] for bid in bids};roots={bid:[] for bid in bids}
for name,d in records("cd / && tar -cf - private/var/containers/Bundle/Application/*/*.app/Info.plist Applications/*.app/Info.plist"):
    bid=d.get("CFBundleIdentifier")
    if bid in bids:
        app=bids[bid]
        require(re.fullmatch(r"private/var/containers/Bundle/Application/[0-9A-Fa-f-]+/"+re.escape(app)+r"\.app/Info\.plist",name),"unexpected bundle path")
        require(d.get("CFBundleExecutable")==app and d.get("CFBundleVersion")=="1","unexpected installed bundle metadata")
        bundles[bid].append(name)
for name,d in records("cd / && tar -cf - private/var/mobile/Containers/Data/Application/*/.com.apple.mobile_container_manager.metadata.plist"):
    bid=d.get("MCMMetadataIdentifier")
    if bid in roots:
        require(re.fullmatch(r"private/var/mobile/Containers/Data/Application/[0-9A-Fa-f-]+/\.com\.apple\.mobile_container_manager\.metadata\.plist",name),"unexpected container path")
        roots[bid].append("/"+name.rsplit("/",1)[0])
for bid in bids:
    require(len(bundles[bid])==len(roots[bid])==1,"app or container not unique")
# Verify exact successful workflow, donor, IPA and installed executable.
APP="ZapFastPreview"
BID=APPS[0][2]
DONOR="336fe613098e4cba5f14de50a2d422b3ce1f8f5e"
LIMIT=128*1024*1024
SCHEMES=[{"CFBundleURLName":"com.lmhdez.zapfast-legacy.offline-launch","CFBundleURLSchemes":["zfl-preview-offline-8f31"]}]
NEW=(a.run,"cd24ee83579c8cde0208215ea82817f6adeae2c7",15661478018,"sha256:743e8efb989f6fe5a0ab2bcb4038a402d0d61905c7546b71130d9b576b9b814a")
ENTITLEMENTS={"keychain-access-groups":["com.lmhdez.zapfast-legacy.preview"]}
def check_macho(binary):
    magic,cpu,sub,kind,ncmd,cmdsize,flags=struct.unpack_from("<7I",binary)
    require((magic,cpu,sub&0xffffff,kind)==(0xfeedface,12,9,2),"not ARMv7 executable")
    require(0<ncmd<=cmdsize//8 and 28+cmdsize<=len(binary),"bad Mach-O load commands")
    pos=28; versions=[];signed=0
    for _ in range(ncmd):
        cmd,size=struct.unpack_from("<II",binary,pos)
        require(8<=size<=28+cmdsize-pos,"invalid load command")
        if cmd==0x25:
            require(size>=16,"invalid version command")
            versions.append(struct.unpack_from("<I",binary,pos+8)[0])
        if cmd==0x32: raise RuntimeError("modern build version command")
        if cmd==0x1d:
            require(size>=16,"invalid signature command")
            offset,count=struct.unpack_from("<II",binary,pos+8)
            require(0<offset<offset+count<=len(binary),"invalid signature bounds")
            signed+=1
        pos+=size
    require(pos==28+cmdsize and versions==[0x90300] and signed==1,"deployment or signature mismatch")


def expected_der():
    # Procursus ldid: SET of SEQUENCE(key UTF8String, value).
    # Array: SEQUENCE of UTF8String. Compare the entire canonical payload.
    def tlv(tag,value):
        n=len(value)
        length=bytes([n]) if n<128 else bytes([0x80+((n.bit_length()+7)//8)])+n.to_bytes((n.bit_length()+7)//8,"big")
        return bytes([tag])+length+value
    key=tlv(0x0c,b"keychain-access-groups")
    group=tlv(0x0c,b"com.lmhdez.zapfast-legacy.preview")
    return tlv(0x31,tlv(0x30,key+tlv(0x30,group)))

def signed_entitlements(binary):
    # Read the actual embedded XML entitlement blob from the signature.
    # This is static inspection, not proof that iOS accepts the signature.
    _,_,_,_,ncmd,cmdsize,_=struct.unpack_from("<7I",binary)
    pos=28; signature=None
    for _ in range(ncmd):
        cmd,size=struct.unpack_from("<II",binary,pos)
        if cmd==0x1d:
            off,length=struct.unpack_from("<II",binary,pos+8)
            signature=binary[off:off+length]
        pos+=size
    require(signature is not None and len(signature)>=12,"missing signature")
    magic,length,count=struct.unpack_from(">III",signature)
    require(magic==0xfade0cc0 and 12+8*count<=length<=len(signature) and count<=64,"invalid signature superblob")
    ent=[];der=[];slots=set();ranges=[]
    for i in range(count):
        slot,off=struct.unpack_from(">II",signature,12+8*i)
        require(slot not in slots,"duplicate signature slot")
        slots.add(slot)
        require(12+8*count<=off<=length-8,"invalid signature slot")
        kind,size=struct.unpack_from(">II",signature,off)
        require(8<=size<=length-off,"invalid signature blob")
        require(all(off+size<=a or off>=b for a,b in ranges),"overlapping signature blobs")
        ranges.append((off,off+size))
        if slot==5:
            require(kind==0xfade7171,"wrong XML entitlement blob")
            ent.append(plistlib.loads(signature[off+8:off+size]))
        if slot==7:
            require(kind==0xfade7172,"wrong DER entitlement blob")
            der.append(signature[off+8:off+size])
    require(len(ent)==1,"expected one XML entitlement blob")
    require(len(der)==1 and der[0]==expected_der(),"DER entitlement payload differs from exact allowed group")
    return ent[0]

def candidate(pin):
    run,head,artifact_id,digest=pin
    meta=get(f"actions/runs/{run}")
    require(meta["head_sha"]==head and meta["head_branch"]=="main" and meta["path"]==".github/workflows/zapfast-p43.yml" and meta["status"]=="completed" and meta["conclusion"]=="success","CI not qualified")
    jobs=get(f"actions/runs/{run}/jobs")["jobs"]
    require(all(any(j["name"]==name and j["conclusion"]=="success" for j in jobs) for name in ("gate","rust-armv7")) if run==NEW[0] else any(j["name"]=="rust-armv7" and j["conclusion"]=="success" for j in jobs),"build not qualified")
    arts=[a for a in get(f"actions/runs/{run}/artifacts")["artifacts"] if a["name"]=="zapfast-p43-evidence" and not a["expired"]]
    require(len(arts)==1,"missing unique evidence")
    a=arts[0]
    require(a["workflow_run"]["head_sha"]==head and a["workflow_run"]["id"]==run,"artifact provenance mismatch")
    require(0<a["size_in_bytes"]<=LIMIT and re.fullmatch(r"sha256:[0-9a-f]{64}",a["digest"]),"invalid artifact metadata")
    if artifact_id is not None: require(a["id"]==artifact_id and a["digest"]==digest,"rollback artifact mismatch")
    raw=gh(f"actions/artifacts/{a['id']}/zip")
    require(sha(raw)==a["digest"][7:],"artifact checksum mismatch")
    filename=APP+".ipa"
    with zipfile.ZipFile(io.BytesIO(raw)) as z:
        require(z.read("donor-commit.txt").decode().strip()==DONOR,"donor mismatch")
        require(0<z.getinfo(filename).file_size<=LIMIT,"invalid IPA size")
        ipa=z.read(filename)
        require(z.read("PREVIEW-SHA256SUMS").decode().split()==[sha(ipa),filename],"IPA checksum mismatch")
        if run==NEW[0]:
            for name in ("preview-requested-entitlements.plist","preview-signed-entitlements.plist"):
                require(plistlib.loads(z.read(name))==ENTITLEMENTS,"CI entitlement evidence mismatch")
    base=f"Payload/{APP}.app/"
    with zipfile.ZipFile(io.BytesIO(ipa)) as z:
        require(sorted(z.namelist())==sorted([base+"Info.plist",base+APP,base+"Ninegram-LICENSE.txt"]),"unexpected IPA contents")
        require(all(0<x.file_size<=LIMIT for x in z.infolist()),"invalid IPA entry size")
        info=plistlib.loads(z.read(base+"Info.plist"))
        require(info["CFBundleIdentifier"]==BID and info["CFBundleExecutable"]==APP and info["CFBundleVersion"]=="1" and info["MinimumOSVersion"]=="9.3" and info["CFBundlePackageType"]=="APPL" and 2 in info["UIDeviceFamily"] and info.get("CFBundleURLTypes")==SCHEMES,"bundle identity mismatch")
        require(b"MIT License" in z.read(base+"Ninegram-LICENSE.txt"),"donor license missing")
        require(z.getinfo(base+APP).external_attr>>16&0o111!=0,"executable mode missing")
        binary=z.read(base+APP)
    check_macho(binary)
    result=dict(run=run,head=head,artifact=a["id"],artifact_digest=a["digest"],ipa_sha256=sha(ipa),executable_sha256=sha(binary),executable_bytes=len(binary))
    if run==NEW[0]:
        require(signed_entitlements(binary)==ENTITLEMENTS,"actual embedded entitlement mismatch")
        result["embedded_entitlements"]=ENTITLEMENTS
        result["embedded_der_matches_xml"]=True
    return ipa,result

package,manifest=candidate(NEW)
EXPECTED=manifest["executable_sha256"]
require((manifest["ipa_sha256"],EXPECTED)==("7b123e59559ece6a00aef269a51cf83a0e91890d8ec2a75a55760e4dcf40e1cc","f9cdd0c83993091d4b591bbd5458d16b80105aa3a455f1aba984854a7ec4202f"),"candidate differs from verified installation")
del package
print("Verified exact diagnostic build:",EXPECTED,flush=True)
bid=APPS[0][2]
binary="/"+bundles[bid][0].rsplit("/",1)[0]+"/ZapFastPreview"
installed=read("cat "+q(binary),120)
require(sha(installed)==EXPECTED,"installed Preview hash mismatch")
check_macho(installed)
require(signed_entitlements(installed)==ENTITLEMENTS,"installed entitlement mismatch")
del installed
print("PASS: installed XML/DER entitlement group matches exact CI 32",flush=True)
def report(path):
    raw=read(f"if test -L {q(path)}; then exit 31; elif test -f {q(path)}; then cat {q(path)}; fi",15)
    if not raw:return None
    require(len(raw)<=32768,"oversized report")
    d=plistlib.loads(raw)
    require(isinstance(d,dict),"invalid report")
    return d
def snapshot(app):
    for cmd in ("ps ax -o pid,stat,comm","ps -ax -o pid,stat,comm","ps -A -o pid,stat,comm"):
        r=remote(cmd,capture_output=True,timeout=15)
        if r.returncode:continue
        rows=[x.strip().split(None,2) for x in r.stdout.decode(errors="replace").splitlines()]
        parsed=[x for x in rows if len(x)==3 and x[0].isdigit()]
        if parsed:return [{"pid":int(x[0]),"state":x[1]} for x in parsed if x[2].rsplit("/",1)[-1]==app]
    return None

# Refuse any session contents, including SQLite sidecars.
def empty_session():
    path=q(roots[APPS[0][2]][0]+"/Library/Application Support/ZapFastSession")
    require(read(f'if test -L {path}; then exit 31; elif test -d {path}; then entries=$(ls -A {path}) || exit 32; test -z "$entries"; else test ! -e {path}; fi && echo EMPTY',15).strip()==b"EMPTY","session directory not empty")
empty_session()
require(snapshot("ZapFastPreview")==[],"Preview already running or process inventory unavailable")
if a.wake_passcode_free:
    read("command -v uiopen",15)
sleep_display,sleep_binary=prepare_teardown()
read("command -v ln && command -v chown && command -v chmod",15)
docs=roots[bid][0]+"/Documents"
request=docs+"/zfl-qualification-request.plist"
require(read(f"test ! -L {q(docs)} && test -d {q(docs)} && test ! -e {q(request)} && test ! -L {q(request)} && echo ABSENT",15).strip()==b"ABSENT","prior request exists or documents unavailable")
nonce=secrets.token_hex(16)
temp=docs+"/.zfl-request-"+nonce
request_bytes=None
request_staging=False
attempted=False
root="/private/var/tmp/zfl-launch-"+secrets.token_hex(12)
exe=root+"/ZFLLaunch"
remote(f"umask 077; mkdir {q(root)} && chmod 0711 {q(root)}",timeout=15,check=True)
results=[]
try:
    remote(f"umask 077; cat > {q(exe)} && chmod 0555 {q(exe)}",input=b,timeout=30,check=True)
    require(sha(read("cat "+q(exe),30))==sha(b),"launcher transfer checksum mismatch")
    for mode,app,bid,filename in APPS:
        path=roots[bid][0]+"/Documents/"+filename
        before=report(path)
        require(before is not None and before.get("active") is False and all(type(before.get(k)) is int and before[k]==0 for k in ("connected","submitted","inbound_text","inbound_media","server_ack","server_nack","receipt_events","errors")),"prior report not inactive and zero-activity")
        if a.diagnostic=="keychain":
            previous=report(docs+"/zfl-keychain-report.plist")
            require(previous is not None and previous.get("launch_pid")==6805 and previous.get("request_nonce")=="bae43a81a2968853a9ea0a2f26878a55" and previous.get("result")=="FAIL" and previous.get("missing_status")==-34018 and previous.get("cleanup") is False and "create_status" not in previous,"only the prior denied-before-create Keychain checkpoint permits this test")
        # No process kill, no activation of a potentially existing live session.
        require(snapshot(app)==[],"Preview process present or inventory unavailable")
        empty_session()
        if a.wake_passcode_free:
            # This is the operator-authorized ordinary URL request on this
            # passcode-free iPad. No passcode entry or security setting change.
            # Treat even a failed request as an attempted foreground action.
            attempted=True
            print("Requesting Settings foreground on passcode-free iPad",flush=True)
            remote("uiopen "+q("prefs:"),timeout=20,check=True)
            time.sleep(2)
            empty_session()
            require(snapshot(app)==[],"unexpected Preview process before launch")
        started=int(read("date +%s",15).strip())
        request_bytes=plistlib.dumps(dict(schema=1,nonce=nonce,mode=a.diagnostic,issued_at=started))
        require(read(f"test ! -L {q(docs)} && test -d {q(docs)} && test ! -e {q(request)} && test ! -L {q(request)} && echo ABSENT",15).strip()==b"ABSENT","prior request exists or documents unavailable")
        request_staging=True
        remote(f"set -C; umask 077; cat > {q(temp)}",input=request_bytes,timeout=15,check=True)
        require(sha(read("cat "+q(temp),15))==sha(request_bytes),"request transfer mismatch")
        remote(f"chown mobile {q(temp)} && chmod 0600 {q(temp)} && ln {q(temp)} {q(request)} && rm {q(temp)}",timeout=15,check=True)
        empty_session()
        require(snapshot(app)==[],"unexpected Preview process before launch")
        print("Request:",a.diagnostic,nonce,flush=True)
        attempted=True
        result=remote("su mobile -c "+q(q(exe)+" "+mode),timeout=30,capture_output=True)
        print("Launcher exit:",result.returncode,flush=True)
        require(result.returncode==0,"SpringBoard launch rejected")
        deadline=time.monotonic()+80
        diagnostic=docs+("/zfl-demo-report.plist" if a.diagnostic=="paging" else "/zfl-keychain-report.plist")
        latest=None;detail=None
        while time.monotonic()<deadline:
            d=report(path);t=report(diagnostic)
            if d and type(d.get("started_at")) in (int,float) and d["started_at"]>=started-1 and \
                type(d.get("launch_pid")) is int and d["launch_pid"]>0 and \
                (not before or (d["launch_pid"],d["started_at"])!=(before.get("launch_pid"),before.get("started_at"))):
                latest=d
                if t and t.get("request_nonce")==nonce and t.get("launch_pid")==d["launch_pid"]:
                    detail=t
                    if t.get("result") in ("FAIL","CANCELLED") or (t.get("result")=="PASS" and type(t.get("finished_at")) in (int,float)):
                        break
            time.sleep(1)
        require(latest is not None and detail is not None,"fresh correlated reports absent")
        contract=latest.get("presentation_contract")
        require(contract is True or (type(contract) is int and contract==1),"presentation contract failed")
        counters=("connected","submitted","inbound_text","inbound_media","server_ack","server_nack","receipt_events","errors")
        require(all(type(latest.get(k)) is int and latest[k]==0 for k in counters),"unexpected activity")
        require(latest.get("active") is True,"Preview no longer active")
        require(any(x["pid"]==latest["launch_pid"] for x in (snapshot(app) or [])),"matching Preview process absent")
        print("Launch PID:",latest["launch_pid"],"started_at:",latest["started_at"],flush=True)
        require(detail.get("schema")==1,"diagnostic schema mismatch")
        # Only allowlisted aggregate fields leave the device.
        if a.diagnostic=="paging":
            fields=("result","pages","baseline_rss_bytes","close_rss_bytes","requests","suppressed","failures","anchor_samples","anchor_missing","anchor_max_error_points","completed_rows","closed","rows_after_close")
            out={k:detail[k] for k in fields if k in detail and k!="pages"}
            pages=detail.get("pages")
            if isinstance(pages,list):
                out["pages"]=[{k:p[k] for k in ("index","rows","native_ms","completion_ms","rss_bytes") if k in p} for p in pages if isinstance(p,dict)]
            print(json.dumps(out,indent=2),flush=True)
            require(detail.get("result")=="PASS" and detail.get("closed") is True and detail.get("rows_after_close")==0 and detail.get("completed_rows")==72,"paging lifecycle failed")
            require(detail.get("requests")==3 and type(detail.get("suppressed")) is int and detail["suppressed"]>=3 and detail.get("failures")==0,"request contract failed")
            require(detail.get("anchor_samples")==2 and detail.get("anchor_missing")==0 and type(detail.get("anchor_max_error_points")) in (int,float) and 0<=detail["anchor_max_error_points"]<=2,"anchor contract failed")
            require(isinstance(pages,list) and len(pages)==3,"page count mismatch")
            for i,page in enumerate(pages):
                require(isinstance(page,dict) and page.get("index")==i and page.get("rows")==24*(i+1),"page order/count mismatch")
                require(all(type(page.get(k)) in (int,float) and math.isfinite(page[k]) and page[k]>=0 for k in ("native_ms","completion_ms")) and page["completion_ms"]>=page["native_ms"],"invalid page timings")
                require(type(page.get("rss_bytes")) is int and page["rss_bytes"]>0,"invalid RSS sample")
            require(all(type(detail.get(k)) is int and detail[k]>0 for k in ("baseline_rss_bytes","close_rss_bytes")),"invalid lifecycle RSS")
        else:
            fields=("result","cleanup","creation_attempted","created","missing_status","create_status","open_status","duplicate_status","roundtrip_equal","delete_status","after_delete_status")
            print(json.dumps({k:detail[k] for k in fields if k in detail},indent=2),flush=True)
            require(detail.get("result")=="PASS" and detail.get("cleanup") is True and detail.get("roundtrip_equal") is True and detail.get("creation_attempted") is True and detail.get("created") is True,"Keychain fixture failed; no automatic retry")
            require(all(detail.get(k)==v for k,v in (("missing_status",-25300),("create_status",0),("open_status",0),("duplicate_status",-25299),("delete_status",0),("after_delete_status",-25300))),"Keychain status mismatch")
        require(type(detail.get("finished_at")) in (int,float) and type(detail.get("started_at")) in (int,float) and detail["finished_at"]>=detail["started_at"]>=started-1,"diagnostic timestamps invalid")
        require(read(f"test ! -e {q(request)} && test ! -L {q(request)} && echo ABSENT",15).strip()==b"ABSENT","request not consumed")
        empty_session()
        results.append(True)

finally:
    original=sys.exc_info()[0] is not None
    failures=[]
    if request_staging:
        try:
            # Remove only this invocation's request. Never remove a different
            # pending request or any real application data.
            for item in (temp,request):
                raw=read(f"if test -L {q(item)}; then exit 31; elif test -f {q(item)}; then cat {q(item)}; fi",15)
                if raw:
                    require(raw==request_bytes,"foreign or partial request left untouched")
                    remote("rm "+q(item),timeout=15,check=True)
            print("Request cleanup: PASS",flush=True)
        except Exception as exc:
            failures.append(exc)
            print("Request cleanup FAILED:",type(exc).__name__,file=sys.stderr,flush=True)
    try:
        remote(f"rm -f {q(exe)}; rmdir {q(root)}",timeout=15,check=True)
    except Exception as exc:
        failures.append(exc)
        print("Launcher cleanup FAILED:",type(exc).__name__,file=sys.stderr,flush=True)
    if attempted:
        try:
            sleep_display(sleep_binary)
        except Exception as exc:
            failures.append(exc)
            print("Display teardown FAILED:",type(exc).__name__,file=sys.stderr,flush=True)
    if failures and not original:
        raise RuntimeError("One or more teardown operations failed") from failures[0]
require(results==[True],"diagnostic not qualified; no automatic retry")
print("PASS:",a.diagnostic,"synthetic diagnostic and display blank notification; persistent display state not independently measured")
