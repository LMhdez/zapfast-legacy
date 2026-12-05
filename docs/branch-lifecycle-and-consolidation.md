# Branch Lifecycle & Consolidation Manifest

> Status: **No remote merges into `main` and no branch/PR deletions have been executed.** Integration into `main` is strictly deferred until after physical T26 acceptance on iPad 2 (`iPad2,4`, iOS 9.3.5).

## 1. Exact Branch Topology & Divergent `main` Reconciliation

| Branch / PR | Head Commit | Merge-Base vs `main` | Verified Divergence & Status |
|---|---|---|---|
| `main` (`origin/main`) | `55984f88cdd13e3c74d23958f16881311e80d94e` | — | **Diverged cleanly** after `51009561562522b14ba1f0ed98eb3ae54ee2c0cb`: commits `06fbe5f..55984f88` added `149` lines solely to `docs/development-roadmap.md` (recording P6.9D/E codec & conversation list notes). Zero code divergence vs `51009561`. |
| `implementation/agy-final-offline` | Active candidate (`HEAD`) | `51009561562522b14ba1f0ed98eb3ae54ee2c0cb` | Contains the complete consolidated AGY/P7/F1–F5 source tree, including `docs/agy-main-roadmap-history.md` which already archives verbatim 100% of `06fbe5f..55984f88` from `origin/main:docs/development-roadmap.md`. **Not fast-forwardable into `main`** because `main` carries commits `06fbe5f..55984f88`. |
| `implementation/agy-oneshot` | `a42411c72f895325813e924b4b87e8ff4f392e47` | `51009561562522b14ba1f0ed98eb3ae54ee2c0cb` | Historical oneshot baseline (`be3fc695`, `ba9873b9`, `4e43e2c8` GO lineage). Preserved read-only. |
| `qualification/p69-archive-identity` (PR #3, OPEN) | `86e7a1be104fea11a251d71dcae1945852b11db6` | `51009561562522b14ba1f0ed98eb3ae54ee2c0cb` | Diverged from `54aff28e0df428d7c4518a3c36244f10dd5db307` (`P6.9A/C1/D/E` + `P7 Q1–Q3` SSH qualification). Source changes are superseded and cleanly preserved inside `implementation/agy-final-offline`. |
| `prep/agy-oneshot` | `4e43e2c8bd084735f2a98434a434bedcc13f71be` | `51009561562522b14ba1f0ed98eb3ae54ee2c0cb` | Preserved GO/readiness reference commit. |
| `diagnostic/agy-g53-cloud` | `cd248797b0774bc42690ca76e9b92018457ba1e2` | `51009561562522b14ba1f0ed98eb3ae54ee2c0cb` | Preserved G5.3 write qualification probe branch. |

## 2. Exact Reconciliation Against `origin/main` (`55984f88`) & PR #3 (`86e7a1be`)

1. **`docs/development-roadmap.md` (`origin/main` `51009561..55984f88`)**:
   - Exact diff (`git diff 51009561562522b14ba1f0ed98eb3ae54ee2c0cb..55984f88cdd13e3c74d23958f16881311e80d94e --stat`) is `1 file changed, 149 insertions(+)` strictly in `docs/development-roadmap.md`.
   - `implementation/agy-final-offline` preserves all sections of `51009561..55984f88` verbatim inside `docs/agy-main-roadmap-history.md`, plus the AGY/P7 history in `docs/development-roadmap.md`.
   - When integrating after physical acceptance, resolve the single expected 3-way conflict in `docs/development-roadmap.md` by retaining BOTH sections cleanly so zero roadmap history from either `main` or `implementation/agy-final-offline` is lost.
2. **PR #3 Divergent Paths (`.github/workflows/zapfast-p43.yml`, `native/abi/zfl_live.rs`, `native/ui/ZFLLiveBackend.m`, `native/ui/patch-live-donor.py`)**:
   - `implementation/agy-final-offline` carries all PR #3 P6.9A/C1/D/E and P7 Q1–Q3 SSH qualification paths PLUS all T01–T25 messaging/media/VoIP fixes, F1 P0-1..P0-3 fixes, and F3 H01–H05 hardening. No code from PR #3 is dropped.

## 3. Post-Acceptance Consolidation Policy (No Pre-Acceptance Merge)

1. **Before Physical T26 Acceptance**:
   - Keep `main` (`55984f88`), `implementation/agy-oneshot` (`a42411c7`), PR #3 (`86e7a1be`), and GO/diagnostic branches completely untouched and reachable.
   - Do **not** merge an offline-only candidate into `main`.
2. **After Physical T26 Acceptance** (H04 owner sign-off recorded in ADR 0008 on 2026-12-05; no release acceptance implied):
   - Perform an explicit **non-fast-forward 3-way merge (`git merge --no-ff`)** via pull request from `implementation/agy-final-offline` into `main`, resolving only `docs/development-roadmap.md`.
   - **Mandatory Post-Merge Requalification**: If the merge commit modifies any file relative to the qualified commit tree, re-run `AGY global evidence`, `P6.9A`, and dual `ZapFast Legacy P4.3` workflows on the resulting `main` merge commit before declaring release closure.
   - Close PR #3 as superseded and prune historical working/diagnostic branches only after `main` merge CI succeeds and artifacts are archived.
