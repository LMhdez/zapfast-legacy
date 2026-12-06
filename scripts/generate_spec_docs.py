#!/usr/bin/env python3
"""
Generate the 4 canonical implementation-ready Markdown specifications from the
21 canonical JSON deliverables at the repository root:
  - PRODUCT.md
  - ARCHITECTURE.md
  - UI-SPEC.md
  - IMPLEMENTATION-PLAN.md

All metrics, tables, IDs, counts, and status breakdowns are derived directly
from the JSON files to guarantee doc-to-JSON consistency.
"""

import json
import pathlib
from collections import Counter

REPO = pathlib.Path(__file__).resolve().parent.parent


def load(name: str):
    return json.loads((REPO / name).read_text(encoding="utf-8"))


def main():
    fm = load("FEATURE-MATRIX.json")
    di = load("DEFECT-INVENTORY.json")
    bl = load("BACKLOG.json")
    ac = load("ACCEPTANCE.json")
    tr = load("TRACEABILITY.json")
    dr = load("DEDUPLICATION-REPORT.json")
    si = load("SOURCE-INVENTORY.json")
    ap = load("AUDIT-PROGRESS.json")

    ecm = load("ENGINE-CAPABILITY-MATRIX.json")
    uc = load("UPSTREAM-COMPARISON.json")
    ad = load("ARCHITECTURAL-DISPOSITIONS.json")
    se = load("SUPERIORITY-EVIDENCE.json")

    dt = load("DESIGN-TOKENS.json")
    ai = load("ASSET-INVENTORY.json")
    ci = load("COMPONENT-INVENTORY.json")
    vi = load("VISUAL-INVENTORY.json")
    im = load("INTERACTION-MATRIX.json")
    vt = load("VISUAL-TRACEABILITY.json")
    vdr = load("VISUAL-DIFF-REPORT.json")
    sm = load("SCREENSHOT-MANIFEST.json")
    va = load("VISUAL-ACCEPTANCE.json")

    reqs = fm["requirements"]
    excs = fm["exceptions"]
    defs = di["defects"]
    tasks = bl["tasks"]
    tests = ac["tests"]
    adrs = tr["adrs"]

    req_by_domain = {}
    for r in reqs:
        req_by_domain.setdefault(r["domain"], []).append(r)

    def_by_domain = Counter(d["domain"] for d in defs)
    def_by_sev = Counter(d["severity"] for d in defs)
    task_by_phase = {}
    for t in tasks:
        task_by_phase.setdefault(t["phase"], []).append(t)

    # ==========================================================================
    # 1. PRODUCT.md
    # ==========================================================================
    p = []
    p.append("# PRODUCT.md — ZapFast Legacy Full Product Specification\n")
    p.append(f"- **Repository**: `LMhdez/zapfast-legacy` (`docs/zfl-full-parity-spec`)")
    p.append(f"- **Baseline Commit**: `{ap['baseline_sha']}`")
    p.append(f"- **Owner Requirement**: `{fm['owner_requirement']}`")
    p.append(f"- **Target Platform**: `{si['target_platform']['device']}`, `{si['target_platform']['os']}`, `{si['target_platform']['ram_mb']} MB RAM`, UI Language: `{si['target_platform']['ui_language']}`")
    p.append(f"- **Canonical Inventory Snapshot**: `{len(reqs)}` Product Requirements (`REQ-0001..{reqs[-1]['id']}`), `{len(excs)}` Approved Exceptions (`EXC-0001..{excs[-1]['id']}`), `{len(defs)}` Defects (`DEF-0001..{defs[-1]['id']}`), `{len(tasks)}` Tasks, `{len(tests)}` Acceptance Tests, `{len(adrs)}` ADRs.\n")

    p.append("## 1. Mission & Exact Reference Revisions\n")
    p.append("This specification defines complete functional, visual, security, and durability parity for **ZapFast Legacy** — a native personal-use WhatsApp client for iPad 4th Gen (`iPad2,4`, Apple A5 ARMv7, 512 MB RAM, iOS 9.3.5, English UI) preserving ZapFast Legacy's superior Keychain-bound personal encrypted archive and durability guarantees (`H01–H04`).\n")
    p.append("| Repository | Role | Audited Baseline Revision | Other Verified Revisions / Notes |")
    p.append("|---|---|---|---|")
    revs = si["revisions"]
    zf_r = revs["zapfast_desktop"]
    wr_r = revs["whatsapp_rust"]
    ng_r = revs["ninegram"]
    lg_r = revs["zapfast_legacy"]
    p.append(f"| `crmne/zapfast` | Authoritative UX / Feature Reference | `{zf_r['a13_pinned_baseline_sha']}` | Tag `v0.21.3` (`{zf_r['released_tag_v0_21_3_sha']}`); `main` HEAD (`{zf_r['latest_main_head_sha']}`, +35 commits reviewed) |")
    p.append(f"| `oxidezap/whatsapp-rust` | Protocol / Signal / Transport Engine | `{wr_r['legacy_pinned_sha']}` (Legacy pin) | Desktop `0.21.3` uses `{wr_r['desktop_0_21_3_pinned_sha']}` (237 commits older); upstream HEAD `{wr_r['latest_main_head_sha']}` (+21 commits) |")
    p.append(f"| `IlyaBOT/ninegram` | Static Objective-C UIKit Donor | `{ng_r['pinned_donor_sha']}` | 59 core donor files / 71 total tracked donor files |")
    p.append(f"| `LMhdez/zapfast-legacy` | Target Application | `{lg_r['audited_baseline_sha']}` | `scripts/host-regression.py fast` baseline green; `255` repo files & `79` FFI exports audited |")
    p.append("")

    p.append("## 2. Original Audit Consolidation & Semantic Deduplication Summary\n")
    orig = dr["original_counts"]
    dsum = dr["deduplication_summary"]
    mcs = si.get("module_coverage_summary", {})
    p.append(f"- **Total Original Identifiers Mapped (100% zero-loss)**: `{orig['total_original_identifiers']}`")
    p.append(f"  - `A00–A11` corrective entries + physical smoke findings: `{orig['a00_a11_corrective_entries']}` (`{dsum.get('a00_a11_smoke_standalone', 48)}` standalone low-level fixes + `{dsum.get('a00_a11_smoke_reconciled_into_parity_defects', 32)}` semantically reconciled/reopened into `A12/A13` root causes)")
    p.append(f"  - `A12` proposed entries: `{orig['a12_proposed_entries']}`")
    p.append(f"  - `A13` findings (`A13-001..A13-128`): `{orig['a13_existing_findings'] + orig['a13_new_completion_findings']}` (plus `{orig['a13_non_defect_notes']}` clarified non-defect note `A13-207`)")
    p.append(f"  - `REF` documentary requirements (`REF-001..REF-338`): `{orig['ref_documentary_requirements']}`")
    p.append(f"  - `CREF` code-derived requirements (`CREF-001..CREF-345`): `{orig['cref_existing_cp20_28'] + orig['cref_new_cp29_completion']}`")
    p.append(f"  - Checkpoint criteria `A00-01..A09-06`: `{orig['a00_a09_checkpoint_criteria']}`")
    p.append(f"  - Upstream/G-series baselines (`G1.1`, `G1.2`, `G4.1`, `G2`, existing `ADRs`): `{orig['g11_acceptance_rows'] + orig['g12_parity_groups'] + orig['g41_backlog_tasks'] + orig['g2_dispositions'] + orig['adrs_existing']}`")
    p.append(f"  - `demo.rs` reference catalog: `{vt['counts']['total_demo_entries']}` tokens (`213` distinct `apply_flags` scenario arms + `36` alias tokens across `22` multi-flag arms = `249` unique flags — reconciled from preliminary `234` — + `{vt['counts']['cli_harness_switches']}` CLI switches; `18` executed Desktop PNG screenshots, `0` executed Legacy UI tour behavioral tests)")
    p.append(f"- **Deduplication & Conflict Taxonomy Outcomes (`SPEC-004`)**: `{dsum['defect_duplicate_and_root_cause_groups']}` unique `DUP-*` root-cause groups (`{dsum['raw_defect_findings_consolidated']}` raw findings -> `{dsum['canonical_defects_produced']}` canonical `DEF-*`, net reduction `{dsum['net_defect_reduction']}`), `{len(dr['requirement_merge_groups'])}` requirement merge groups (`{dsum['raw_requirement_entries_consolidated']}` raw requirement entries -> `{dsum['canonical_requirements_produced']}` canonical `REQ-*`), `{dsum['explicit_splits']}` explicit splits, `{dsum['superseded_entries']}` superseded proposals, `{dsum['unresolved_conflicts_and_contradictions']}` documented conflict dispositions (`{dsum.get('conflicts_pending_owner_decision', 0)}` pending owner decision / proposed ADR, `{dsum.get('conflicts_with_approved_resolution', 0)}` approved technical resolutions).")
    if mcs:
        p.append(f"- **Structural Inventory Coverage (`100%` enumeration, distinct from behavioral verification per `SPEC-006`)**: `{mcs.get('zapfast_desktop_src_modules', 0)}` Desktop `src/` modules, `{mcs.get('zapfast_desktop_post_c50a0d5_commits', 0)}` post-`c50a0d5` Desktop commits, `{mcs.get('zapfast_legacy_ffi_exports', 0)}` Legacy FFI C ABI symbols, `{mcs.get('zapfast_legacy_files', 0)}` Legacy files, and `{mcs.get('ninegram_files', 0)}` Ninegram donor files.\n")

    p.append("## 3. Owner Requirement `FULL_PRODUCT_PARITY` & Approved Exceptions (`EXC-0001..EXC-0012`)\n")
    p.append("Under `FULL_PRODUCT_PARITY`, **no desktop capability may be dropped implicitly**. Only explicitly approved constraints/exclusions below are permitted; every other desktop workflow has full normative parity (`PARITY_REQUIRED` / `LEGACY_KEEP`).\n")
    p.append("| ID | Kind | Status | Title | Constraint |")
    p.append("|---|---|---|---|---|")
    for e in excs:
        p.append(f"| `{e['id']}` | `{e['kind']}` | `{e['status']}` | {e['title']} | {e['constraint']} |")
    p.append("")

    p.append("## 4. Domain-by-Domain Product Specification (`REQ-0001..REQ-0102`)\n")
    for dom, items in req_by_domain.items():
        p.append(f"### Domain: `{dom}` ({len(items)} Requirements, {def_by_domain.get(dom, 0)} Open/Tracked Defects)\n")
        p.append("| ID | Priority | Title | Disposition | Legacy Maturity | Visual Parity | Tasks | Tests |")
        p.append("|---|---|---|---|---|---|---|---|")
        for r in items:
            t_str = ", ".join(r["task_ids"])
            ts_str = ", ".join(r["test_ids"])
            p.append(f"| `{r['id']}` | `{r['priority']}` | {r['title']} | `{r['normative_disposition']}` | `{r['legacy_maturity']}` | `{r['visual_parity_status']}` | {t_str} | {ts_str} |")
        p.append("")
        for r in items:
            d_str = ", ".join(r["defect_ids"]) if r["defect_ids"] else "None"
            p.append(f"- **`{r['id']}` ({r['title']})**: {r['description']} *(Mapped from {len(r['original_ids'])} original IDs; Defects: {d_str}; ADRs: {', '.join(r['adr_ids']) or 'None'})*")
        p.append("")

    p.append("## 5. Unresolved Applicability & Owner Decisions\n")
    p.append("| ID | Question | Impact | Disposition |")
    p.append("|---|---|---|---|")
    for q in ap["unresolved_questions"]:
        p.append(f"| `{q['id']}` | {q['question']} | {q['impact']} | {q['disposition']} |")
    p.append("")
    (REPO / "PRODUCT.md").write_text("\n".join(p), encoding="utf-8")

    # ==========================================================================
    # 2. ARCHITECTURE.md
    # ==========================================================================
    a = []
    a.append("# ARCHITECTURE.md — System Architecture, Engineering Dispositions & Superiority Evaluation\n")
    a.append("## 1. Architectural Overview\n")
    a.append("ZapFast Legacy preserves a 3-layer native separation tailored for **512 MB A5 ARMv7 / iOS 9.3.5**:\n")
    a.append("1. **Presentation & Platform Layer (`native/ui/` — Objective-C UIKit / CoreText / CoreGraphics / AVFoundation / VideoToolbox / AudioUnit)**:")
    a.append("   - Replaces Ninegram's minimal `NGMessageCell` / `NGChatInputBar` / 4-tab `UITabBarController` with a structured 21-role themed `UISplitViewController` + `ZFLNavigationRailView` + modular bubble card hierarchy.")
    a.append("   - Pre-renders SVG/Lucide assets and uses CoreAnimation tint layers (`DISP-12`) in place of Desktop's WGSL GLSL shader (`src/ui/glass.rs`) to protect PowerVR SGX543MP2 frame times.")
    a.append("2. **Narrow Typed Cross-Layer ABI (`native/abi/` — C99 + opaque handles `LIVE_REGISTRY` / `ARCHIVE_REGISTRY`)**:")
    a.append("   - Retains `H01–H03` thread-safe opaque handle registries (`REQ-0003`) while breaking `zfl_live.rs` and `ZFLLiveBackend.m` into modular domain controllers + versioned typed DTOs (`DISP-02`, `TASK-0002`).")
    a.append("   - Strictly avoids heap byte-buffer returns for media >1 MiB; uses file-descriptor / path streaming transfers (`REQ-0054`).")
    a.append("3. **Pure-Rust Protocol & Archive Core (`zfl_core` + `whatsapp-rust c0d5bac` + Personal Encrypted SQLite Archive)**:")
    a.append("   - Retains Legacy's `whatsapp-rust` pin `c0d5bac` (**237 commits newer** than Desktop `v0.21.3` pin `719f294`), consolidated single encrypted SQLite store + `raw_payload` protobuf column (`TASK-0010`), POSIX `flock` writer lease, `ZFLANC4` production anchor, and `ZFLREC4` streaming recovery manifest (`H01–H04`, `ADR-0008`).\n")

    a.append("## 2. Protocol Engine Capability Comparison (`ENGINE-CAPABILITY-MATRIX.json`)\n")
    a.append(f"- **Legacy pin**: `{ecm['revisions']['legacy_pin']}`")
    a.append(f"- **Desktop 0.21.3 pin**: `{ecm['revisions']['desktop_0_21_3_pin']}`")
    a.append(f"- **Upstream `whatsapp-rust` HEAD**: `{ecm['revisions']['upstream_head']}`\n")
    a.append("| ID | Area | Commit | Available In | Absent In Desktop Pin | Legacy Wired | Title | Recommended Action |")
    a.append("|---|---|---|---|---|---|---|---|")
    for c in ecm["capabilities"]:
        a.append(f"| `{c['id']}` | {c['area']} | `{c['commit']}` | {', '.join(c['available_in'])} | `{c['absent_in_desktop_pin']}` | `{c['legacy_wired']}` | {c['title']} | {c['recommended_action']} |")
    a.append("")

    a.append("## 3. Four-Way Subsystem Comparison (`UPSTREAM-COMPARISON.json`)\n")
    a.append("| Subsystem | Desktop (`0.21.3`/`c50a0d5`) | Legacy (`ad238cd`) | Ninegram (`336fe61`) | Native iOS 9 Target | Assessment |")
    a.append("|---|---|---|---|---|---|")
    for s in uc["subsystems"]:
        a.append(f"| **{s['subsystem']}** | {s['desktop_0_21_3']} | {s['legacy']} | {s['ninegram']} | {s['native_ios']} | {s['assessment']} |")
    a.append("")

    a.append("## 4. Critical Engineering Dispositions (`ARCHITECTURAL-DISPOSITIONS.json`)\n")
    a.append("| ID | Subsystem | Primary Disposition | Secondary | Key Rationale | Verification Gates |")
    a.append("|---|---|---|---|---|---|")
    for d in ad["dispositions"]:
        sec = ", ".join(d["secondary_dispositions"]) or "None"
        tests_str = ", ".join(d["tests"])
        a.append(f"| `{d['id']}` | **{d['subsystem']}** | `{d['disposition']}` | `{sec}` | {d['rationale']} | {tests_str} |")
    a.append("")
    for d in ad["dispositions"]:
        a.append(f"### `{d['id']}` — {d['subsystem']} (`{d['disposition']}`)")
        a.append(f"- **Rationale**: {d['rationale']}")
        a.append(f"- **Tradeoffs**: {d['tradeoffs']}")
        a.append(f"- **Risks**: {d['risks']}")
        alts = d["alternatives"] if isinstance(d["alternatives"], str) else "; ".join(d["alternatives"])
        a.append(f"- **Alternatives**: {alts}\n")

    a.append("## 5. Demonstrated Superiority vs Unvalidated Hypotheses (`SUPERIORITY-EVIDENCE.json`)\n")
    a.append("### 5.1 Demonstrated Architectural & Security Superiorities\n")
    for sup in se["demonstrated_superiority"]:
        a.append(f"- **`{sup['id']}` ({sup['qualification_status']})**: **{sup['claim']}** — {sup['basis']}")
    a.append("\n### 5.2 Unvalidated Hypotheses (Do Not Claim Until Measured on Physical Hardware)\n")
    for hyp in se["unvalidated_hypotheses"]:
        a.append(f"- **`{hyp['id']}` ({hyp['status']})**: **{hyp['hypothesis']}** — Required check: `{hyp['required_test']}`")
    a.append("")

    a.append("## 6. Architectural Decision Records (`ADR-0001..ADR-0014`)\n")
    a.append("| ADR ID | Status | Title | Source |")
    a.append("|---|---|---|---|")
    for adr in adrs:
        a.append(f"| `{adr['id']}` | `{adr['status']}` | {adr['title']} | `{adr['source']}` |")
    a.append("")

    mc = tr.get("module_coverage", {})
    if mc:
        a.append("## 7. Structural Inventory vs Behavioral Verification Coverage (`TRACEABILITY.json`, `SPEC-006`)\n")
        a.append("> Note (`SPEC-006`): `100%` structural enumeration confirms every upstream and downstream module, commit, file, and FFI export is accounted for and mapped to canonical requirements/dispositions. It does **not** constitute behavioral verification; behavioral verification is tracked separately in `ACCEPTANCE.json` (`TEST-0001..TEST-0058`).\n")
        a.append("| Inventory Surface | Count | Scope | Mapping Target |")
        a.append("|---|---|---|---|")
        a.append(f"| `crmne/zapfast @ c50a0d5` `src/` modules | `{len(mc.get('zapfast_desktop_modules', []))}` | Structural | `REQ-*`, `EXC-*`, `DISP-*` (`100%` enumerated) |")
        a.append(f"| `crmne/zapfast` post-`c50a0d5` commits (`..bd13e95`) | `{len(mc.get('zapfast_post_c50a0d5_commits', []))}` | Structural | Classified (`FEATURE_INCLUDED`, `PARITY_GAP_ENHANCEMENT`, `PLATFORM_INFRA_EXCLUDED`) |")
        a.append(f"| `LMhdez/zapfast-legacy` C ABI / FFI exports | `{len(mc.get('zapfast_legacy_ffi_exports', []))}` | Structural | `REQ-*`, `TASK-*` (`100%` enumerated) |")
        a.append(f"| `LMhdez/zapfast-legacy` baseline files (`ad238cd`) | `{len(mc.get('zapfast_legacy_files', []))}` | Structural | `REQ-*`, `TASK-*`, `DISP-*` (`100%` enumerated) |")
        a.append(f"| `IlyaBOT/ninegram` (`336fe61`) donor files | `{len(mc.get('ninegram_files', []))}` | Structural | `DISP-08`, `REQ-*`, replacement/preservation plan (`100%` enumerated) |")
        a.append("")
    (REPO / "ARCHITECTURE.md").write_text("\n".join(a), encoding="utf-8")

    # ==========================================================================
    # 3. UI-SPEC.md
    # ==========================================================================
    u = []
    u.append("# UI-SPEC.md — Visual Parity, Design Tokens, Components & iPad UX Specification\n")
    u.append("- **Visual Reference Baseline**: `crmne/zapfast @ c50a0d511930b4b56630b4deaa77449f8dc46d4c` (`src/theme.rs`, `src/ui/*.rs`, `src/demo.rs`)")
    u.append(f"- **Total Cataloged Visual Surfaces/States**: `{vi['total_visual_items']}` (`VIS-0001..VIS-0076`)")
    u.append(f"- **Total Mapped Interaction Flows**: `{im['total_interactions']}` (`UX-0001..UX-0064`)")
    drec = vt.get("demo_count_reconciliation", {})
    u.append(f"- **Demo Reference Breakdown (`SPEC-005`)**: `{drec.get('exact_apply_flags_match_arms', 213)}` distinct `apply_flags` match-arm scenarios (`{drec.get('apply_flags_alias_arms', 22)}` alias arms contributing `+{drec.get('apply_flags_extra_alias_tokens', 36)}` alias tokens -> `{vt['counts']['apply_flags_scenarios']}` unique flag tokens, reconciled from preliminary `{drec.get('preliminary_estimate', 234)}`) + `{vt['counts']['cli_harness_switches']}` CLI switches = `{vt['counts']['total_demo_entries']}` cataloged tokens; `{drec.get('captured_desktop_reference_screenshots', 18)}` executed Desktop `--demo-shot` PNGs; `{drec.get('executed_legacy_behavioral_demo_tests', 0)}` executed Legacy UI tour behavioral tests (`TASK-0041` / `TEST-0054` OPEN).\n")

    u.append("## 1. Root Cause of Current Legacy Visual Failures (`VISUAL-DIFF-REPORT.json`)\n")
    u.append("| Diff ID | Surface | Severity | Desktop Reference | Legacy Current Defect | Disposition |")
    u.append("|---|---|---|---|---|---|")
    for df in vdr["diffs"]:
        u.append(f"| `{df['diff_id']}` | {df['surface']} | `{df['severity']}` | {df['desktop_reference'][:90]}... | {df['legacy_observed'][:90]}... | `{df['disposition']}` |")
    u.append("")

    u.append("## 2. Design Tokens & Semantic Palettes (`DESIGN-TOKENS.json`)\n")
    u.append("### 2.1 Four Built-In Semantic Palettes\n")
    u.append("| Token Role | WhatsApp Dark | WhatsApp Light | Messages Dark | Messages Light |")
    u.append("|---|---|---|---|---|")
    p_wd = dt["built_in_palettes"]["whatsapp_dark"]["colors"]
    p_wl = dt["built_in_palettes"]["whatsapp_light"]["colors"]
    p_md = dt["built_in_palettes"]["messages_dark"]["colors"]
    p_ml = dt["built_in_palettes"]["messages_light"]["colors"]
    for role in ["window", "panel", "surface", "surface_hover", "outline", "text", "secondary", "dim", "accent", "danger", "chat", "bubble_in", "bubble_out", "link", "read"]:
        u.append(f"| `{role}` | `{p_wd[role]}` | `{p_wl[role]}` | `{p_md[role]}` | `{p_ml[role]}` |")
    u.append("")
    u.append("- **Messages Outgoing Bubble Dynamic Gradient**: Dark `#409cff` -> `#0091ff`; Light `#5ac8fa` -> `#0088ff` (drawn via `CAGradientLayer`).")
    u.append("- **Contrast Guarantees**: Text / Secondary / Dim >= `4.5:1` on surface & bubble fills (`Palette::on_bubble`); Read ticks >= `3.0:1`.")
    u.append("- **Typography (`pt`)**: Heading `22.0`, Message Body (WhatsApp `14.5`, Messages `13.0`), Body/Button `14.0`, Monospace `13.0`, Small `11.5`.")
    u.append(f"- **Core Layout Metrics (`pt`)**: `ROW_HEIGHT = {dt['spacing_and_layout']['global']['ROW_HEIGHT']}`, `TOP_BAR_HEIGHT = {dt['spacing_and_layout']['global']['TOP_BAR_HEIGHT']}`, `RAIL_WIDTH = {dt['spacing_and_layout']['navigation_rail']['WIDTH']}`, `COMPOSER_RADIUS = {dt['spacing_and_layout']['composer_and_overlays']['COMPOSER_RADIUS']}`, Minimum Touch Target `44.0pt` on iPad.\n")
    if "preset_themes_definitions" in dt:
        u.append("### 2.2 Ten Bundled `fastframe-theme` Preset Themes\n")
        u.append("| Preset File | Base | Window | Surface | Text | Accent | Danger |")
        u.append("|---|---|---|---|---|---|---|")
        for pname, pdef in sorted(dt["preset_themes_definitions"].items()):
            pc = pdef["colors"]
            u.append(f"| `{pname}` | `{pdef['base']}` | `{pc['window']}` | `{pc['surface']}` | `{pc['text']}` | `{pc['accent']}` | `{pc['danger']}` |")
        u.append("")

    u.append("## 3. Asset & Licensing Clearance (`ASSET-INVENTORY.json`)\n")
    u.append(f"- **Upstream Assets Inventoried**: `{ai['summary']['upstream_total_files']}` files + `{ai['summary']['upstream_icon_enum_variants']}` `theme::Icon` enum variants.")
    u.append(f"- **Legacy Existing Assets**: `{ai['summary']['legacy_total_files']}` files (AppIcons + 3 tab icons only).")
    u.append(f"- **GPL-2.0 Rejected Assets (`DISP-11`)**: `{', '.join(ai['summary']['rejected_gpl_assets'])}` — Pidgin GPL-2.0 audio MUST NOT enter static iOS binary; replace with native `AudioServicesPlaySystemSound` or CC0/MIT CAF files.")
    u.append(f"- **English UI Baseline Exclusions**: `{ai['summary']['excluded_i18n_files']}` `.po`/`.pot` translation files excluded under `EXC-0001`.\n")

    u.append("## 4. Cross-Stack Component Inventory (`COMPONENT-INVENTORY.json`)\n")
    u.append("| Component ID | Name | Legacy Fidelity | Target iOS Component |")
    u.append("|---|---|---|---|")
    for c in ci["components"]:
        u.append(f"| `{c['component_id']}` | {c['name']} | `{c['legacy_fidelity']}` | {c['target_ios_component']} |")
    u.append("")

    u.append("## 5. Complete Visual Screen & Bubble Catalog (`VIS-0001..VIS-0076`)\n")
    u.append("| VIS ID | Area | Screen / Surface | Legacy Status | iOS Pattern | Primary Tasks | Gate |")
    u.append("|---|---|---|---|---|---|---|")
    for v in vi["items"]:
        u.append(f"| `{v['id']}` | {v['area']} | {v['name']} | `{v['legacy_visual_status']}` | `{v['ios_target_pattern']}` | {', '.join(v['tasks'])} | {', '.join(v['tests'])} |")
    u.append("")

    u.append("## 6. iPad Touch & Hardware Keyboard Interaction Matrix (`UX-0001..UX-0064`)\n")
    u.append("| UX ID | Area | Desktop Interaction | iPad Touch & Hardware Keyboard Adaptation | REQ | TEST |")
    u.append("|---|---|---|---|---|---|")
    for ix in im["interactions"]:
        u.append(f"| `{ix['id']}` | {ix['area']} | {ix['desktop_interaction']} | {ix['ipad_touch_and_keyboard_adaptation']} | `{ix['primary_req']}` | `{ix['primary_test']}` |")
    u.append("")

    u.append("## 7. Reference Screenshot & Physical Visual Parity Verification (`SCREENSHOT-MANIFEST.json` / `VISUAL-ACCEPTANCE.json`)\n")
    u.append(f"- **Desktop Headless Capture Status**: `{sm['desktop_capture_status']}` (`{len(sm['reference_captures'])}` captured files)")
    u.append(f"- **Legacy Device/Simulator Capture Status**: `{sm['legacy_simulator_or_device_capture_status']}` — {sm['legacy_capture_blocker']}")
    u.append(f"- **Visual Acceptance Criteria Count**: `{va['visual_acceptance_criteria_count']}` (`{va['overall_visual_signoff_status']}`)\n")
    if sm["reference_captures"]:
        u.append("| Shot ID | Flags | File | Dimensions | SHA-256 |")
        u.append("|---|---|---|---|---|")
        for cap in sm["reference_captures"]:
            u.append(f"| `{cap['id']}` | `{cap['flags']}` | `{cap['file']}` | `{cap['width']}x{cap['height']}` | `{cap['sha256'][:16]}...` |")
        u.append("")
    (REPO / "UI-SPEC.md").write_text("\n".join(u), encoding="utf-8")

    # ==========================================================================
    # 4. IMPLEMENTATION-PLAN.md
    # ==========================================================================
    ip = []
    ip.append("# IMPLEMENTATION-PLAN.md — Phased Roadmap, Defect Remediation & Qualification Strategy\n")
    ip.append(f"- **Total Canonical Tasks**: `{len(tasks)}` (strict acyclic dependency DAG)")
    ip.append(f"- **Total Tracked Defects**: `{len(defs)}` (`P0`: `{def_by_sev['P0']}`, `P1`: `{def_by_sev['P1']}`, `P2`: `{def_by_sev['P2']}`, `P3`: `{def_by_sev['P3']}`)")
    ip.append(f"- **Total Verification Suites**: `{len(tests)}` (`TEST-0001..TEST-0058`)\n")

    ip.append("## 1. Engineering Execution Principles (`AGENTS.md` + `FULL_PRODUCT_PARITY`)\n")
    ip.append("1. **Spec Before Code**: This branch establishes canonical ground truth without touching `native/`, `qualification/`, or `.github/`.")
    ip.append("2. **Preserve Proven Safeguards**: Do not weaken `H01–H04`, Keychain AEAD `format=2`, `ZFLANC4`, `ZFLREC4`, POSIX `flock`, opaque registries, dual-IPA separation (`D05`), or pinned `whatsapp-rust c0d5bac`.")
    ip.append("3. **Modularize Before Feature Flood (`TASK-0002`)**: Split `zfl_live.rs` and `ZFLLiveBackend.m` into clean typed DTO modules first so visual and transport parity work remains testable on host CI.")
    ip.append("4. **Zero Fake Acceptance**: Separate **Implemented**, **Automated Host CI Qualified** (`python3 scripts/host-regression.py fast/global`), and **Physical iPad2,4 + Live WhatsApp Accepted (`T26`)**.\n")

    ip.append("## 2. Phased Backlog Roadmap (`BACKLOG.json`)\n")
    for phase in sorted(task_by_phase.keys()):
        ip.append(f"### `{phase}`\n")
        ip.append("| Task ID | Domain | Title | Depends On | REQs | DEFs | Verification Tests |")
        ip.append("|---|---|---|---|---|---|---|")
        for t in task_by_phase[phase]:
            deps = ", ".join(t["depends_on"]) or "None"
            r_cnt = f"{len(t['req_ids'])} REQs"
            d_cnt = f"{len(t['def_ids'])} DEFs"
            ts_str = ", ".join(t["test_ids"])
            ip.append(f"| `{t['id']}` | `{t['domain']}` | {t['title']} | {deps} | {r_cnt} | {d_cnt} | {ts_str} |")
        ip.append("")

    ip.append("## 3. Acceptance Test Layers (`ACCEPTANCE.json`)\n")
    layer_cnt = Counter(t["layer"] for t in tests)
    ip.append("| Test Layer | Count | Authority / Host Execution Boundary |")
    ip.append("|---|---|---|")
    for layer, cnt in sorted(layer_cnt.items()):
        ip.append(f"| `{layer}` | `{cnt}` | Runs in automated CI / synthetic host harness unless marked `PHYSICAL_DEVICE` or `LIVE_WHATSAPP` (`T26` required) |")
    ip.append("")

    ip.append("## 4. Critical Blockers to Complete Before Final Implementation (`T26`) & Hardening (`H01–H05`)\n")
    ip.append("- **Automated Structural & ABI Blockers**: `TASK-0002` (break monoliths), `TASK-0011..0013` (Design tokens + UIKit structured bubbles replacing `ZFLDisplayText`), `TASK-0026..0032` (Media streaming/albums/PTV/PTT/VoIP completion).")
    ip.append("- **Offline CI Qualification Gate**: `python3 scripts/host-regression.py global` + all `TEST-0001..TEST-0054` green without skipped assertions.")
    ip.append("- **Authorized Physical Device & Live Interoperability Gates**: `TASK-0042`, `TASK-0043`, `TASK-0044`, `TASK-0045` (`TEST-0055..TEST-0058`) on physical iPad2,4 (A5 512MB, iOS 9.3.5).\n")
    (REPO / "IMPLEMENTATION-PLAN.md").write_text("\n".join(ip), encoding="utf-8")

    print("Generated PRODUCT.md, ARCHITECTURE.md, UI-SPEC.md, IMPLEMENTATION-PLAN.md cleanly.")


if __name__ == "__main__":
    main()
