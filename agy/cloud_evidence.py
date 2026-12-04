#!/usr/bin/env python3
"""Cloud evidence checks: structural bindings, not independent proof of observations."""
import contextlib
import fcntl
import json
import os
from pathlib import Path
import re
import stat
import subprocess
from datetime import datetime
from validate_readiness import load

def require(ok,msg):
    if not ok: raise ValueError(msg)
def private(path,directory=False):
    st=path.lstat()
    require(st.st_uid==os.getuid() and stat.S_IMODE(st.st_mode)&0o077==0
            and (stat.S_ISDIR(st.st_mode) if directory else stat.S_ISREG(st.st_mode) and st.st_nlink==1),
            "unsafe private state/evidence: "+path.name)
@contextlib.contextmanager
def locked(directory):
    private(directory,True)
    fd=os.open(directory/".writer.lock",os.O_RDWR|os.O_CREAT|os.O_NOFOLLOW,0o600)
    try:
        private(directory/".writer.lock")
        try: fcntl.flock(fd,fcntl.LOCK_EX|fcntl.LOCK_NB)
        except BlockingIOError as exc: raise ValueError("another journal writer is active") from exc
        yield
    finally:
        os.close(fd)
def sync_directory(directory):
    fd=os.open(directory,os.O_RDONLY|os.O_DIRECTORY)
    try: os.fsync(fd)
    finally: os.close(fd)
def utc(value):
    require(isinstance(value,str),"missing timestamp")
    x=datetime.fromisoformat(value.replace("Z","+00:00"))
    require(x.utcoffset() is not None,"timezone required")
    return x
def actual_capture(directory,info):
    """Match real capture manifest. Cannot resist a malicious writer with file access."""
    if info.get("command")=="github-actions:python3 scripts/host-regression.py global":
        import ci_global
        ci_global.verify_saved(directory,info,"implementation/agy-oneshot")
        return
    name=info["file"]
    require(name.endswith(".log") and re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.-]{0,180}",name),"capture filename")
    manifest=(directory/name).with_suffix(".json")
    private(directory/name); private(manifest)
    require(load(manifest.read_text())==info,"missing or mismatched subprocess capture manifest")
def command_for_test(root,git,test):
    require(isinstance(test,str) and re.fullmatch(r"test-[A-Za-z0-9_.-]+\.py",test),"only named offline regression scripts")
    relative="scripts/"+test
    require((root/relative).is_file() and not (root/relative).is_symlink(),"missing/unsafe regression")
    require(git("cat-file","-t","HEAD:"+relative)=="blob","regression not committed")
    return ["python3",relative]

# Named minimum cases derived from G1.1/G1.3, not a substitute for every row.
PHYSICAL_CASES={"a5_launch_ui","pair_resume","ordinary_peer_exchange","group_exchange","history_archive_reopen",
                "media_transfer_preview","ptt_record_play","direct_voice_video","group_voice_video","supported_call_links",
                "foreground_network_recovery","notifications_permissions","representative_resources","upgrade_rollback_isolation"}
FAULT_CASES={"isolated_process_interruption","storage_io_faults","locked_keychain","rollback_restore","writer_exclusion","power_loss"}
def report(raw,commit,kind):
    d=load(raw.decode("utf-8"))
    require(isinstance(d,dict) and d.get("schema")==1 and d.get("commit")==commit and d.get("kind")==kind,
            "wrong structured evidence identity: "+kind)
    return d
def final_reports(directory,record,read_log,hardening=False):
    """Require actual separate authorization and target-bound device observations."""
    commit=record["commit"]; ev=record["evidence"]
    target=load(read_log(directory,ev["target"],commit,"target"))
    auth=report(read_log(directory,ev["authorization"],commit,"authorization"),commit,"authorization")
    physical=report(read_log(directory,ev["physical"],commit,"physical"),commit,"physical")
    require(set(auth)=={"schema","commit","kind","operator_evidence","authorized_at","operations","artifact","executable_sha256"},"authorization schema")
    require(set(physical)=={"schema","commit","kind","device","artifact","executable_sha256","observed_at","cases","authorization_sha256"},"physical schema")
    require(auth["artifact"]==physical["artifact"]==target["artifact"]["id"] and
            auth["executable_sha256"]==physical["executable_sha256"]==target["executable_sha256"],"physical artifact mismatch")
    require(physical["device"]=={"product":"iPad2,4","os":"9.3.5","arch":"armv7"},"wrong physical target")
    require(physical["authorization_sha256"]==ev["authorization"]["sha256"] and utc(auth["authorized_at"])<=utc(physical["observed_at"]),"authorization not bound or late")
    require(isinstance(auth["operator_evidence"],dict),"missing separate authorization transcript")
    read_log(directory,auth["operator_evidence"],commit,"operator-authorization")
    expected=PHYSICAL_CASES | (FAULT_CASES if hardening else set())
    require(set(physical["cases"])==expected and set(auth["operations"])>=expected,"missing physical/authorized cases")
    for case,x in physical["cases"].items():
        require(set(x)=={"status","observation","transcript"} and x["status"]=="PASS" and
                isinstance(x["observation"],str) and x["observation"].strip(),"unverified physical case "+case)
        read_log(directory,x["transcript"],commit,"physical-transcript")
    return True

def call_feasibility(directory,record,read_log):
    commit=record["commit"]; e=record["evidence"]["T02"]
    d=report(read_log(directory,e,commit,"implemented-row"),commit,"call-feasibility")
    require(set(d)=={"schema","commit","kind","engine_sha","features","checks","limitations"},"call feasibility schema")
    require(d["engine_sha"]=="c0d5bac823da23e23d0b749de947241fb5e67000" and
            isinstance(d["features"],list) and d["features"] and all(isinstance(x,str) and x.strip() for x in d["features"]),"call feature closure missing")
    names={"feature_graph","armv7_link_imports","signaling_transport","audio_video_codec_path","av_hardware_permissions"}
    require(set(d["checks"])==names and isinstance(d["limitations"],list),"call feasibility incomplete")
    for name,x in d["checks"].items():
        require(set(x)=={"status","observation","transcript"} and x["status"]=="PASS" and
                isinstance(x["observation"],str) and x["observation"].strip(),"unqualified call feasibility "+name)
        read_log(directory,x["transcript"],commit,"feasibility-transcript")
    return True

def row_report(directory,raw,commit,row_id,accepted,read_log):
    d=report(raw,commit,"row")
    require(set(d)=={"schema","commit","kind","row","level","observation","checks"} and d["row"]==row_id and
            d["level"]==("ACCEPTED" if accepted else "IMPLEMENTED") and isinstance(d["observation"],str) and d["observation"].strip(),
            "row report mismatch "+row_id)
    require(isinstance(d["checks"],list) and d["checks"],"missing actual row checks "+row_id)
    for check in d["checks"]:
        require(check["kind"] in {"fast","global","existing","row-test","physical-transcript","feasibility-transcript"},"invalid row check scope")
        read_log(directory,check,commit,check["kind"])
        if check["kind"] in {"fast","global","existing","row-test"}: actual_capture(directory,check)
    return True
