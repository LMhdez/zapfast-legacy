#!/usr/bin/env python3
"""Verify the exact original compiler ZIP, without executing or extracting it."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import sys
import zipfile

RUN=46725666331
ARTIFACT=15535556116
HEAD="62f2d1431166086bccd6b3ef95ac7ba40bb54743"
DIGEST="472a74c56f3806333321f234f3b753e6043d8af55cb187d24fa26f66ece3c09c"
NAME="zapfast-p04-compiler"
FILES={"stage1.tar.gz","library.tar.gz","out/compiler-artifacts.sha256"}

def require(ok, message):
    if not ok:
        raise ValueError(message)

def sha(stream):
    h=hashlib.sha256()
    for chunk in iter(lambda:stream.read(1024*1024),b""):
        h.update(chunk)
    return h.hexdigest()

def validate_origin(run, art):
    require(run.get("id")==RUN and run.get("head_sha")==HEAD and run.get("head_branch")=="main"
            and run.get("status")=="completed" and run.get("conclusion")=="success"
            and run.get("path")==".github/workflows/zapfast-p04.yml", "original run not qualified")
    origin=art.get("workflow_run") or {}
    require(art.get("id")==ARTIFACT and art.get("name")==NAME
            and art.get("digest")=="sha256:"+DIGEST and art.get("expired") is False
            and origin.get("id")==RUN and origin.get("head_sha")==HEAD
            and origin.get("head_branch")=="main", "original artifact metadata mismatch")

def verify_zip(path, digest=DIGEST):
    with path.open("rb") as f:
        require(sha(f)==digest, "original ZIP digest mismatch")
    with zipfile.ZipFile(path) as z:
        rows=z.infolist()
        names=[i.filename for i in rows]
        require(len(names)==len(set(names)), "duplicate ZIP members")
        require(set(names)-{"out/"}==FILES, "unexpected ZIP members")
        for i in rows:
            mode=(i.external_attr>>16)&0o170000
            require(mode in (0,0o100000,0o040000) and (mode!=0o040000 or i.is_dir()),
                    "unsafe ZIP member")
        manifest=z.getinfo("out/compiler-artifacts.sha256")
        require(0<manifest.file_size<=512,"invalid manifest size")
        entries={}
        for line in z.read(manifest).decode("ascii").splitlines():
            m=re.fullmatch(r"([0-9a-f]{64})  (stage1\.tar\.gz|library\.tar\.gz)",line)
            require(m is not None and m[2] not in entries,"invalid manifest")
            entries[m[2]]=m[1]
        require(set(entries)=={"stage1.tar.gz","library.tar.gz"},"incomplete manifest")
        for name,expected in entries.items():
            with z.open(name) as f:
                require(sha(f)==expected,"internal hash mismatch: "+name)
        print("PASS: original ZIP digest and both compiler archives verified",flush=True)
        return entries

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("archive",type=Path)
    p.add_argument("--run-json",type=Path)
    p.add_argument("--artifact-json",type=Path)
    a=p.parse_args()
    try:
        require(bool(a.run_json)==bool(a.artifact_json),"both origin metadata files required")
        if a.run_json:
            validate_origin(json.loads(a.run_json.read_text()),json.loads(a.artifact_json.read_text()))
        print(json.dumps(verify_zip(a.archive),sort_keys=True))
    except (ValueError,OSError,zipfile.BadZipFile) as e:
        print("FAIL: "+str(e),file=sys.stderr)
        return 1
    return 0
if __name__=="__main__":
    raise SystemExit(main())
