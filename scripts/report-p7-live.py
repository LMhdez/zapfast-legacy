#!/usr/bin/env python3
"""Read only CI81 aggregate diagnostics; no account or device state changes."""
import hashlib, json, plistlib, runpy, subprocess
from pathlib import Path
ROOT=Path(__file__).resolve().parent
EXPECTED="00f0a917dbba01171f8ef82c4fe6753959b87ec539b7ae2cec7acc787c921f2c"
KEYS=("launch_pid","started_at","active","presentation_contract","lifecycle_contract",
      "startup_rss_bytes","foreground_rss_bytes","background_rss_bytes","stopped_rss_bytes",
      "foreground_events","background_events","background_expirations","connected","submitted",
      "inbound_text","inbound_media","server_ack","server_nack","receipt_events","uncertain_send",
      "errors","clean_shutdown","engine_teardowns","network_recovery_candidates",
      "transport_cleanup_confirmed","network_resume_attempts","foreground_resume_attempts")

def main():
    v=runpy.run_path(str(ROOT/"preview-install-p68.py"))
    read,q,require=v["read"],v["q"],v["require"]
    require(read("sysctl -n hw.machine",15).strip()==b"iPad2,4","wrong hardware")
    require(plistlib.loads(read("cat /System/Library/CoreServices/SystemVersion.plist",15))["ProductVersion"]=="9.3.5","wrong OS")
    bundle,data=v["inventory"]()
    binary=bundle+"/ZapFastPreview"
    require(hashlib.sha256(read("cat "+q(binary),120)).hexdigest()==EXPECTED,"unexpected executable")
    v["no_request"](data)
    report=q(data+"/Documents/zfl-preview-report.plist")
    def snapshot():
        raw=read(f"test ! -L {report} && test -f {report} && cat {report}",15)
        require(0<len(raw)<=32768,"invalid report size")
        d=plistlib.loads(raw)
        require(isinstance(d,dict),"invalid report")
        require(type(d.get("launch_pid")) is int and d["launch_pid"]>0,"invalid PID")
        require(d.get("presentation_contract")==1 and d.get("lifecycle_contract")==1,"contract failed")
        return d
    d=snapshot()
    pid=d["launch_pid"]
    rows=read(f"ps -p {pid} -o pid,user,stat,comm",15).decode().splitlines()
    matched=[r.split(None,3) for r in rows if r.strip().split() and r.strip().split()[0]==str(pid)]
    require(len(matched)==1 and len(matched[0])==4,"report PID absent")
    require(matched[0][1]=="mobile" and matched[0][3] in (binary,binary.removeprefix("/private")),"report process identity differs")
    resource=None
    try:
        lines=read(f"ps -p {pid} -o pid,rss,pcpu",15).decode().splitlines()
        for line in lines:
            r=line.split()
            if len(r)==3 and r[0]==str(pid):
                rss,cpu=int(r[1]),float(r[2])
                if rss>=0 and 0<=cpu<=400:resource={"rss_kib":rss,"cpu_percent_ps":cpu}
    except (subprocess.CalledProcessError,subprocess.TimeoutExpired,ValueError):
        pass
    latest=snapshot()
    require((latest["launch_pid"],latest.get("started_at"))==(pid,d.get("started_at")),"launch changed during sampling")
    require(v["inventory"]()==(bundle,data),"container changed during sampling")
    out={k:latest[k] for k in KEYS if type(latest.get(k)) in (int,float,bool)}
    out.update(process_state=matched[0][2],ps_sample=resource,device_epoch=int(read("date +%s",15).strip()))
    print(json.dumps(out,indent=2))
    print("PASS: aggregate read only; counters cumulative, active is app foreground; absent fields unavailable")

if __name__=="__main__":
    main()
