#!/usr/bin/env python3
"""Install only the physically staged CI37, no launch or automatic rollback."""
import argparse, base64, hashlib, json, os, re, runpy, secrets, stat, tempfile
from pathlib import Path
REPO="LMhdez/zapfast-legacy"
STAGE_REF="a7a27c523c95baa8540d92af23f04580fc2bd3bb"
STAGE_BLOB="a99d691d1b143dbfc441e37e4167d25ebf5b59f3"
NEW_IPA="b543c2984e72d99485e638bad57834038be184bea67c7f4b77bb558907c300db"
NEW_BIN="f3a9c34b2f2fe576afea6994894114f0b2941aee2006b4c9a8e40af3e528b6a7"
NEW_BYTES=33071440
PREVIOUS="/home/luis/zfl-p68r-tm9dsn09"
STAGED="/home/luis/zfl-p69-gp_pj9ct"
PRIOR={
"zfl-persistence-create.plist":"73bb312e8258fd4863d6573080588abc524c8589d0455f4c5862b952ea3a5d65",
"zfl-persistence-reopen.plist":"59e8cb8c6a85d84835a95a8be7589d04b696f74ced6f2ac8bc9bdf4d1501960d",
"zfl-demo-report.plist":"9b627120e2c03f37503c489510bad470d8b43764d8f307742f890812a0d4851d",
"zfl-keychain-report.plist":"ce1014c29a1225958a45ef0ab3fb0c890a856133c846098a5a8c39115dd0a73b",
"zfl-recover-test-identity.plist":"79339875df622124eb2ec942c7af14ff671f929f7c820e7c619ad9b2b2fbfa00",
"accepted-recover-test-identity.json":"91beff6740b899c93d2325d2c579a4cbd4bd148507e17b4cf4f042ec09bdd8d2",
"zfl-recover-test-identity-cleanup.plist":"0c91874dd9c62a07c6518b595d0761a7c2974dca860e3e5afdb6b02c8def7802",
"accepted-recover-test-identity-cleanup.json":"af244cec4c28936236b9bf43479ca6e8d83dfdbddf9ebe74f22f9d1f31e7a9b1",
"zfl-recover-test-key.plist":"8054b83908c63b7ca576c9d571bb5818a5af61f4088812dd1584eca99a0bbead",
"accepted-recover-test-key.json":"cd79592332f657765192ab031663125c8895cfaac0d4c825d25fa1f17d378a75",
"zfl-recover-test-key-cleanup.plist":"64ab1372920b2dfe09410413c3dc0488caeba7f88ef004a6f9ee9a3dc50210d5",
"accepted-recover-test-key-cleanup.json":"e9bc284a4397bd67959e6e2eb1ba7c6daef1795b54fa497533f4d9d284f6d7d5",
"zfl-recover-test-archive.plist":"4bd809eac9b8ea309a8642549e2435306a849852a1dc0c23cb8828956ac72d03",
"accepted-recover-test-archive.json":"688bdfe6080e1a0c698754ce55134a3b2654c6c285948a3bc80a2f0a48fc5e54",
"zfl-recover-test-archive-cleanup.plist":"bac7877bff816ae73c958817de44ca4b1413dfd1f738d0e531a16a4e50bbca94",
"accepted-recover-test-archive-cleanup.json":"80b9cf1eb32dabe4f46b936b418809b674a4444298f8af545574562ff82eb849",
"zfl-recover-test-key-absent.plist":"6f7b652dac5e598bcddd7ab0ec87334fec95b16759fd0b8ce13bcd81143df28d",
"accepted-recover-test-key-absent.json":"885c39680c934dad28f686a3ea899227f8e620fa2f20a5b2ef622a96445c2f40",
"zfl-recover-test-key-absent-cleanup.plist":"864adcc985927c92d7840fa9794a63ea693f6d12fcba0ba6be4988d74ce2dc96",
"accepted-recover-test-key-absent-cleanup.json":"ddf5718b0ddc308c2c930f1a37222f52f8bef63536ed2c926185a02e3e4f51fa",
"zfl-preview-report.plist":"0d3dead7074b22bd6ea0fcdd64d8c4fc0cca2f28e8bd8b0b69d2bf2a3cbf3f06",
}
def require(ok,msg):
    if not ok:raise RuntimeError(msg)
def sha(b):return hashlib.sha256(b).hexdigest()
def valid_stage(record,candidate,old_ipa,old_bin):
    return record==dict(schema=1,candidate=candidate,rollback_ipa_sha256=old_ipa,
        rollback_executable_sha256=old_bin,prior_sha256=PRIOR,previous_stage=PREVIOUS,device_changed=False)
def check_evidence(files):
    require({k:sha(b) for k,b in files.items()}==PRIOR,"accepted checkpoint differs")
def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--staged",type=Path,required=True)
    parser.add_argument("--install",action="store_true",required=True)
    a=parser.parse_args()
    require(str(a.staged)==STAGED,"unexpected staging path")
    st=a.staged.lstat()
    require(stat.S_ISDIR(st.st_mode) and st.st_uid==os.getuid() and st.st_mode&0o077==0,"unsafe staging directory")
    # Reuse the already downloaded stage helper. No CI artifact download.
    helper=Path.home()/"zfl-p69.py"
    raw=helper.read_bytes()
    require(hashlib.sha1(b"blob "+str(len(raw)).encode()+b"\0"+raw).hexdigest()==STAGE_BLOB,"stage helper checksum mismatch")
    with tempfile.TemporaryDirectory(prefix="zfl-p69-install-") as work:
        work=Path(work)
        path=work/"stage-p69-identity.py";path.write_bytes(raw)
        s=runpy.run_path(str(path))
        v,p,u,ns=s["helpers"](work)
        read,q,remote=v["read"],v["q"],v["remote"]
        local=u["local_file"]
        archive=local(a.staged/"candidate.zip",s["LIMIT"])
        ipa,candidate=s["verify_archive"](archive,p);del archive
        require((candidate["ipa_sha256"],candidate["executable_sha256"],candidate["executable_bytes"])==(NEW_IPA,NEW_BIN,NEW_BYTES),"candidate differs from independently accepted staging")
        record=json.loads(local(a.staged/"manifest.json",32768))
        require(valid_stage(record,candidate,s["OLD_IPA"],s["OLD_BIN"]),"manifest differs")
        require(local(a.staged/"candidate.ipa",s["LIMIT"])==ipa,"local IPA differs from ZIP")
        require(sha(local(a.staged/"rollback.ipa",s["LIMIT"]))==s["OLD_IPA"],"rollback differs")
        check_evidence({k:local(a.staged/k,32768) for k in PRIOR})
        require(not (a.staged/"installed.json").exists() and not (a.staged/"installed.json").is_symlink(),"installation evidence already exists")
        bundle,data,files=s["checkpoint"](v,p,u,ns,Path(PREVIOUS))
        check_evidence(files)
        print("PASS: staged ZIP, both IPA and 21 evidence files verified; CI35 stopped",flush=True)
        temp="/private/var/tmp/zfl-update-"+secrets.token_hex(12)
        dst=temp+"/candidate.ipa"
        remote("umask 077; mkdir "+q(temp),timeout=15,check=True)
        attempted=False
        try:
            remote("umask 077; cat > "+q(dst),input=ipa,timeout=120,check=True)
            require(sha(read("cat "+q(dst),120))==NEW_IPA,"transfer mismatch")
            b,d,files=s["checkpoint"](v,p,u,ns,Path(PREVIOUS))
            require((b,d)==(bundle,data),"container changed during transfer")
            check_evidence(files)
            attempted=True
            print("Installing exact CI37; no uninstall",flush=True)
            remote("appinst "+q(dst),timeout=180,check=True)
            b,d,files=s["checkpoint"](v,p,u,ns,Path(PREVIOUS),expected=NEW_BIN)
            check_evidence(files)
            print("Data container identity:","UNCHANGED" if d==data else "CHANGED",flush=True)
            u["private_write"](a.staged/"installed.json",(json.dumps(dict(schema=1,candidate=candidate,prior_sha256=PRIOR,stopped=True,fixture_absent=True,request_absent=True),indent=2)+"\n").encode())
            print("PASS: CI37 installed/stopped; 13 reports and eight acceptance records unchanged; no identity fixture or request",flush=True)
        except BaseException:
            if attempted:print("INSTALL OUTCOME UNQUALIFIED: reconcile before retry or rollback",flush=True)
            raise
        finally:
            result=remote("rm -f "+q(dst)+"; rmdir "+q(temp),timeout=15)
            if result.returncode:print("Temporary IPA cleanup not confirmed:",temp,flush=True)
        print("CI35 rollback retained; rollback itself not qualified",flush=True)
if __name__=="__main__":
    main()
