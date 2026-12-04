#!/usr/bin/env python3
"""Exercise the actual CI89 launcher backup selector without SSH or launch."""
import ast,hashlib,tempfile
from pathlib import Path
src=Path(__file__).with_name("preview-launch-p7-ssh.py")
tree=ast.parse(src.read_text(),filename=str(src))
node=next(n for n in tree.body if isinstance(n,ast.FunctionDef) and n.name=="backup_hashes")
ns={"sha":lambda b:hashlib.sha256(b).hexdigest(),"local":lambda p,limit:p.read_bytes()}
exec(compile(ast.Module(body=[node],type_ignores=[]),str(src),"exec"),ns)
with tempfile.TemporaryDirectory() as d:
    stage=Path(d)
    expected={}
    for i in range(15):
        name=f"zfl-fixture-{i}.plist"
        data=f"ci89-{i}".encode()
        (stage/("before-ci89-"+name)).write_bytes(data)
        (stage/("before-ci81-"+name)).write_bytes(b"wrong baseline")
        expected[name]=hashlib.sha256(data).hexdigest()
    assert ns["backup_hashes"](stage)==expected
    (stage/"before-ci89-zfl-fixture-0.plist").unlink()
    assert len(ns["backup_hashes"](stage))==14
print("PASS: actual CI89 backup selector excludes CI81 and detects missing backups")
