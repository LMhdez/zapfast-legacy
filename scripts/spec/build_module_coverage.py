#!/usr/bin/env python3
"""
Build exhaustive module-level traceability coverage across ALL 4 repositories:
  1. 158 / 158 `crmne/zapfast @ c50a0d5` `src/` modules
  2.  35 /  35 post-`c50a0d5` commits through `bd13e95`
  3.  79 /  79 `LMhdez/zapfast-legacy` C ABI / FFI exports
  4. 255 / 255 `LMhdez/zapfast-legacy` baseline files (`ad238cd`)
  5.  71 /  71 `IlyaBOT/ninegram` (`336fe61`) donor files

Writes `module_coverage` into TRACEABILITY.json and `module_coverage_summary` into SOURCE-INVENTORY.json.
"""

import json
import pathlib

REPO = pathlib.Path(__file__).resolve().parent.parent.parent


def map_desktop_module(mod_path: str):
    p = mod_path.lower()
    if any(k in p for k in ["autostart", "single_instance", "backdrop", "updates", "ui/update"]):
        return ["REQ-0007"], ["EXC-0005"], ["DISP-09"], "PLATFORM_EXCLUDED_X"
    if any(k in p for k in ["i18n"]):
        return ["REQ-0087"], ["EXC-0008"], ["DISP-06"], "ENGLISH_UI_AND_FORMAT_ADAPT"
    if any(k in p for k in ["demo/", "src/demo.rs"]):
        return ["REQ-0091"], [], ["DISP-12"], "SYNTHETIC_HARNESS_REFERENCE"
    if any(k in p for k in ["a11y", "announcer", "ui/focus", "ui/keys", "ui/list_nav"]):
        return ["REQ-0088", "REQ-0089"], [], ["DISP-06", "DISP-08"], "PORT_UIKIT_A11Y_SHORTCUTS"
    if any(k in p for k in ["app_lock", "ui/lock", "ui/blocking", "src/blocking.rs"]):
        return ["REQ-0079", "REQ-0080", "REQ-0081"], [], ["DISP-06"], "PORT_PRIVACY_AND_LOCKS"
    if any(k in p for k in ["privacy"]):
        return ["REQ-0079", "REQ-0100"], [], ["DISP-06"], "PORT_PRIVACY_LOGIC"
    if any(k in p for k in ["notify"]):
        return ["REQ-0082"], ["EXC-0007"], ["DISP-06"], "PORT_FOREGROUND_NOTIF_THROTTLE"
    if any(k in p for k in ["transport", "proxy"]):
        return ["REQ-0011"], [], ["DISP-07"], "ADOPT_HAPPY_EYEBALLS_PROXY"
    if any(k in p for k in ["account", "login", "link_watch"]):
        return ["REQ-0008", "REQ-0009", "REQ-0012", "REQ-0013", "REQ-0014"], [], ["DISP-04", "DISP-08"], "PORT_AUTH_MULTIACCOUNT"
    if any(k in p for k in ["archive/drafts"]):
        return ["REQ-0042"], [], ["DISP-02"], "CONSOLIDATE_H01_ARCHIVE"
    if any(k in p for k in ["archive/pins"]):
        return ["REQ-0046"], [], ["DISP-02"], "PORT_SYNCED_PINS"
    if any(k in p for k in ["archive/labels", "ui/labels"]):
        return ["REQ-0024"], [], ["DISP-02"], "PORT_LOCAL_LABELS"
    if any(k in p for k in ["archive/polls", "polls"]):
        return ["REQ-0073"], [], ["DISP-02", "DISP-08"], "PORT_POLLS_HASH_AND_UI"
    if any(k in p for k in ["archive/stickers", "sticker_", "emoji", "picker", "lottie"]):
        return ["REQ-0065", "REQ-0066", "REQ-0067", "REQ-0068", "REQ-0095", "REQ-0099"], ["EXC-0001"], ["DISP-02", "DISP-06"], "PORT_STICKERS_PICKER_MAKER"
    if any(k in p for k in ["archive/calls", "call_audio", "call_diag", "call_tones", "calls", "ui/call", "camera", "video_rate", "video.rs"]):
        return ["REQ-0075", "REQ-0076", "REQ-0077", "REQ-0078"], ["EXC-0010"], ["DISP-10"], "HYBRID_VOIP_VIDEOTOOLBOX_FIX"
    if any(k in p for k in ["voice", "audio", "timestretch"]):
        return ["REQ-0062", "REQ-0063", "REQ-0064"], [], ["DISP-06", "DISP-10"], "PORT_PTT_WSOLA_AUDIO"
    if any(k in p for k in ["chat_export"]):
        return ["REQ-0086"], [], ["DISP-04"], "PORT_STREAMING_EXPORT"
    if any(k in p for k in ["archive"]):
        return ["REQ-0015", "REQ-0018", "REQ-0021", "REQ-0041"], [], ["DISP-01", "DISP-02"], "PRESERVE_H01_H04_AND_CONSOLIDATE"
    if any(k in p for k in ["markup", "bidi", "mentions", "transcript", "ime", "clipboard"]):
        return ["REQ-0032", "REQ-0033", "REQ-0034", "REQ-0043"], [], ["DISP-06"], "ADOPT_PURE_RUST_TEXT_LOGIC"
    if any(k in p for k in ["geo", "locations", "link_preview", "interactive", "motion"]):
        return ["REQ-0069", "REQ-0070", "REQ-0071", "REQ-0074", "REQ-0100"], ["EXC-0002", "EXC-0003"], ["DISP-06"], "PORT_RICH_CONTENT"
    if any(k in p for k in ["bounded_image", "image_cache", "image_preview", "image_editor", "attachment_preview", "media_pause"]):
        return ["REQ-0005", "REQ-0055", "REQ-0056", "REQ-0057", "REQ-0058", "REQ-0061"], ["EXC-0004", "EXC-0009"], ["DISP-06", "DISP-10"], "PORT_MEDIA_BUDGET_VIEWER_EDITOR"
    if any(k in p for k in ["contact_names", "group_admin", "new_group", "bot_", "channel_", "disappearing", "ui/info"]):
        return ["REQ-0048", "REQ-0049", "REQ-0050", "REQ-0051", "REQ-0052", "REQ-0093"], [], ["DISP-04", "DISP-08"], "PORT_GROUPS_CONTACTS_INFO"
    if any(k in p for k in ["safety", "paths", "opener", "target", "diagnostics"]):
        return ["REQ-0006", "REQ-0026", "REQ-0091"], [], ["DISP-06"], "ADOPT_SAFETY_TARGET_DIAG"
    if any(k in p for k in ["theme", "wallpaper", "appearance", "glass", "settings", "widgets"]):
        return ["REQ-0083", "REQ-0084", "REQ-0098"], ["EXC-0009"], ["DISP-08", "DISP-09"], "PORT_DESIGN_TOKENS_UIKIT"
    if any(k in p for k in ["ui/chats", "ui/conversation", "ui/dialogs", "ui/mod", "ui/overlay", "ui/pane", "ui/rail", "ui/message_info", "ui/accounts", "nav"]):
        return ["REQ-0022", "REQ-0023", "REQ-0028", "REQ-0044"], [], ["DISP-08"], "PORT_UIKIT_SCREENS"
    if any(k in p for k in ["qr"]):
        return ["REQ-0008"], [], ["DISP-06"], "PORT_VECTOR_QR"
    if any(k in p for k in ["prefetch", "star_recovery", "early_events", "read_sync", "write_batching", "favorite_chats", "archive_chats", "device_store", "download_folders", "picture_edit"]):
        return ["REQ-0021", "REQ-0041", "REQ-0045", "REQ-0094", "REQ-0098", "REQ-0101", "REQ-0102"], [], ["DISP-04", "DISP-05"], "WIRE_WORKER_PARITY"
    if any(k in p for k in ["macos"]):
        return ["REQ-0007"], ["EXC-0005"], ["DISP-09"], "MACOS_PLATFORM_EXCLUDED"
    return ["REQ-0004", "REQ-0029"], [], ["DISP-04", "DISP-05"], "CORE_MODEL_BACKEND_PARITY"


def map_legacy_file(path: str):
    p = path.lower()
    if p.startswith("native/archive/"):
        return ["REQ-0015", "REQ-0017", "REQ-0018", "REQ-0019", "REQ-0020", "REQ-0096"], ["TASK-0009", "TASK-0010"], ["DISP-01", "DISP-02"]
    if p.startswith("native/abi/"):
        return ["REQ-0003", "REQ-0004"], ["TASK-0001", "TASK-0002"], ["DISP-03", "DISP-04", "DISP-05"]
    if p.startswith("native/media/"):
        return ["REQ-0054", "REQ-0055", "REQ-0063", "REQ-0075"], ["TASK-0026", "TASK-0028", "TASK-0031"], ["DISP-10"]
    if p.startswith("native/ui/"):
        return ["REQ-0022", "REQ-0028", "REQ-0084"], ["TASK-0011", "TASK-0012", "TASK-0013"], ["DISP-08", "DISP-12"]
    if p.startswith(".github/") or p.startswith("qualification/") or p.startswith("scripts/"):
        return ["REQ-0001", "REQ-0090", "REQ-0091", "REQ-0097"], ["TASK-0040", "TASK-0041"], ["DISP-12"]
    if p.startswith("docs/adr/"):
        return ["REQ-0001", "REQ-0002", "REQ-0015", "REQ-0019"], ["TASK-0001", "TASK-0009"], ["DISP-01"]
    if p.startswith("agy/") or p.startswith("docs/") or path in ("AGENTS.md", "README.md", "Cargo.toml", "Cargo.lock"):
        return ["REQ-0001", "REQ-0091", "REQ-0092"], ["TASK-0001", "TASK-0041", "TASK-0042"], ["DISP-01", "DISP-05"]
    return ["REQ-0090"], ["TASK-0040"], ["DISP-01"]


def map_legacy_ffi(sym: str):
    s = sym.lower()
    if any(k in s for k in ["archive", "anchor", "recover", "keychain", "nonce"]):
        return ["REQ-0015", "REQ-0018", "REQ-0020"], ["DISP-01", "DISP-03"]
    if any(k in s for k in ["voip", "call"]):
        return ["REQ-0075", "REQ-0076", "REQ-0077", "REQ-0078"], ["DISP-03", "DISP-10"]
    if any(k in s for k in ["sticker"]):
        return ["REQ-0066", "REQ-0067", "REQ-0068"], ["DISP-02", "DISP-04"]
    if any(k in s for k in ["voice", "media", "attach", "webp", "image", "doc", "video"]):
        return ["REQ-0054", "REQ-0055", "REQ-0060", "REQ-0063"], ["DISP-04", "DISP-10"]
    if any(k in s for k in ["poll", "react", "pin", "star", "draft", "search", "export", "mark_read", "forward", "edit", "delete"]):
        return ["REQ-0036", "REQ-0037", "REQ-0038", "REQ-0039", "REQ-0042", "REQ-0044", "REQ-0045", "REQ-0046", "REQ-0073", "REQ-0086"], ["DISP-04"]
    if any(k in s for k in ["pair", "qr", "unlink", "connect", "proxy", "account", "login", "privacy", "block", "profile", "group"]):
        return ["REQ-0008", "REQ-0009", "REQ-0011", "REQ-0012", "REQ-0013", "REQ-0051", "REQ-0079", "REQ-0085"], ["DISP-04", "DISP-07"]
    return ["REQ-0003", "REQ-0004"], ["DISP-03", "DISP-04"]


def map_ninegram_file(item):
    p = (item["path"] if isinstance(item, dict) else item).lower()
    if "ngmessagecell" in p:
        return ["REQ-0028", "REQ-0030"], ["DISP-08"], "REPLACE_CELL (root cause DEF-0081)"
    if "ngchatinputbar" in p:
        return ["REQ-0033", "REQ-0034"], ["DISP-08"], "REPLACE_COMPOSER"
    if "ngtheme" in p:
        return ["REQ-0084"], ["DISP-08", "DISP-09"], "REPLACE_WITH_21_ROLE_PALETTE"
    if "ngchats" in p or "ngdialog" in p:
        return ["REQ-0023", "REQ-0024"], ["DISP-08"], "UPGRADE_ROWS_CHIPS_LABELS"
    if "ngsettings" in p:
        return ["REQ-0083"], ["DISP-08"], "REPLACE_WITH_8_SECTION_SETTINGS"
    if "mockbackend" in p or "mockdata" in p:
        return ["REQ-0091"], ["DISP-12"], "EXCLUDED_MOCK_REPLACED_BY_ZFL_ABI"
    if ".github" in p or "tests" in p or "xcconfig" in p:
        return ["REQ-0001"], ["DISP-09"], "DONOR_PROJECT_SUPPORT"
    return ["REQ-0022", "REQ-0028"], ["DISP-08"], "DONOR_FOUNDATION_ADAPTED_IN_UIKIT"


def main():
    si = json.loads((REPO / "SOURCE-INVENTORY.json").read_text(encoding="utf-8"))
    tr = json.loads((REPO / "TRACEABILITY.json").read_text(encoding="utf-8"))

    zf_cov = []
    for m in si["zapfast_desktop_src_modules"]:
        reqs, excs, disps, action = map_desktop_module(m["path"])
        zf_cov.append({
            "module": m["path"],
            "lines": m["lines"],
            "canonical_reqs": reqs,
            "canonical_excs": excs,
            "dispositions": disps,
            "target_action": action,
        })

    post_cov = []
    for c in si["zapfast_desktop_post_c50a0d5_commits"]:
        cat = c["category"]
        if cat == "website_marketing" or cat == "packaging_ci":
            reqs, exc = ["REQ-0090"], ["EXC-0005"]
        elif "click" in c["subject"].lower() or "reaction" in c["subject"].lower():
            reqs, exc = ["REQ-0039"], []
        elif "pin" in c["subject"].lower():
            reqs, exc = ["REQ-0046"], []
        elif "sticker" in c["subject"].lower():
            reqs, exc = ["REQ-0067"], []
        elif "album" in c["subject"].lower() or "pause" in c["subject"].lower():
            reqs, exc = ["REQ-0056"], []
        elif "document" in c["subject"].lower() or "wrap" in c["subject"].lower():
            reqs, exc = ["REQ-0060"], []
        elif "draft" in c["subject"].lower() or "attachment" in c["subject"].lower():
            reqs, exc = ["REQ-0042", "REQ-0057"], []
        elif "viewer" in c["subject"].lower() or "sender" in c["subject"].lower():
            reqs, exc = ["REQ-0058"], []
        else:
            reqs, exc = ["REQ-0085", "REQ-0091"], []
        post_cov.append({
            "sha": c["sha"],
            "category": cat,
            "subject": c["subject"],
            "canonical_reqs": reqs,
            "canonical_excs": exc,
        })

    ffi_cov = []
    for ex in si["zapfast_legacy_ffi_exports"]:
        reqs, disps = map_legacy_ffi(ex["symbol"])
        ffi_cov.append({
            "symbol": ex["symbol"],
            "file": ex["file"],
            "line": ex["line"],
            "canonical_reqs": reqs,
            "dispositions": disps,
        })

    legacy_file_cov = []
    for lf in si["zapfast_legacy_files"]:
        reqs, tasks, disps = map_legacy_file(lf["path"])
        legacy_file_cov.append({
            "path": lf["path"],
            "canonical_reqs": reqs,
            "canonical_tasks": tasks,
            "dispositions": disps,
        })

    ninegram_cov = []
    for nf in si["ninegram_files"]:
        path = nf["path"] if isinstance(nf, dict) else nf
        reqs, disps, status = map_ninegram_file(nf)
        ninegram_cov.append({
            "path": path,
            "canonical_reqs": reqs,
            "dispositions": disps,
            "disposition_status": status,
        })

    coverage_bundle = {
        "coverage_scope": "STRUCTURAL_INVENTORY_COVERAGE_ONLY",
        "behavioral_distinction_note": (
            "SPEC-006: Counts below reflect 100% structural enumeration and requirement/disposition mapping "
            "across all 4 repositories. Structural mapping does NOT imply behavioral pass; behavioral verification "
            "is tracked separately per TEST-0001..TEST-0058."
        ),
        "counts": {
            "zapfast_desktop_src_modules": len(zf_cov),
            "zapfast_desktop_post_c50a0d5_commits": len(post_cov),
            "zapfast_legacy_ffi_exports": len(ffi_cov),
            "zapfast_legacy_files": len(legacy_file_cov),
            "ninegram_files": len(ninegram_cov),
        },
        "behavioral_coverage_summary": {
            "legacy_foundation_verified_offline_ci_pending_physical": ["TEST-0001", "TEST-0002", "TEST-0003", "TEST-0013", "TEST-0014", "TEST-0015", "TEST-0055", "TEST-0056"],
            "legacy_partial_offline_with_open_parity_or_eng_defects": 34,
            "ui_and_feature_parity_unverified_pending_implementation": 40,
            "physical_or_live_blocked_gates": ["TEST-0052", "TEST-0057", "TEST-0058"],
        },
        "zapfast_desktop_modules": zf_cov,
        "zapfast_post_c50a0d5_commits": post_cov,
        "zapfast_legacy_ffi_exports": ffi_cov,
        "zapfast_legacy_files": legacy_file_cov,
        "ninegram_files": ninegram_cov,
    }

    si["module_coverage_summary"] = {
        "coverage_scope": "STRUCTURAL_INVENTORY_COVERAGE_ONLY",
        **coverage_bundle["counts"],
        "behavioral_coverage_summary": coverage_bundle["behavioral_coverage_summary"],
    }
    tr["module_coverage"] = coverage_bundle
    tr["summary_counts"]["module_coverage_totals"] = coverage_bundle["counts"]

    (REPO / "SOURCE-INVENTORY.json").write_text(json.dumps(si, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    (REPO / "TRACEABILITY.json").write_text(json.dumps(tr, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print("Built exhaustive module-level coverage cleanly:", coverage_bundle["counts"])


if __name__ == "__main__":
    main()
