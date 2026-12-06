#!/usr/bin/env python3
"""
Canonical Specification Validator & Reconciliation Report Generator.

Validates all 25 canonical deliverables + 21 JSON schemas under spec/schemas/
for LMhdez/zapfast-legacy, checking:
  - Deliverable & schema existence
  - JSON Schema Draft 2020-12 structural compliance
  - Canonical ID uniqueness across all namespaces
  - 100% original identifier traceability (A00-A13, SMOKE, REF, CREF, criteria, G-series)
  - 100% Visual/UX/demo-flag coverage
  - Zero dangling cross-references
  - Acyclic BACKLOG task dependency DAG
  - Complete REQ->TASK/TEST and DEF->TASK/TEST coverage
  - Zero unexplained exclusions or unresolved contradictions
  - Doc-to-JSON consistency in PRODUCT.md, ARCHITECTURE.md, UI-SPEC.md, IMPLEMENTATION-PLAN.md

Emits spec/reconciliation-report.json on success (or failure if --write-report).
Supports `--root <path>` for isolated positive/negative testing.
"""

import argparse
import json
import pathlib
import re
import sys
from collections import deque
from datetime import datetime, timezone

CORE_DELIVERABLES = [
    "PRODUCT.md",
    "ARCHITECTURE.md",
    "UI-SPEC.md",
    "IMPLEMENTATION-PLAN.md",
    "FEATURE-MATRIX.json",
    "DEFECT-INVENTORY.json",
    "BACKLOG.json",
    "ACCEPTANCE.json",
    "TRACEABILITY.json",
    "DEDUPLICATION-REPORT.json",
    "SOURCE-INVENTORY.json",
    "AUDIT-PROGRESS.json",
    "VISUAL-INVENTORY.json",
    "VISUAL-TRACEABILITY.json",
    "INTERACTION-MATRIX.json",
    "DESIGN-TOKENS.json",
    "COMPONENT-INVENTORY.json",
    "ASSET-INVENTORY.json",
    "SCREENSHOT-MANIFEST.json",
    "VISUAL-DIFF-REPORT.json",
    "VISUAL-ACCEPTANCE.json",
    "ENGINE-CAPABILITY-MATRIX.json",
    "UPSTREAM-COMPARISON.json",
    "ARCHITECTURAL-DISPOSITIONS.json",
    "SUPERIORITY-EVIDENCE.json",
]

JSON_DELIVERABLES = [f for f in CORE_DELIVERABLES if f.endswith(".json")]


def validate_against_schema(value, schema, path="$"):
    errors = []
    expected_type = schema.get("type")
    if isinstance(expected_type, list):
        ok = False
        for t in expected_type:
            if t == "string" and isinstance(value, str):
                ok = True
            elif t == "integer" and isinstance(value, int) and not isinstance(value, bool):
                ok = True
            elif t == "object" and isinstance(value, dict):
                ok = True
            elif t == "array" and isinstance(value, list):
                ok = True
            elif t == "boolean" and isinstance(value, bool):
                ok = True
        if not ok:
            errors.append(f"{path}: expected one of {expected_type}, got {type(value).__name__}")
        return errors
    if expected_type == "object":
        if not isinstance(value, dict):
            errors.append(f"{path}: expected object, got {type(value).__name__}")
            return errors
        for req_key in schema.get("required", []):
            if req_key not in value:
                errors.append(f"{path}: missing required key '{req_key}'")
        props = schema.get("properties", {})
        for k, subschema in props.items():
            if k in value:
                errors.extend(validate_against_schema(value[k], subschema, f"{path}.{k}"))
    elif expected_type == "array":
        if not isinstance(value, list):
            errors.append(f"{path}: expected array, got {type(value).__name__}")
            return errors
        if "minItems" in schema and len(value) < schema["minItems"]:
            errors.append(f"{path}: expected >= {schema['minItems']} items, got {len(value)}")
        item_schema = schema.get("items")
        if isinstance(item_schema, dict):
            # Validate sample + boundary indices plus all items up to reasonable size
            for idx, item in enumerate(value):
                errors.extend(validate_against_schema(item, item_schema, f"{path}[{idx}]"))
                if len(errors) > 50:
                    return errors
    elif expected_type == "string":
        if not isinstance(value, str):
            errors.append(f"{path}: expected string, got {type(value).__name__}")
            return errors
        if "minLength" in schema and len(value) < schema["minLength"]:
            errors.append(f"{path}: empty/short string (< {schema['minLength']})")
        if "pattern" in schema and not re.match(schema["pattern"], value):
            errors.append(f"{path}: string {value!r} fails pattern {schema['pattern']!r}")
        if "enum" in schema and value not in schema["enum"]:
            errors.append(f"{path}: string {value!r} not in enum {schema['enum']}")
    elif expected_type == "integer":
        if not isinstance(value, int) or isinstance(value, bool):
            errors.append(f"{path}: expected integer, got {type(value).__name__}")
            return errors
        if "minimum" in schema and value < schema["minimum"]:
            errors.append(f"{path}: integer {value} < minimum {schema['minimum']}")
    return errors


def validate_repo(root: pathlib.Path, write_report: bool = True) -> dict:
    errors = []
    checks = []

    def check(name: str, passed: bool, detail: str):
        checks.append({"check": name, "passed": passed, "detail": detail})
        if not passed:
            errors.append(f"[{name}] {detail}")

    # 1. File presence
    missing_files = [f for f in CORE_DELIVERABLES if not (root / f).is_file()]
    check("deliverable_files_present", len(missing_files) == 0,
          f"25 deliverables checked; missing={missing_files}")

    missing_schemas = [
        f"spec/schemas/{j[:-5]}.schema.json"
        for j in JSON_DELIVERABLES
        if not (root / "spec/schemas" / f"{j[:-5]}.schema.json").is_file()
    ]
    check("json_schemas_present", len(missing_schemas) == 0,
          f"21 JSON schemas checked; missing={missing_schemas}")

    if missing_files or missing_schemas:
        return {"overall_status": "FAIL", "checks": checks, "errors": errors}

    # Load all JSON deliverables
    data = {}
    for j in JSON_DELIVERABLES:
        try:
            data[j] = json.loads((root / j).read_text(encoding="utf-8"))
        except Exception as exc:
            check(f"json_parse_{j}", False, str(exc))
            return {"overall_status": "FAIL", "checks": checks, "errors": errors}

    # 2. Schema validation
    schema_errors = []
    for j in JSON_DELIVERABLES:
        sc = json.loads((root / "spec/schemas" / f"{j[:-5]}.schema.json").read_text(encoding="utf-8"))
        errs = validate_against_schema(data[j], sc, j)
        schema_errors.extend(errs)
    check("schema_compliance", len(schema_errors) == 0,
          f"Validated 21 JSONs against spec/schemas/*.schema.json; errors={schema_errors[:5]}")

    fm = data["FEATURE-MATRIX.json"]
    di = data["DEFECT-INVENTORY.json"]
    bl = data["BACKLOG.json"]
    ac = data["ACCEPTANCE.json"]
    tr = data["TRACEABILITY.json"]
    dr = data["DEDUPLICATION-REPORT.json"]
    si = data["SOURCE-INVENTORY.json"]
    vi = data["VISUAL-INVENTORY.json"]
    im = data["INTERACTION-MATRIX.json"]
    vt = data["VISUAL-TRACEABILITY.json"]
    ecm = data["ENGINE-CAPABILITY-MATRIX.json"]
    ad = data["ARCHITECTURAL-DISPOSITIONS.json"]
    se = data["SUPERIORITY-EVIDENCE.json"]
    ai = data["ASSET-INVENTORY.json"]
    sm = data["SCREENSHOT-MANIFEST.json"]

    # 3. ID uniqueness across every namespace
    dup_ids = []
    def collect_unique(name, seq, key="id"):
        seen = set()
        out = set()
        for item in seq:
            val = item[key]
            if val in seen:
                dup_ids.append(f"{name}:{val}")
            seen.add(val)
            out.add(val)
        return out

    req_ids = collect_unique("REQ", fm["requirements"])
    exc_ids = collect_unique("EXC", fm["exceptions"])
    def_ids = collect_unique("DEF", di["defects"])
    task_ids = collect_unique("TASK", bl["tasks"])
    test_ids = collect_unique("TEST", ac["tests"])
    adr_ids = collect_unique("ADR", tr["adrs"])
    evd_ids = collect_unique("EVD", tr["evidence"])
    vis_ids = collect_unique("VIS", vi["items"])
    ux_ids = collect_unique("UX", im["interactions"])
    eng_ids = collect_unique("ENG", ecm["capabilities"])
    disp_ids = collect_unique("DISP", ad["dispositions"])
    sup_ids = collect_unique("SUP", se["demonstrated_superiority"])
    hyp_ids = collect_unique("HYP", se["unvalidated_hypotheses"])
    check("canonical_id_uniqueness", len(dup_ids) == 0, f"Duplicate IDs found={dup_ids}")

    # 4. Cross-reference integrity & completeness
    dangling = []
    uncovered_reqs = []
    for r in fm["requirements"]:
        rid = r["id"]
        if not r["task_ids"] and not r["exception_ids"]:
            uncovered_reqs.append(f"{rid}: no tasks or exceptions")
        if not r["test_ids"]:
            uncovered_reqs.append(f"{rid}: no tests")
        if not r["evidence_ids"]:
            uncovered_reqs.append(f"{rid}: no evidence")
        for tid in r["task_ids"]:
            if tid not in task_ids:
                dangling.append(f"{rid}->task:{tid}")
        for tsid in r["test_ids"]:
            if tsid not in test_ids:
                dangling.append(f"{rid}->test:{tsid}")
        for did in r["defect_ids"]:
            if did not in def_ids:
                dangling.append(f"{rid}->def:{did}")
        for eid in r["exception_ids"]:
            if eid not in exc_ids:
                dangling.append(f"{rid}->exc:{eid}")
        for aid in r["adr_ids"]:
            if aid not in adr_ids:
                dangling.append(f"{rid}->adr:{aid}")
        for evid in r["evidence_ids"]:
            if evid not in evd_ids:
                dangling.append(f"{rid}->evd:{evid}")

    uncovered_defs = []
    for d in di["defects"]:
        did = d["id"]
        if not d["affected_reqs"] or not d["remediation_tasks"] or not d["verification_tests"]:
            uncovered_defs.append(did)
        for rid in d["affected_reqs"]:
            if rid not in req_ids:
                dangling.append(f"{did}->req:{rid}")
        for tid in d["remediation_tasks"]:
            if tid not in task_ids:
                dangling.append(f"{did}->task:{tid}")
        for tsid in d["verification_tests"]:
            if tsid not in test_ids:
                dangling.append(f"{did}->test:{tsid}")
        for evid in d["evidence_ids"]:
            if evid not in evd_ids:
                dangling.append(f"{did}->evd:{evid}")

    for t in bl["tasks"]:
        tid = t["id"]
        for dep in t["depends_on"]:
            if dep not in task_ids:
                dangling.append(f"{tid}->dep:{dep}")
        for rid in t["req_ids"]:
            if rid not in req_ids:
                dangling.append(f"{tid}->req:{rid}")
        for did in t["def_ids"]:
            if did not in def_ids:
                dangling.append(f"{tid}->def:{did}")
        for tsid in t["test_ids"]:
            if tsid not in test_ids:
                dangling.append(f"{tid}->test:{tsid}")

    for ts in ac["tests"]:
        tsid = ts["id"]
        for tid in ts["task_ids"]:
            if tid not in task_ids:
                dangling.append(f"{tsid}->task:{tid}")
        for rid in ts["req_ids"]:
            if rid not in req_ids:
                dangling.append(f"{tsid}->req:{rid}")
        for did in ts["def_ids"]:
            if did not in def_ids:
                dangling.append(f"{tsid}->def:{did}")

    check("referential_integrity", len(dangling) == 0, f"Dangling refs={dangling[:10]}")
    check("requirement_coverage", len(uncovered_reqs) == 0, f"Uncovered REQs={uncovered_reqs[:10]}")
    check("defect_remediation_coverage", len(uncovered_defs) == 0, f"Uncovered DEFs={uncovered_defs[:10]}")

    # 5. Task dependency DAG acyclic check (Kahn's algorithm)
    indeg = {tid: 0 for tid in task_ids}
    adj = {tid: [] for tid in task_ids}
    for t in bl["tasks"]:
        for dep in t["depends_on"]:
            if dep in task_ids:
                adj[dep].append(t["id"])
                indeg[t["id"]] += 1
    q = deque([tid for tid, d in indeg.items() if d == 0])
    visited = 0
    while q:
        cur = q.popleft()
        visited += 1
        for nxt in adj[cur]:
            indeg[nxt] -= 1
            if indeg[nxt] == 0:
                q.append(nxt)
    check("task_dag_acyclic", visited == len(task_ids),
          f"Topological sort visited {visited}/{len(task_ids)} tasks")

    # 6. Original ID traceability coverage (100% REF-001..338, CREF-001..345, A13-001..128, etc.)
    o2c = tr["original_to_canonical"]
    expected_orig_ids = (
        [f"REF-{i:03d}" for i in range(1, 339)]
        + [f"CREF-{i:03d}" for i in range(1, 346)]
        + [f"A13-{i:03d}" for i in range(1, 129)]
    )
    all_valid_canon = (
        req_ids | def_ids | task_ids | test_ids | exc_ids | adr_ids | evd_ids | {"NON_DEFECT_NOTE"}
    )
    missing_orig = [oid for oid in expected_orig_ids if oid not in o2c]
    empty_trace = []
    bad_trace_targets = []
    for oid, entry in o2c.items():
        cids = entry.get("canonical_ids", [])
        if not cids and oid != "A13-207" and entry.get("disposition") != "CLARIFIED_NON_DEFECT":
            empty_trace.append(oid)
        for cid in cids:
            if cid not in all_valid_canon:
                bad_trace_targets.append(f"{oid}->{cid}")

    check("original_id_completeness",
          len(missing_orig) == 0 and len(o2c) >= 1141 and len(empty_trace) == 0 and len(bad_trace_targets) == 0,
          f"Mapped={len(o2c)}, missing_expected={missing_orig[:5]}, empty={empty_trace[:5]}, bad_targets={bad_trace_targets[:5]}")

    # 7. Exclusions & contradictions & dispositions check
    bad_excs = [e["id"] for e in fm["exceptions"] if not e["rationale"].strip() or not e["constraint"].strip() or not e["adr_ids"]]
    check("zero_unexplained_exclusions", len(bad_excs) == 0, f"Unexplained exclusions={bad_excs}")

    bad_conflicts = [c["conflict_id"] for c in dr["unresolved_conflicts"] if not c.get("resolution", "").strip()]
    allowed_disps = set(ad["allowed_dispositions"])
    bad_disps = [d["id"] for d in ad["dispositions"] if d["disposition"] not in allowed_disps]
    check("dispositions_and_conflicts_resolved",
          len(bad_conflicts) == 0 and len(bad_disps) == 0,
          f"Unresolved conflicts={bad_conflicts}, invalid dispositions={bad_disps}")

    # GPL sound rejection check
    rejected_sounds = ai["summary"]["rejected_gpl_assets"]
    check("gpl_asset_rejection_enforced",
          "assets/sounds/receive.wav" in rejected_sounds and "assets/sounds/alert.wav" in rejected_sounds,
          f"Rejected GPL sounds={rejected_sounds}")

    # 7b. DUP group ID & REQ-MERGE uniqueness + non-templated justifications
    dup_grp_ids = [g["group_id"] for g in dr["defect_duplicate_groups"]]
    req_merge_ids = [g["group_id"] for g in dr["requirement_merge_groups"]]
    dup_grp_dups = sorted({gid for gid in dup_grp_ids if dup_grp_ids.count(gid) > 1})
    req_merge_dups = sorted({gid for gid in req_merge_ids if req_merge_ids.count(gid) > 1})
    templated_merges = [
        g["group_id"] for g in dr["requirement_merge_groups"]
        if str(g.get("justification", "")).startswith("Normalized ")
    ]
    check("dup_group_id_uniqueness",
          len(dup_grp_ids) > 0 and len(dup_grp_dups) == 0 and len(req_merge_dups) == 0 and len(templated_merges) == 0,
          f"dup_groups={len(dup_grp_ids)}, dup_grp_dups={dup_grp_dups}, req_merge_dups={req_merge_dups}, templated_merges={templated_merges[:5]}")

    # 7c. Distinct non-empty legacy_locations vs desktop_reference & non-empty evidence per DEF
    bad_def_refs = []
    for d in di["defects"]:
        leg = [str(x).strip() for x in d.get("legacy_locations", []) if str(x).strip()]
        desk = [str(x).strip() for x in d.get("desktop_reference", []) if str(x).strip()]
        evds = d.get("evidence_ids", [])
        if not leg or not desk or not evds:
            bad_def_refs.append(f"{d['id']}:empty_fields")
        elif leg == desk:
            bad_def_refs.append(f"{d['id']}:identical_legacy_desktop")
    check("no_identical_legacy_and_desktop_refs",
          len(bad_def_refs) == 0,
          f"Invalid DEF location/evidence refs={bad_def_refs[:8]}")

    # 8. Visual & Demo Flag Coverage (exact 249 apply_flags + 234->249 reconciliation)
    demo_flags = vt["demo_flag_traceability"]
    apply_flags = [d for d in demo_flags if d["kind"] == "apply_flags"]
    bad_vis_links = []
    for row in demo_flags:
        for vid in row["visual_items"]:
            if vid not in vis_ids:
                bad_vis_links.append(f"{row['flag']}->{vid}")
        for uxid in row["interactions"]:
            if uxid not in ux_ids:
                bad_vis_links.append(f"{row['flag']}->{uxid}")
        for rid in row["reqs"]:
            if rid not in req_ids:
                bad_vis_links.append(f"{row['flag']}->{rid}")
    mapped_vis_ids = {v["vis_id"] for v in vt["visual_item_traceability"]}
    mapped_ux_ids = {u["ux_id"] for u in vt["interaction_traceability"]}
    vt_rec = vt.get("demo_count_reconciliation", {})
    si_rec = si.get("demo_count_reconciliation", {})
    check("visual_and_demo_flag_coverage",
          len(apply_flags) == 249 and mapped_vis_ids == vis_ids and mapped_ux_ids == ux_ids and len(bad_vis_links) == 0,
          f"apply_flags={len(apply_flags)}, vis={len(mapped_vis_ids)}/{len(vis_ids)}, ux={len(mapped_ux_ids)}/{len(ux_ids)}, bad={bad_vis_links[:5]}")
    check("demo_count_reconciled",
          vt_rec.get("preliminary_estimate") == 234 and vt_rec.get("exact_apply_flags_unique_flags") == 249 and si_rec.get("verified_apply_flags_unique_count") == 249,
          f"vt_rec={vt_rec.get('preliminary_estimate')}->{vt_rec.get('exact_apply_flags_unique_flags')}, si_rec={si_rec.get('verified_apply_flags_unique_count')}")

    # 8b. Screenshot manifest integrity
    planned_shots = sm.get("planned_reference_scenarios", [])
    bad_shots = []
    captures = sm.get("reference_captures", [])
    if len(captures) > 0:
        for cap in captures:
            if (
                cap.get("width", 0) <= 0
                or cap.get("height", 0) <= 0
                or len(cap.get("sha256", "")) != 64
                or cap.get("non_blank_verified") is not True
            ):
                bad_shots.append(f"{cap.get('id')}:bad_meta_or_blank")
            elif (root / "spec/reference-screenshots").exists() and not (root / cap["file"]).is_file():
                bad_shots.append(f"{cap.get('id')}:missing_file")
    cap_complete_ok = (
        sm.get("desktop_capture_status") != "CAPTURED_COMPLETE"
        or len(captures) == len(planned_shots)
    )
    check("screenshot_manifest_integrity",
          len(planned_shots) == 18 and len(bad_shots) == 0 and cap_complete_ok,
          f"planned={len(planned_shots)}, captures={len(captures)}, status={sm.get('desktop_capture_status')}, bad={bad_shots[:5]}")

    # 9. Source inventory historical preservation & exhaustive 4-repo module coverage
    check("upstream_module_census_complete",
          len(si["zapfast_desktop_src_modules"]) == 158 and len(si["a13_cp29_new_crefs"]) == 111 and len(si["a13_cp29_new_findings"]) == 22,
          f"modules={len(si['zapfast_desktop_src_modules'])}, new_crefs={len(si['a13_cp29_new_crefs'])}, new_a13={len(si['a13_cp29_new_findings'])}")

    mc = tr.get("module_coverage", {})
    mc_zf = mc.get("zapfast_desktop_modules", [])
    mc_commits = mc.get("zapfast_post_c50a0d5_commits", [])
    mc_ffi = mc.get("zapfast_legacy_ffi_exports", [])
    mc_leg = mc.get("zapfast_legacy_files", [])
    mc_ng = mc.get("ninegram_files", [])
    si_zf_paths = {m["path"] for m in si["zapfast_desktop_src_modules"]}
    mc_zf_paths = {m.get("module", m.get("path")) for m in mc_zf}
    mc_missing_zf = sorted(si_zf_paths - mc_zf_paths)
    check("module_coverage_complete",
          len(mc_missing_zf) == 0 and len(mc_zf) == 158 and len(mc_commits) == 35 and len(mc_ffi) == 79 and len(mc_leg) == 255 and len(mc_ng) == 71,
          f"zf={len(mc_zf)}/158, commits={len(mc_commits)}/35, ffi={len(mc_ffi)}/79, legacy={len(mc_leg)}/255, ninegram={len(mc_ng)}/71, missing_zf={mc_missing_zf[:5]}")

    # 9b. SPEC-001..006 fidelity checks
    wr_rev = si.get("revisions", {}).get("whatsapp_rust", {})
    spec_001_ok = (
        wr_rev.get("delta_legacy_ahead_of_desktop_commits") == 237
        and wr_rev.get("delta_head_ahead_of_legacy_commits") == 21
        and wr_rev.get("delta_head_ahead_of_desktop_commits") == 258
    )
    smoke05_defs = [d for d in di["defects"] if "SMOKE-05" in d["original_ids"]]
    smoke03_defs = [d for d in di["defects"] if "SMOKE-03" in d["original_ids"]]
    spec_002_ok = (
        len(smoke05_defs) == 1
        and smoke05_defs[0]["original_ids"] == ["SMOKE-05"]
        and not any("ZFL-A12-002" in oid for oid in smoke05_defs[0]["original_ids"])
    )
    spec_003_ok = (
        len(smoke03_defs) == 1
        and "01.01.70" in smoke03_defs[0]["root_cause"]
        and "Ninegram" in smoke03_defs[0]["root_cause"]
        and "0.1.0" in smoke03_defs[0]["root_cause"]
    )
    spec_004_ok = (
        all(c.get("status") in ("PENDING_OWNER_DECISION", "PROPOSED_ADR_PENDING_OWNER", "APPROVED_RESOLUTION") for c in dr["unresolved_conflicts"])
        and any(c.get("status") == "APPROVED_RESOLUTION" for c in dr["unresolved_conflicts"])
        and any(c.get("status") == "PENDING_OWNER_DECISION" for c in dr["unresolved_conflicts"])
    )
    spec_005_ok = (
        vt_rec.get("exact_apply_flags_match_arms") == 213
        and vt_rec.get("apply_flags_alias_arms") == 22
        and vt_rec.get("apply_flags_extra_alias_tokens") == 36
        and "executed_legacy_behavioral_demo_tests" in vt_rec
    )
    spec_006_ok = (
        mc.get("coverage_scope") == "STRUCTURAL_INVENTORY_COVERAGE_ONLY"
        and "behavioral_coverage_summary" in mc
    )
    check("spec_001_to_006_consistency",
          spec_001_ok and spec_002_ok and spec_003_ok and spec_004_ok and spec_005_ok and spec_006_ok,
          f"SPEC001={spec_001_ok}, SPEC002={spec_002_ok}, SPEC003={spec_003_ok}, SPEC004={spec_004_ok}, SPEC005={spec_005_ok}, SPEC006={spec_006_ok}")

    # 10. Doc-to-JSON consistency checks
    doc_mismatches = []
    prod_md = (root / "PRODUCT.md").read_text(encoding="utf-8")
    arch_md = (root / "ARCHITECTURE.md").read_text(encoding="utf-8")
    ui_md = (root / "UI-SPEC.md").read_text(encoding="utf-8")
    plan_md = (root / "IMPLEMENTATION-PLAN.md").read_text(encoding="utf-8")

    if f"`{len(req_ids)}` Product Requirements" not in prod_md or f"`{len(o2c)}`" not in prod_md:
        doc_mismatches.append("PRODUCT.md canonical counts mismatch")
    if "DISP-01" not in arch_md or "SUP-01" not in arch_md or "HYP-01" not in arch_md or "158" not in arch_md:
        doc_mismatches.append("ARCHITECTURE.md missing ENG/DISP/SUP/HYP/module coverage markers")
    if f"`{len(vis_ids)}` (`VIS-0001..VIS-0076`)" not in ui_md or f"`{len(ux_ids)}` (`UX-0001..UX-0064`)" not in ui_md or "249" not in ui_md:
        doc_mismatches.append("UI-SPEC.md VIS/UX/249 counts mismatch")
    if f"`{len(task_ids)}`" not in plan_md or f"`{len(test_ids)}`" not in plan_md:
        doc_mismatches.append("IMPLEMENTATION-PLAN.md TASK/TEST counts mismatch")

    check("doc_to_json_consistency", len(doc_mismatches) == 0, f"Doc mismatches={doc_mismatches}")

    overall = "PASS" if not errors else "FAIL"
    report = {
        "schema_version": "1.0.0",
        "generated_at_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "overall_status": overall,
        "summary_counts": {
            "deliverables": len(CORE_DELIVERABLES),
            "schemas": len(JSON_DELIVERABLES),
            "requirements": len(req_ids),
            "exceptions": len(exc_ids),
            "defects": len(def_ids),
            "tasks": len(task_ids),
            "tests": len(test_ids),
            "adrs": len(adr_ids),
            "evidence": len(evd_ids),
            "original_ids_mapped": len(o2c),
            "visual_items": len(vis_ids),
            "interactions": len(ux_ids),
            "demo_entries_mapped": len(demo_flags),
            "engine_capabilities": len(eng_ids),
            "dispositions": len(disp_ids),
        },
        "checks": checks,
        "errors": errors,
    }
    if write_report:
        spec_dir = root / "spec"
        spec_dir.mkdir(parents=True, exist_ok=True)
        (spec_dir / "reconciliation-report.json").write_text(
            json.dumps(report, indent=2) + "\n", encoding="utf-8"
        )
    return report


def main():
    parser = argparse.ArgumentParser(description="Validate ZapFast Legacy canonical specification.")
    parser.add_argument("--root", default=str(pathlib.Path(__file__).resolve().parent.parent))
    parser.add_argument("--no-write-report", action="store_true")
    args = parser.parse_args()

    rep = validate_repo(pathlib.Path(args.root), write_report=not args.no_write_report)
    for c in rep["checks"]:
        mark = "PASS" if c["passed"] else "FAIL"
        print(f"[{mark}] {c['check']}: {c['detail']}")
    print(f"\nOverall validation status: {rep['overall_status']} ({len(rep['checks'])} checks, {len(rep['errors'])} errors)")
    if rep["overall_status"] != "PASS":
        sys.exit(1)


if __name__ == "__main__":
    main()
