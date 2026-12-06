#!/usr/bin/env python3
"""
Positive & Negative Reconciliation Unit Tests for scripts/validate_spec.py.
Automatically discovered and run by `python3 scripts/host-regression.py fast`.
"""

import json
import pathlib
import shutil
import tempfile
import unittest

import validate_spec

REPO = pathlib.Path(__file__).resolve().parent.parent


class TestSpecReconciliation(unittest.TestCase):
    def _clone_minimal_spec(self, tmpdir: pathlib.Path):
        for f in validate_spec.CORE_DELIVERABLES:
            shutil.copy2(REPO / f, tmpdir / f)
        shutil.copytree(REPO / "spec/schemas", tmpdir / "spec/schemas")

    def test_01_live_repository_passes_all_checks(self):
        rep = validate_spec.validate_repo(REPO, write_report=False)
        self.assertEqual(rep["overall_status"], "PASS", f"Errors: {rep['errors']}")
        self.assertGreaterEqual(rep["summary_counts"]["original_ids_mapped"], 1141)
        self.assertGreaterEqual(rep["summary_counts"]["demo_entries_mapped"], 249)

    def test_02_rejects_duplicate_canonical_id(self):
        with tempfile.TemporaryDirectory() as td:
            root = pathlib.Path(td)
            self._clone_minimal_spec(root)
            fm_path = root / "FEATURE-MATRIX.json"
            fm = json.loads(fm_path.read_text(encoding="utf-8"))
            fm["requirements"].append(dict(fm["requirements"][0]))
            fm_path.write_text(json.dumps(fm), encoding="utf-8")
            rep = validate_spec.validate_repo(root, write_report=False)
            self.assertEqual(rep["overall_status"], "FAIL")
            self.assertTrue(any("canonical_id_uniqueness" in e for e in rep["errors"]))

    def test_03_rejects_dangling_cross_reference(self):
        with tempfile.TemporaryDirectory() as td:
            root = pathlib.Path(td)
            self._clone_minimal_spec(root)
            fm_path = root / "FEATURE-MATRIX.json"
            fm = json.loads(fm_path.read_text(encoding="utf-8"))
            fm["requirements"][0]["task_ids"].append("TASK-9999")
            fm_path.write_text(json.dumps(fm), encoding="utf-8")
            rep = validate_spec.validate_repo(root, write_report=False)
            self.assertEqual(rep["overall_status"], "FAIL")
            self.assertTrue(any("referential_integrity" in e for e in rep["errors"]))

    def test_04_rejects_cyclic_task_dependency_dag(self):
        with tempfile.TemporaryDirectory() as td:
            root = pathlib.Path(td)
            self._clone_minimal_spec(root)
            bl_path = root / "BACKLOG.json"
            bl = json.loads(bl_path.read_text(encoding="utf-8"))
            t0 = bl["tasks"][0]["id"]
            t1 = bl["tasks"][1]["id"]
            if t1 not in bl["tasks"][0]["depends_on"]:
                bl["tasks"][0]["depends_on"].append(t1)
            if t0 not in bl["tasks"][1]["depends_on"]:
                bl["tasks"][1]["depends_on"].append(t0)
            bl_path.write_text(json.dumps(bl), encoding="utf-8")
            rep = validate_spec.validate_repo(root, write_report=False)
            self.assertEqual(rep["overall_status"], "FAIL")
            self.assertTrue(any("task_dag_acyclic" in e for e in rep["errors"]))

    def test_05_rejects_dropped_original_identifier(self):
        with tempfile.TemporaryDirectory() as td:
            root = pathlib.Path(td)
            self._clone_minimal_spec(root)
            tr_path = root / "TRACEABILITY.json"
            tr = json.loads(tr_path.read_text(encoding="utf-8"))
            tr["original_to_canonical"].pop("REF-001", None)
            tr_path.write_text(json.dumps(tr), encoding="utf-8")
            rep = validate_spec.validate_repo(root, write_report=False)
            self.assertEqual(rep["overall_status"], "FAIL")
            self.assertTrue(any("original_id_completeness" in e for e in rep["errors"]))

    def test_06_rejects_missing_defect_remediation_or_test(self):
        with tempfile.TemporaryDirectory() as td:
            root = pathlib.Path(td)
            self._clone_minimal_spec(root)
            di_path = root / "DEFECT-INVENTORY.json"
            di = json.loads(di_path.read_text(encoding="utf-8"))
            di["defects"][0]["verification_tests"] = []
            di_path.write_text(json.dumps(di), encoding="utf-8")
            rep = validate_spec.validate_repo(root, write_report=False)
            self.assertEqual(rep["overall_status"], "FAIL")
            self.assertTrue(
                any("defect_remediation_coverage" in e or "schema_compliance" in e for e in rep["errors"])
            )

    def test_07_rejects_doc_to_json_drift(self):
        with tempfile.TemporaryDirectory() as td:
            root = pathlib.Path(td)
            self._clone_minimal_spec(root)
            (root / "PRODUCT.md").write_text("# Stale doc\n", encoding="utf-8")
            rep = validate_spec.validate_repo(root, write_report=False)
            self.assertEqual(rep["overall_status"], "FAIL")
            self.assertTrue(any("doc_to_json_consistency" in e for e in rep["errors"]))

    def test_08_rejects_gpl_sound_allowance(self):
        with tempfile.TemporaryDirectory() as td:
            root = pathlib.Path(td)
            self._clone_minimal_spec(root)
            ai_path = root / "ASSET-INVENTORY.json"
            ai = json.loads(ai_path.read_text(encoding="utf-8"))
            ai["summary"]["rejected_gpl_assets"] = []
            ai_path.write_text(json.dumps(ai), encoding="utf-8")
            rep = validate_spec.validate_repo(root, write_report=False)
            self.assertEqual(rep["overall_status"], "FAIL")
            self.assertTrue(any("gpl_asset_rejection_enforced" in e for e in rep["errors"]))

    def test_09_rejects_duplicate_dup_group_id(self):
        with tempfile.TemporaryDirectory() as td:
            root = pathlib.Path(td)
            self._clone_minimal_spec(root)
            dr_path = root / "DEDUPLICATION-REPORT.json"
            dr = json.loads(dr_path.read_text(encoding="utf-8"))
            if len(dr["defect_duplicate_groups"]) >= 2:
                dr["defect_duplicate_groups"][1]["group_id"] = dr["defect_duplicate_groups"][0]["group_id"]
            dr_path.write_text(json.dumps(dr), encoding="utf-8")
            rep = validate_spec.validate_repo(root, write_report=False)
            self.assertEqual(rep["overall_status"], "FAIL")
            self.assertTrue(any("dup_group_id_uniqueness" in e for e in rep["errors"]))

    def test_10_rejects_identical_legacy_and_desktop_refs(self):
        with tempfile.TemporaryDirectory() as td:
            root = pathlib.Path(td)
            self._clone_minimal_spec(root)
            di_path = root / "DEFECT-INVENTORY.json"
            di = json.loads(di_path.read_text(encoding="utf-8"))
            di["defects"][0]["desktop_reference"] = list(di["defects"][0]["legacy_locations"])
            di_path.write_text(json.dumps(di), encoding="utf-8")
            rep = validate_spec.validate_repo(root, write_report=False)
            self.assertEqual(rep["overall_status"], "FAIL")
            self.assertTrue(any("no_identical_legacy_and_desktop_refs" in e for e in rep["errors"]))

    def test_11_rejects_missing_module_in_coverage(self):
        with tempfile.TemporaryDirectory() as td:
            root = pathlib.Path(td)
            self._clone_minimal_spec(root)
            tr_path = root / "TRACEABILITY.json"
            tr = json.loads(tr_path.read_text(encoding="utf-8"))
            tr["module_coverage"]["zapfast_desktop_modules"].pop()
            tr_path.write_text(json.dumps(tr), encoding="utf-8")
            rep = validate_spec.validate_repo(root, write_report=False)
            self.assertEqual(rep["overall_status"], "FAIL")
            self.assertTrue(any("module_coverage_complete" in e for e in rep["errors"]))


if __name__ == "__main__":
    unittest.main()
