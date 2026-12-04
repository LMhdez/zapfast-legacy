#!/usr/bin/env python3
"""Verify the exact preserved wrapper and restore only the original compiler files."""
import argparse
import importlib.util
import json
from pathlib import Path
import shutil
import stat
import tempfile
import zipfile

spec=importlib.util.spec_from_file_location("original",Path(__file__).with_name("verify-qualified-compiler.py"))
original=importlib.util.module_from_spec(spec)
spec.loader.exec_module(original)

RUN=47287429691
ARTIFACT=15818163691
HEAD="7b03a0811cb4eebf17b7f25d269cb007fb01b67b"
DIGEST="e71932f2b2c3aace561885410afe9a664e6c3ce596d3a5163559d29413939b01"
NAME="agy-qualified-compiler-preserved"
MEMBERS={"original-compiler.zip","original-run.json","original-artifact.json"}

def validate(run,art):
    original.require(run.get("id")==RUN and run.get("head_sha")==HEAD
                     and run.get("head_branch")=="prep/agy-oneshot"
                     and run.get("path")==".github/workflows/agy-compiler-preservation.yml"
                     and run.get("event")=="push" and run.get("status")=="completed"
                     and run.get("conclusion")=="success","preservation run not qualified")
    origin=art.get("workflow_run") or {}
    original.require(art.get("id")==ARTIFACT and art.get("name")==NAME
                     and art.get("digest")=="sha256:"+DIGEST and art.get("expired") is False
                     and origin.get("id")==RUN and origin.get("head_sha")==HEAD
                     and origin.get("head_branch")=="prep/agy-oneshot","preserved artifact metadata mismatch")

def restore(wrapper,dest,digest=DIGEST,original_digest=original.DIGEST):
    original.require(dest.is_dir() and not dest.is_symlink() and not any(dest.iterdir()),"destination must be empty")
    with wrapper.open("rb") as f:
        original.require(original.sha(f)==digest,"preserved ZIP digest mismatch")
    with tempfile.TemporaryDirectory(prefix="zfl-compiler-restore-") as directory:
        tmp=Path(directory)
        with zipfile.ZipFile(wrapper) as z:
            rows=z.infolist()
            original.require(len(rows)==3 and {i.filename for i in rows}==MEMBERS,"unexpected preserved members")
            for i in rows:
                original.require(stat.S_IFMT(i.external_attr>>16) in (0,stat.S_IFREG) and not i.is_dir(),"unsafe preserved member")
                limit=300_000_000 if i.filename=="original-compiler.zip" else 65536
                original.require(0<i.file_size<=limit,"preserved member size")
                with z.open(i) as src,(tmp/i.filename).open("xb") as dst:
                    shutil.copyfileobj(src,dst,1024*1024)
        original.validate_origin(json.loads((tmp/"original-run.json").read_text()),json.loads((tmp/"original-artifact.json").read_text()))
        original.verify_zip(tmp/"original-compiler.zip",original_digest)
        with zipfile.ZipFile(tmp/"original-compiler.zip") as z:
            for name in sorted(original.FILES):
                path=dest/name
                path.parent.mkdir(parents=True,exist_ok=True)
                with z.open(name) as src,path.open("xb") as dst:
                    shutil.copyfileobj(src,dst,1024*1024)
    print("PASS: preserved wrapper, original provenance and exact compiler files restored",flush=True)

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive",type=Path)
    parser.add_argument("destination",type=Path)
    parser.add_argument("--run-json",type=Path,required=True)
    parser.add_argument("--artifact-json",type=Path,required=True)
    a=parser.parse_args()
    validate(json.loads(a.run_json.read_text()),json.loads(a.artifact_json.read_text()))
    restore(a.archive,a.destination)
if __name__=="__main__":
    main()
