#!/usr/bin/env python3
"""
Generate formal JSON Schema Draft 2020-12 documents under spec/schemas/*.schema.json
for all 21 canonical JSON deliverables plus spec/reconciliation-report.json.
"""
import json
import pathlib

REPO = pathlib.Path(__file__).resolve().parent.parent.parent
SCHEMAS_DIR = REPO / "spec/schemas"
SCHEMAS_DIR.mkdir(parents=True, exist_ok=True)


def s(schema_id, title, required, props, extra=True):
    return {
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": f"https://lmhdez.local/zapfast-legacy/spec/schemas/{schema_id}",
        "title": title,
        "type": "object",
        "required": required,
        "properties": props,
        "additionalProperties": extra,
    }


def str_prop():
    return {"type": "string", "minLength": 1}


def arr_str(pat=None, min_items=0):
    item = {"type": "string"}
    if pat:
        item["pattern"] = pat
    out = {"type": "array", "items": item}
    if min_items:
        out["minItems"] = min_items
    return out


def obj_array(required, props, min_items=1):
    return {
        "type": "array",
        "minItems": min_items,
        "items": {
            "type": "object",
            "required": required,
            "properties": props,
            "additionalProperties": True,
        },
    }


SCHEMAS = {
    "FEATURE-MATRIX.schema.json": s(
        "FEATURE-MATRIX.schema.json",
        "Canonical Product Feature Matrix",
        ["schema_version", "generated_at_utc", "owner_requirement", "counts", "requirements", "exceptions"],
        {
            "schema_version": {"type": ["integer", "string"]},
            "generated_at_utc": str_prop(),
            "owner_requirement": {"type": "string", "enum": ["FULL_PRODUCT_PARITY"]},
            "counts": {"type": "object"},
            "requirements": obj_array(
                ["id", "domain", "title", "description", "priority", "normative_disposition",
                 "version_applicability", "legacy_maturity", "visual_parity_status",
                 "original_ids", "task_ids", "test_ids", "defect_ids", "exception_ids", "adr_ids", "evidence_ids"],
                {
                    "id": {"type": "string", "pattern": "^REQ-\\d{4}$"},
                    "domain": str_prop(),
                    "title": str_prop(),
                    "description": str_prop(),
                    "priority": {"type": "string", "enum": ["P0", "P1", "P2"]},
                    "normative_disposition": str_prop(),
                    "version_applicability": str_prop(),
                    "legacy_maturity": str_prop(),
                    "visual_parity_status": str_prop(),
                    "original_ids": arr_str(min_items=1),
                    "task_ids": arr_str("^TASK-\\d{4}$", min_items=1),
                    "test_ids": arr_str("^TEST-\\d{4}$", min_items=1),
                    "defect_ids": arr_str("^DEF-\\d{4}$"),
                    "exception_ids": arr_str("^EXC-\\d{4}$"),
                    "adr_ids": arr_str("^ADR-\\d{4}$"),
                    "evidence_ids": arr_str("^EVD-\\d{4}$", min_items=1),
                },
            ),
            "exceptions": obj_array(
                ["id", "kind", "status", "title", "rationale", "constraint", "original_ids", "adr_ids"],
                {
                    "id": {"type": "string", "pattern": "^EXC-\\d{4}$"},
                    "kind": str_prop(),
                    "status": str_prop(),
                    "title": str_prop(),
                    "rationale": str_prop(),
                    "constraint": str_prop(),
                    "original_ids": arr_str(),
                    "adr_ids": arr_str("^ADR-\\d{4}$"),
                },
            ),
        },
    ),
    "DEFECT-INVENTORY.schema.json": s(
        "DEFECT-INVENTORY.schema.json",
        "Canonical Defect Inventory",
        ["schema_version", "generated_at_utc", "counts", "non_defect_notes", "defects"],
        {
            "schema_version": {"type": ["integer", "string"]},
            "generated_at_utc": str_prop(),
            "counts": {"type": "object"},
            "non_defect_notes": {"type": "array"},
            "defects": obj_array(
                ["id", "severity", "domain", "title", "root_cause", "symptoms",
                 "remediation_status", "affected_reqs", "remediation_tasks", "verification_tests",
                 "evidence_ids", "original_ids", "legacy_locations", "desktop_reference", "deduplication_note"],
                {
                    "id": {"type": "string", "pattern": "^DEF-\\d{4}$"},
                    "severity": {"type": "string", "enum": ["P0", "P1", "P2", "P3"]},
                    "domain": str_prop(),
                    "title": str_prop(),
                    "root_cause": str_prop(),
                    "symptoms": {"type": "array", "minItems": 1},
                    "remediation_status": str_prop(),
                    "affected_reqs": arr_str("^REQ-\\d{4}$", min_items=1),
                    "remediation_tasks": arr_str("^TASK-\\d{4}$", min_items=1),
                    "verification_tests": arr_str("^TEST-\\d{4}$", min_items=1),
                    "evidence_ids": arr_str("^EVD-\\d{4}$", min_items=1),
                    "original_ids": arr_str(min_items=1),
                },
            ),
        },
    ),
    "BACKLOG.schema.json": s(
        "BACKLOG.schema.json",
        "Canonical Implementation Backlog",
        ["schema_version", "generated_at_utc", "total_tasks", "tasks"],
        {
            "schema_version": {"type": ["integer", "string"]},
            "generated_at_utc": str_prop(),
            "total_tasks": {"type": "integer", "minimum": 1},
            "tasks": obj_array(
                ["id", "domain", "title", "phase", "depends_on", "historical_task_ids",
                 "acceptance_criteria", "status", "paths", "req_ids", "def_ids", "test_ids"],
                {
                    "id": {"type": "string", "pattern": "^TASK-\\d{4}$"},
                    "domain": str_prop(),
                    "title": str_prop(),
                    "phase": str_prop(),
                    "depends_on": arr_str("^TASK-\\d{4}$"),
                    "historical_task_ids": arr_str(),
                    "acceptance_criteria": arr_str(min_items=1),
                    "status": str_prop(),
                    "paths": {"type": "array"},
                    "req_ids": arr_str("^REQ-\\d{4}$"),
                    "def_ids": arr_str("^DEF-\\d{4}$"),
                    "test_ids": arr_str("^TEST-\\d{4}$", min_items=1),
                },
            ),
        },
    ),
    "ACCEPTANCE.schema.json": s(
        "ACCEPTANCE.schema.json",
        "Canonical Acceptance Test Matrix",
        ["schema_version", "generated_at_utc", "total_tests", "tests"],
        {
            "schema_version": {"type": ["integer", "string"]},
            "generated_at_utc": str_prop(),
            "total_tests": {"type": "integer", "minimum": 1},
            "tests": obj_array(
                ["id", "layer", "title", "checkpoint_criteria_ids", "req_ids", "def_ids", "task_ids", "status"],
                {
                    "id": {"type": "string", "pattern": "^TEST-\\d{4}$"},
                    "layer": str_prop(),
                    "title": str_prop(),
                    "checkpoint_criteria_ids": arr_str(),
                    "req_ids": arr_str("^REQ-\\d{4}$"),
                    "def_ids": arr_str("^DEF-\\d{4}$"),
                    "task_ids": arr_str("^TASK-\\d{4}$", min_items=1),
                    "status": str_prop(),
                },
            ),
        },
    ),
    "TRACEABILITY.schema.json": s(
        "TRACEABILITY.schema.json",
        "Many-to-Many Original-to-Canonical Traceability Graph",
        ["schema_version", "generated_at_utc", "summary_counts", "adrs", "evidence", "original_to_canonical"],
        {
            "schema_version": {"type": ["integer", "string"]},
            "generated_at_utc": str_prop(),
            "summary_counts": {"type": "object"},
            "adrs": obj_array(["id", "status", "title", "source"], {"id": {"type": "string", "pattern": "^ADR-\\d{4}$"}}),
            "evidence": obj_array(["id", "kind", "repo", "summary"], {"id": {"type": "string", "pattern": "^EVD-\\d{4}$"}}),
            "original_to_canonical": {"type": "object"},
        },
    ),
    "DEDUPLICATION-REPORT.schema.json": s(
        "DEDUPLICATION-REPORT.schema.json",
        "Semantic Deduplication Audit Report",
        ["schema_version", "generated_at_utc", "original_counts", "canonical_counts",
         "deduplication_summary", "defect_duplicate_groups", "requirement_merge_groups",
         "requirement_and_finding_splits", "superseded_entries", "unresolved_conflicts"],
        {
            "schema_version": {"type": ["integer", "string"]},
            "generated_at_utc": str_prop(),
            "original_counts": {"type": "object"},
            "canonical_counts": {"type": "object"},
            "deduplication_summary": {"type": "object"},
            "defect_duplicate_groups": {"type": "array"},
            "requirement_merge_groups": {"type": "array"},
            "requirement_and_finding_splits": {"type": "array"},
            "superseded_entries": {"type": "array"},
            "unresolved_conflicts": {"type": "array"},
        },
    ),
    "SOURCE-INVENTORY.schema.json": s(
        "SOURCE-INVENTORY.schema.json",
        "Four-Repo Source & History Inventory",
        ["schema_version", "generated_at_utc", "target_platform", "revisions", "counts",
         "zapfast_desktop_src_modules", "zapfast_desktop_post_c50a0d5_commits",
         "zapfast_legacy_ffi_exports", "zapfast_legacy_files", "ninegram_files",
         "evidence", "a13_cp29_new_crefs", "a13_cp29_new_findings"],
        {
            "schema_version": {"type": ["integer", "string"]},
            "generated_at_utc": str_prop(),
            "target_platform": {"type": "object"},
            "revisions": {"type": "object"},
            "counts": {"type": "object"},
            "zapfast_desktop_src_modules": {"type": "array", "minItems": 158},
            "zapfast_desktop_post_c50a0d5_commits": {"type": "array", "minItems": 1},
            "zapfast_legacy_ffi_exports": {"type": "array", "minItems": 1},
            "zapfast_legacy_files": {"type": "array", "minItems": 1},
            "ninegram_files": {"type": "array", "minItems": 1},
            "evidence": {"type": "array", "minItems": 1},
            "a13_cp29_new_crefs": {"type": "array", "minItems": 1},
            "a13_cp29_new_findings": {"type": "array", "minItems": 1},
        },
    ),
    "AUDIT-PROGRESS.schema.json": s(
        "AUDIT-PROGRESS.schema.json",
        "Audit & Reconciliation Progress Checkpoint",
        ["schema_version", "checkpoint_id", "updated_at_utc", "branch", "baseline_sha",
         "owner_requirement", "phase", "completed_units", "remaining_units",
         "exact_source_revisions", "unresolved_questions"],
        {
            "schema_version": {"type": ["integer", "string"]},
            "checkpoint_id": str_prop(),
            "updated_at_utc": str_prop(),
            "branch": str_prop(),
            "baseline_sha": {"type": "string", "pattern": "^[0-9a-f]{40}$"},
            "owner_requirement": str_prop(),
            "phase": str_prop(),
            "completed_units": arr_str(),
            "remaining_units": arr_str(),
            "exact_source_revisions": {"type": "object"},
            "unresolved_questions": {"type": "array"},
        },
    ),
    "DESIGN-TOKENS.schema.json": s(
        "DESIGN-TOKENS.schema.json",
        "ZapFast Design Tokens Specification",
        ["schema_version", "generated_at_utc", "upstream_baseline", "target_platform",
         "palette_schema_roles", "built_in_palettes", "preset_themes_expected_count",
         "legacy_current_palette", "vibrancy_and_tints", "typography", "spacing_and_layout",
         "contrast_and_wcag_rules"],
        {
            "schema_version": {"type": ["integer", "string"]},
            "generated_at_utc": str_prop(),
            "palette_schema_roles": {"type": "array", "minItems": 21},
            "built_in_palettes": {"type": "object"},
            "typography": {"type": "object"},
            "spacing_and_layout": {"type": "object"},
            "contrast_and_wcag_rules": {"type": "object"},
        },
    ),
    "ASSET-INVENTORY.schema.json": s(
        "ASSET-INVENTORY.schema.json",
        "Asset & License Clearance Inventory",
        ["schema_version", "generated_at_utc", "summary", "upstream_assets", "desktop_icon_enum", "legacy_assets", "linked_ids"],
        {
            "schema_version": {"type": ["integer", "string"]},
            "generated_at_utc": str_prop(),
            "summary": {"type": "object"},
            "upstream_assets": obj_array(
                ["path", "category", "size_bytes", "sha256", "license", "disposition", "rationale"],
                {"path": str_prop(), "sha256": {"type": "string", "pattern": "^[0-9a-f]{64}$"}},
            ),
            "desktop_icon_enum": {"type": "array", "minItems": 90},
            "legacy_assets": {"type": "array"},
            "linked_ids": {"type": "object"},
        },
    ),
    "COMPONENT-INVENTORY.schema.json": s(
        "COMPONENT-INVENTORY.schema.json",
        "Cross-Stack UI Component Inventory",
        ["schema_version", "generated_at_utc", "total_components", "components"],
        {
            "schema_version": {"type": ["integer", "string"]},
            "generated_at_utc": str_prop(),
            "total_components": {"type": "integer", "minimum": 1},
            "components": obj_array(
                ["component_id", "name", "desktop_source", "ninegram_donor", "legacy_current",
                 "legacy_fidelity", "target_ios_component", "key_subcomponents", "reqs", "tasks"],
                {"component_id": {"type": "string", "pattern": "^CMP-\\d{3}$"}},
            ),
        },
    ),
    "VISUAL-INVENTORY.schema.json": s(
        "VISUAL-INVENTORY.schema.json",
        "Visual Screens, States, Cards & Dialogs Inventory",
        ["schema_version", "generated_at_utc", "total_visual_items", "status_breakdown", "items"],
        {
            "schema_version": {"type": ["integer", "string"]},
            "generated_at_utc": str_prop(),
            "total_visual_items": {"type": "integer", "minimum": 1},
            "status_breakdown": {"type": "object"},
            "items": obj_array(
                ["id", "area", "name", "desktop_source", "legacy_visual_status",
                 "ios_target_pattern", "requires_ios9_adaptation", "reqs", "defs", "tasks", "tests"],
                {"id": {"type": "string", "pattern": "^VIS-\\d{4}$"}},
            ),
        },
    ),
    "INTERACTION-MATRIX.schema.json": s(
        "INTERACTION-MATRIX.schema.json",
        "Desktop-to-iPad Interaction Matrix",
        ["schema_version", "generated_at_utc", "total_interactions", "interactions"],
        {
            "schema_version": {"type": ["integer", "string"]},
            "generated_at_utc": str_prop(),
            "total_interactions": {"type": "integer", "minimum": 1},
            "interactions": obj_array(
                ["id", "area", "desktop_interaction", "ipad_touch_and_keyboard_adaptation",
                 "primary_req", "primary_task", "primary_test"],
                {"id": {"type": "string", "pattern": "^UX-\\d{4}$"}},
            ),
        },
    ),
    "VISUAL-TRACEABILITY.schema.json": s(
        "VISUAL-TRACEABILITY.schema.json",
        "Visual, Demo Flag & Interaction Traceability Matrix",
        ["schema_version", "generated_at_utc", "counts", "demo_flag_traceability",
         "visual_item_traceability", "interaction_traceability"],
        {
            "schema_version": {"type": ["integer", "string"]},
            "generated_at_utc": str_prop(),
            "counts": {"type": "object"},
            "demo_flag_traceability": obj_array(
                ["flag", "kind", "source_line", "source_file", "visual_items", "interactions", "reqs", "defs", "tasks", "tests"],
                {"flag": str_prop()},
            ),
            "visual_item_traceability": {"type": "array", "minItems": 1},
            "interaction_traceability": {"type": "array", "minItems": 1},
        },
    ),
    "SCREENSHOT-MANIFEST.schema.json": s(
        "SCREENSHOT-MANIFEST.schema.json",
        "Reference & Legacy Screenshot Evidence Manifest",
        ["schema_version", "generated_at_utc", "reference_desktop_commit", "capture_environment",
         "desktop_capture_status", "legacy_simulator_or_device_capture_status",
         "legacy_capture_blocker", "reference_captures", "planned_reference_scenarios"],
        {
            "schema_version": {"type": ["integer", "string"]},
            "generated_at_utc": str_prop(),
            "desktop_capture_status": str_prop(),
            "legacy_simulator_or_device_capture_status": str_prop(),
            "reference_captures": {"type": "array"},
            "planned_reference_scenarios": {"type": "array", "minItems": 1},
        },
    ),
    "VISUAL-DIFF-REPORT.schema.json": s(
        "VISUAL-DIFF-REPORT.schema.json",
        "Desktop vs Legacy Visual Diff Report",
        ["schema_version", "generated_at_utc", "physical_device_baseline",
         "automated_screenshot_comparison_status", "total_structural_visual_diffs", "diffs"],
        {
            "schema_version": {"type": ["integer", "string"]},
            "generated_at_utc": str_prop(),
            "total_structural_visual_diffs": {"type": "integer", "minimum": 1},
            "diffs": obj_array(
                ["diff_id", "surface", "severity", "desktop_reference", "legacy_observed",
                 "root_cause", "disposition", "reqs", "defs", "tasks", "tests"],
                {"diff_id": {"type": "string", "pattern": "^VDIFF-\\d{2}$"}},
            ),
        },
    ),
    "VISUAL-ACCEPTANCE.schema.json": s(
        "VISUAL-ACCEPTANCE.schema.json",
        "Visual Parity Acceptance Gates",
        ["schema_version", "generated_at_utc", "owner_requirement",
         "overall_visual_signoff_status", "blocked_physical_checks",
         "visual_acceptance_criteria_count", "criteria"],
        {
            "schema_version": {"type": ["integer", "string"]},
            "generated_at_utc": str_prop(),
            "blocked_physical_checks": {"type": "array"},
            "visual_acceptance_criteria_count": {"type": "integer", "minimum": 1},
            "criteria": obj_array(
                ["vis_id", "name", "area", "legacy_current_status", "reference_spec_ready",
                 "automated_layout_test", "physical_visual_parity_gate", "physical_acceptance_status", "pass_criteria"],
                {"vis_id": {"type": "string", "pattern": "^VIS-\\d{4}$"}},
            ),
        },
    ),
    "ENGINE-CAPABILITY-MATRIX.schema.json": s(
        "ENGINE-CAPABILITY-MATRIX.schema.json",
        "Protocol Engine Capability Comparison Matrix",
        ["schema_version", "generated_at_utc", "revisions", "capabilities"],
        {
            "schema_version": {"type": ["integer", "string"]},
            "generated_at_utc": str_prop(),
            "revisions": {"type": "object"},
            "capabilities": obj_array(
                ["id", "area", "commit", "available_in", "absent_in_desktop_pin",
                 "legacy_wired", "title", "impact", "recommended_action"],
                {"id": {"type": "string", "pattern": "^ENG-\\d{3}$"}},
            ),
        },
    ),
    "UPSTREAM-COMPARISON.schema.json": s(
        "UPSTREAM-COMPARISON.schema.json",
        "Four-Way Upstream vs Legacy Subsystem Comparison",
        ["schema_version", "generated_at_utc", "subsystems"],
        {
            "schema_version": {"type": ["integer", "string"]},
            "generated_at_utc": str_prop(),
            "subsystems": obj_array(
                ["subsystem", "desktop_0_21_3", "legacy", "ninegram", "native_ios", "assessment"],
                {"subsystem": str_prop()},
            ),
        },
    ),
    "ARCHITECTURAL-DISPOSITIONS.schema.json": s(
        "ARCHITECTURAL-DISPOSITIONS.schema.json",
        "Architectural Engineering Dispositions",
        ["schema_version", "generated_at_utc", "allowed_dispositions", "dispositions"],
        {
            "schema_version": {"type": ["integer", "string"]},
            "generated_at_utc": str_prop(),
            "allowed_dispositions": {"type": "array", "minItems": 5},
            "dispositions": obj_array(
                ["id", "subsystem", "disposition", "secondary_dispositions", "source_revisions",
                 "evidence", "rationale", "alternatives", "tradeoffs", "risks", "tests"],
                {"id": {"type": "string", "pattern": "^DISP-\\d{2}$"}},
            ),
        },
    ),
    "SUPERIORITY-EVIDENCE.schema.json": s(
        "SUPERIORITY-EVIDENCE.schema.json",
        "Demonstrated Superiority & Unvalidated Hypotheses",
        ["schema_version", "generated_at_utc", "demonstrated_superiority", "unvalidated_hypotheses"],
        {
            "schema_version": {"type": ["integer", "string"]},
            "generated_at_utc": str_prop(),
            "demonstrated_superiority": obj_array(
                ["id", "claim", "basis", "qualification_status"],
                {"id": {"type": "string", "pattern": "^SUP-\\d{2}$"}},
            ),
            "unvalidated_hypotheses": obj_array(
                ["id", "hypothesis", "status", "required_test"],
                {"id": {"type": "string", "pattern": "^HYP-\\d{2}$"}},
            ),
        },
    ),
}

for fname, schema in SCHEMAS.items():
    p = SCHEMAS_DIR / fname
    p.write_text(json.dumps(schema, indent=2) + "\n")
print(f"Wrote {len(SCHEMAS)} JSON schema files into {SCHEMAS_DIR}")
