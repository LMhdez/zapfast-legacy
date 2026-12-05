# Branch Lifecycle & Consolidation Manifest

> Status as of AGY-FINAL-01 rev2 (`implementation/agy-final-offline`): **No remote merges or branch deletions have been executed automatically.** This manifest documents the exact verified repository state and proposed clean integration steps.

## 1. Branch Topology & Verified Relationships

| Branch / Ref | Head Commit | Merge-Base vs `main` | Relationship & Status |
|---|---|---|---|
| `main` (`origin/main`) | `55984f88cdd13e3c74d23958f16881311e80d94e` | — | Protected baseline (`51009561..55984f88` added docs history on `docs/development-roadmap.md`). |
| `qualification/p69-archive-identity` (PR #3, OPEN) | `86e7a1be104fea11a251d71dcae1945852b11db6` | `51009561562522b14ba1f0ed98eb3ae54ee2c0cb` | Contains P6.9A/C1/D/E + P7 Q1–Q3 SSH qualification (`54aff28e..86e7a1be`), superseded in source code by `implementation/agy-oneshot` and `implementation/agy-final-offline`. |
| `implementation/agy-oneshot` | `a42411c72f895325813e924b4b87e8ff4f392e47` | `51009561562522b14ba1f0ed98eb3ae54ee2c0cb` | Prior oneshot baseline (`e7396ed4` branched offline engineering trigger fixes atop it). Untouched. |
| `implementation/agy-final-offline` | Active branch (this session) | `51009561562522b14ba1f0ed98eb3ae54ee2c0cb` | Complete AGY-FINAL-01 engineering branch (`e7396ed4` + F1 P0 fixes + F2 VoIP parity + F3 H01–H05 hardening + F4 dual ARMv7 CI). Target candidate to merge into `main`. |

## 2. Exact Reconciliation of Divergent Paths vs PR #3 (`86e7a1be`) & `main` (`55984f88`)

1. **`docs/development-roadmap.md`** (`origin/main` `55984f88`):
   - `implementation/agy-final-offline` already contains the full roadmap lineage (`54aff28e` + AGY roadmap history + offline ADR).
   - No code loss occurs if `implementation/agy-final-offline` fast-forwards or squash/merge-commits into `main` keeping `docs/development-roadmap.md` + `docs/feature-inventory.md` + `docs/security.md` + `docs/sbom-and-licenses.md` + `docs/ssh-acceptance-runbook.md`.
2. **`.github/workflows/zapfast-p43.yml` (PR #3 divergent file #1)**:
   - PR #3 (`86e7a1be`) uses an earlier P7 Q3 workflow copy; `implementation/agy-final-offline` carries all P7 SSH qualification rules (`ZFL_SSH_QUALIFICATION`), cumulative `scripts/test-*.py` host gates, AND triggers `implementation/agy-final-offline` + `agy/offline-engineering-evidence.json`. **Resolution**: keep `implementation/agy-final-offline` version cleanly.
3. **`native/abi/zfl_live.rs` (PR #3 divergent file #2)**:
   - `implementation/agy-final-offline` includes all PR #3 P7 SSH / live archive functions PLUS all T02–T23 messaging/group/VoIP FFI exports PLUS F1 P0-1/P0-3 opaque zero-aliasing handle registries & canonical VoIP state machine. **Resolution**: keep `implementation/agy-final-offline` version cleanly.
4. **`native/ui/ZFLLiveBackend.m` (PR #3 divergent file #3)**:
   - `implementation/agy-final-offline` preserves all PR #3 P7/SSH/archive UI hooks PLUS F1 P0-2 `ZFLVoipMediaBridge`, 4-slot participant-isolated H.264 decoder pool, zero-KVC RT callbacks, and full F2 VoIP diagnostic event wiring. **Resolution**: keep `implementation/agy-final-offline` version cleanly.
5. **`native/ui/patch-live-donor.py` (PR #3 divergent file #4)**:
   - `implementation/agy-final-offline` includes PR #3 donor hooks (`ZFLPersonalNotificationVisible`, etc.) PLUS full UIKit hooks (`ZFLPersonalOpenMedia`, `ZFLPersonalLongPressMessage`, `ZFLPersonalDialogMenu`, `ZFLPersonalChatsMenu`, voice PTT, stickers, drafts, search, controls). **Resolution**: keep `implementation/agy-final-offline` version cleanly.

## 3. Proposed Integration & Branch Cleanup Action Table (Owner Execution)

| Branch / PR | Current Role | Proposed Post-Acceptance Action |
|---|---|---|
| `implementation/agy-final-offline` | Final qualified engineering candidate | Open PR -> review -> merge to `main` after physical T26 pass (or merge offline-verified candidate) |
| PR #3 (`qualification/p69-archive-identity`) | Superseded P6.9/P7 SSH branch | Close PR #3 as superseded by `implementation/agy-final-offline`; delete branch after merge |
| `implementation/agy-oneshot` | Historical oneshot evidence baseline | Retain read-only tag or archive, or delete after merging `implementation/agy-final-offline` to `main` |
| `prep/agy-oneshot`, `diagnostic/agy-g53-cloud` | Historical readiness / diagnostic probe branches | Delete once historical CI artifacts are archived |
