#!/usr/bin/env python3
"""Read-only G5.2 rehearsal artifact audit; no device actions or historical pin changes."""
import importlib.util
import io
import json
from pathlib import Path
import plistlib
import re
import sys
import zipfile

ROOT=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location("preview_verifier",ROOT/"scripts/preview-recovery-package.py")
v=importlib.util.module_from_spec(spec)
spec.loader.exec_module(v)
spec_m=importlib.util.spec_from_file_location("verify_macho_ipa",ROOT/"scripts/verify_macho_ipa.py")
vm=importlib.util.module_from_spec(spec_m)
spec_m.loader.exec_module(vm)

MARKERS=(b"ZFL_SSH_QUALIFICATION_STATUS_V1",b"zfl-ssh-qualification-request.plist",
         b"zfl-ssh-qualification-response.plist",b"zfl-ssh-qualification-ledger")
ALLOWED_BRANCHES={"prep/agy-oneshot","implementation/agy-oneshot","implementation/agy-final-offline","fix/agy-audit-01"}
PARITY_BRANCH="implementation/full-product-parity"
PARITY_BRANCHES={PARITY_BRANCH,"fix/startup-singleton-deadlock"}
FIX_AUDIT_EXTRA_FILES={"SBOM.spdx.json","Rust-THIRD-PARTY-NOTICES.txt","whatsapp-rust-LICENSE.txt",*vm.EXPECTED_ASSETS}
RESIDUAL_BASELINE="4c12ee84583f15aaec8ccb8250683f70a8a7c6cf"
INVENTORY_FILES={"Build-Inventory.json","SBOM.spdx.json","Rust-THIRD-PARTY-NOTICES.txt","Rust-License-Texts.zip"}
UPLOADED_NOTICE_FILES=INVENTORY_FILES | {"whatsapp-rust-LICENSE.txt","Ninegram-LICENSE.txt"}
def verify_mode(info,binary,mode):
    v.require(mode in ("0","1"),"invalid qualification mode")
    lab=mode=="1"
    v.require(info.get("CFBundleDisplayName")==("ZapFast SSH Lab" if lab else "ZapFast Preview"),"display identity mismatch")
    v.require(info.get("ZFLSSHQualification") is True if lab else "ZFLSSHQualification" not in info,"qualification plist flag mismatch")
    v.require(all(x in binary for x in MARKERS) if lab else all(x not in binary for x in MARKERS),"SSH binary separation failed")
    return lab

def main(argv):
    archive,metadata,artifact_id,digest,head,run,branch,mode=argv
    v.require((branch in ALLOWED_BRANCHES or branch in PARITY_BRANCHES) and mode in ("0","1"),"unauthorized audit branch/mode")
    expected_name="zapfast-p43-ssh-qualification-evidence" if mode=="1" else "zapfast-p43-evidence"
    a=json.loads(Path(metadata).read_text())
    artifact_id=int(artifact_id);run=int(run)
    origin=a["workflow_run"]
    digest=digest.removeprefix("sha256:")
    v.require(re.fullmatch(r"[a-f0-9]{64}",digest) is not None,"invalid upload digest")
    v.require(a["id"]==artifact_id and a["name"]==expected_name and a["expired"] is False
              and a["digest"]=="sha256:"+digest and origin["id"]==run and origin["head_sha"]==head
              and origin["head_branch"]==branch,"artifact origin mismatch")
    path=Path(archive)
    v.require(0<path.stat().st_size==a["size_in_bytes"]<=v.LIMIT,"artifact size mismatch")
    raw=path.read_bytes()
    v.require(v.sha(raw)==digest,"uploaded ZIP digest mismatch")
    with zipfile.ZipFile(io.BytesIO(raw)) as z:
        v.require(len(z.namelist())==len(set(z.namelist())),"duplicate artifact members")
        v.require(z.read("ssh-qualification-mode.txt").strip()==mode.encode(),"build mode mismatch")
        licenses=v.codec_license_evidence(z)
        v.require(z.read("donor-commit.txt").decode().strip()==v.DONOR,"donor revision mismatch")
        v.require(z.read("upstream-commit.txt").decode().strip()=="c0d5bac823da23e23d0b749de947241fb5e67000","engine revision mismatch")
        v.require(z.read("sdk-revision.txt").decode().strip()=="0222fd5413cf4b9af096f37b4621afa2688572f7","SDK revision mismatch")
        filename=v.APP+".ipa"
        v.require(0<z.getinfo(filename).file_size<=v.LIMIT,"invalid IPA size")
        ipa=z.read(filename)
        v.require(z.read("PREVIEW-SHA256SUMS").decode().split()==[v.sha(ipa),filename],"IPA checksum mismatch")
        has_inventory="Build-Inventory.json" in z.namelist()
        if branch in PARITY_BRANCHES or (branch=="fix/agy-audit-01" and head!=RESIDUAL_BASELINE):
            v.require(has_inventory,"missing uploaded build inventory")
        if has_inventory:
            bundled_evidence={name:z.read(name) for name in UPLOADED_NOTICE_FILES}
            inventory=json.loads(bundled_evidence["Build-Inventory.json"])
            v.require(inventory["commit"]==head and inventory["build"].partition("-")[0]==str(run),
                      "build inventory provenance mismatch")
            v.require(inventory["link_map_sha256"]==v.sha(z.read("preview-link-map.txt")),
                      "uploaded link map differs from build inventory")
            v.require(inventory["target_spec_sha256"]==v.sha(z.read("armv7-apple-ios.json"))
                      and inventory["engine_sha256"]==z.read("engine.sha256").decode().split()[0],
                      "ARMv7 target or engine input differs from build inventory")
            archive_digests={}
            for line in z.read("codec-static.sha256").decode().splitlines():
                checksum,archive=line.split()
                archive_digests[Path(archive).name]=checksum
            v.require(inventory["codec_build_archives"]==archive_digests,"uploaded codec archive digests differ")
        for name in ("preview-requested-entitlements.plist","preview-signed-entitlements.plist"):
            v.require(plistlib.loads(z.read(name))==v.ENTITLEMENTS,"CI entitlement evidence mismatch")
        imports=z.read("preview-imports.txt").decode()
        v.require(imports.strip() and not re.search(r"(_clock_gettime|_fclonefileat)$",imports,re.M),"unsupported preview import")
        v.require("libsqlite3" not in z.read("preview-dylibs.txt").decode(),"unexpected system SQLite")
        v.require(re.fullmatch(r"IPHONEOS_DEPLOYMENT_TARGET=9\.0(?:\.0)?",z.read("deployment-target.txt").decode().strip()),"Rust deployment mismatch")
    base=f"Payload/{v.APP}.app/"
    extra_files=FIX_AUDIT_EXTRA_FILES if branch=="fix/agy-audit-01" or has_inventory else set()
    if has_inventory:
        extra_files=extra_files | INVENTORY_FILES
    with zipfile.ZipFile(io.BytesIO(ipa)) as z:
        v.verify_ipa_members(z,licenses,extra_files=extra_files)
        if has_inventory:
            v.require(all(z.read(base+name)==data for name,data in bundled_evidence.items()),
                      "uploaded inventory or notice bytes differ from IPA")
        info=plistlib.loads(z.read(base+"Info.plist"))
        v.require(info["CFBundleIdentifier"]==v.BID and info["CFBundleExecutable"]==v.APP
                  and info["CFBundleVersion"]=="1" and info["MinimumOSVersion"]=="9.3"
                  and info["CFBundlePackageType"]=="APPL" and 2 in info["UIDeviceFamily"]
                  and info.get("CFBundleURLTypes")==v.SCHEMES,"bundle identity mismatch")
        v.require(b"MIT License" in z.read(base+"Ninegram-LICENSE.txt"),"donor license missing")
        v.require(z.getinfo(base+v.APP).external_attr>>16&0o111!=0,"executable mode missing")
        binary=z.read(base+v.APP)
    lab=verify_mode(info,binary,mode)
    v.check_macho(binary)
    macho_deep=vm.parse_macho_deep(binary)
    deep_summary={}
    if branch=="fix/agy-audit-01" or has_inventory:
        if has_inventory:
            sys.path.insert(0,str(ROOT/"scripts"))
        profile=("ssh" if lab else "normal") if has_inventory else None
        deep_summary=vm.verify_ipa_bundle_deep(ipa,app_name=v.APP,inventory_profile=profile)
    v.require(v.signed_entitlements(binary)==v.ENTITLEMENTS,"embedded entitlement mismatch")
    print(json.dumps(dict(run=run,head=head,artifact=artifact_id,artifact_digest="sha256:"+digest,
          ipa_sha256=v.sha(ipa),executable_sha256=v.sha(binary),executable_bytes=len(binary),
          deployment="9.3",rust_deployment="9.0",embedded_entitlements=v.ENTITLEMENTS,
          embedded_der_matches_xml=True,codec_license_sha256={k:v.sha(b) for k,b in sorted(licenses.items())},
          device_changed=False,qualification_mode="ssh" if lab else "normal",
          ssh_markers_absent=not lab,ssh_markers_present=lab,branch=branch,
          macho_deep_verified=True,macho_undefined_symbols=macho_deep["undefined_symbols_count"],
          bundle_deep=deep_summary),sort_keys=True),flush=True)
    print("PASS: uploaded artifact bytes, ARMv7 iOS 9.3, deep Mach-O/CodeDirectory, SBOM/assets, imports, XML/DER entitlements, licenses and mode separation",flush=True)
if __name__=="__main__":
    main(sys.argv[1:])
