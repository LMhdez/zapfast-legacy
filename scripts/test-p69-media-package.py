#!/usr/bin/env python3
"""Offline regression for exact IPA member policy; no network or device."""
import io
import runpy
import unittest
import warnings
import zipfile
from pathlib import Path

p=runpy.run_path(str(Path(__file__).with_name("preview-recovery-package.py")))
evidence=p["codec_license_evidence"]
verify=p["verify_ipa_members"]
base="Payload/ZapFastPreview.app/"
old={base+"Info.plist":b"plist",base+"ZapFastPreview":b"binary",base+"Ninegram-LICENSE.txt":b"MIT License"}
licenses={name+"/COPYING":b"license "+name.encode() for name in p["CODEC_NAMES"]}

def archive(items):
    raw=io.BytesIO()
    with zipfile.ZipFile(raw,"w") as z:
        with warnings.catch_warnings():
            warnings.simplefilter("ignore",UserWarning)
            for name,data in items:z.writestr(name,data)
    return zipfile.ZipFile(raw)

class PackageMembers(unittest.TestCase):
    def test_old_unchanged(self):
        with archive(old.items()) as z:verify(z,{})
        with archive([*old.items(),(base+"extra",b"x")]) as z:
            with self.assertRaises(RuntimeError):verify(z,{})
    def test_new_exact(self):
        with archive([("codec-licenses/"+k,v) for k,v in licenses.items()]) as z:
            self.assertEqual(evidence(z),licenses)
        with archive([*old.items(),*((base+"Codec-Licenses/"+k,v) for k,v in licenses.items())]) as z:
            verify(z,licenses)
    def test_extra_missing_duplicate_and_tamper(self):
        good=[*old.items(),*((base+"Codec-Licenses/"+k,v) for k,v in licenses.items())]
        for rows in (good[:-1],good+[good[-1]],good+[("unexpected",b"x")],
                     good[:-1]+[(good[-1][0],b"modified")]):
            with archive(rows) as z:
                with self.assertRaises(RuntimeError):verify(z,licenses)
    def test_bad_evidence(self):
        good=[("codec-licenses/"+k,v) for k,v in licenses.items()]
        for rows in (good[:-1],good+[good[-1]],good+[("codec-licenses/unknown/COPYING",b"x")],
                     good+[("codec-licenses/opus-1.6.1/../evil",b"x")],
                     good[:-1]+[(good[-1][0],b"\0binary")]):
            with archive(rows) as z:
                with self.assertRaises(RuntimeError):evidence(z)
    def test_license_symlink_executable(self):
        name=next(iter(licenses))
        entry=zipfile.ZipInfo(base+"Codec-Licenses/"+name)
        for mode in (0o120777,0o100755):
            entry.external_attr=mode<<16
            rows=[*old.items(),*((base+"Codec-Licenses/"+k,v) for k,v in licenses.items() if k!=name),(entry,licenses[name])]
            with archive(rows) as z:
                with self.assertRaises(RuntimeError):verify(z,licenses)

if __name__=="__main__":
    unittest.main(verbosity=2)
