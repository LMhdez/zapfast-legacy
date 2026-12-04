#!/usr/bin/env python3
"""Read-only local qualification scheduling; never push, dispatch or claim CI success."""
import argparse
import fnmatch
import json
import re
import subprocess
from pathlib import Path

PATTERNS=("native/*","scripts/*",".github/workflows/zapfast-p43.yml",
          ".github/workflows/zapfast-p69-identity.yml")
# Exact G3.1 host-only diff. Unknown paths fail conservative, including new scripts.
HOST_ONLY={"docs/development-roadmap.md","docs/media-parity-and-regression.md",
           "scripts/preview-recovery-package.py","scripts/stage-p69-media.py",
           "scripts/test-p69-media-package.py"}

def git(root,*args):
    return subprocess.check_output(["git","-C",str(root),*args],stderr=subprocess.PIPE)

def sha(root,ref):
    return git(root,"rev-parse","--verify",ref+"^{commit}").decode().strip()

def paths(root,base,head):
    return [x.decode("utf-8") for x in git(root,"diff","--name-only","--no-renames","-z",base,head).split(b"\0") if x]

def matched(files):
    return any(fnmatch.fnmatchcase(f,p) for f in files for p in PATTERNS)

def plan(root,base,head):
    a,b=sha(root,base),sha(root,head)
    subprocess.run(["git","-C",str(root),"merge-base","--is-ancestor",a,b],check=True)
    commits=git(root,"rev-list","--reverse","--first-parent",a+".."+b).decode().splitlines()
    prev=a
    individual=0
    for commit in commits:
        individual+=int(matched(paths(root,prev,commit)))
        prev=commit
    files=paths(root,a,b)
    combined=int(matched(files))
    # No exemption from final exact-SHA qualification, even docs-only.
    return dict(base=a,head=b,commits=len(commits),changed_paths=files,
                host_only=bool(files) and set(files)<=HOST_ONLY,
                p43_trigger_matches_if_pushed_individually=individual,
                p43_trigger_matches_if_batched=combined,
                estimated_redundant_trigger_matches=max(0,individual-combined),
                final_exact_sha_build_required=True,
                notes="Local path model for linear commits on an existing p43-triggered branch; not GitHub availability, executed jobs or measured savings.")

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("base")
    p.add_argument("head")
    p.add_argument("--source",type=Path,default=Path.cwd())
    a=p.parse_args()
    print(json.dumps(plan(a.source,a.base,a.head),indent=2))
if __name__=="__main__":
    main()
