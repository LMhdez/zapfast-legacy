# AGY-REC-01 / R4 — exact reconciled candidate rehearsal
2026-12-04 | R4 PENDING | NO-GO. R3 accepted at f135cbf0250d851eb1e1b328e237d6d2d72d042b, transition guard run 47349335709 job145097322026 actual 135 tests PASS. Integration 86e7a1be104fea11a251d71dcae1945852b11db6; 13 current host tests by nontruncated tree inventory.
R4 entrypoint scripts/agy-r4-rehearse.py and prep-only workflow .github/workflows/agy-r4-rehearsal.yml are separate from immutable historical G5.1. No product or canonical ledger change. The new actual rehearsal script under scripts/ also triggers existing normal ARMv7 and identity push workflows without changing their predicates or creating empty/artificial implementation evidence. All runs must bind the same exact new commit. No device action.
Required: guard success + actual fast capture, isolated with original uid; global real capture and all current inventory, exact identity/codecs/upstream-media jobs; normal push build with exact artifact byte verification, compiler restore, signed ARMv7 iOS9.3 ABI/imports/licenses/entitlements and absent SSH markers; explicit workflow_dispatch ssh_qualification=true on the exact frozen prep commit, separate lab artifact and positive marker/label verification. Audit actual logs/metadata/digests; historical builds cannot substitute. Capture manifest and actual output printed in CI. R4 cannot PASS until all these checks complete and no unreviewed integration drift. No physical or live acceptance; R5/G5.3 still pending actual cloud-account evidence. Use no unrestricted action, no public SSH and no new service. No AGY launch before G6.2.

## R4 acceptance — 2026-12-04
Exact candidate `84e291c982236dec53cba7418fcdb14a9cf4df87`; integration `86e7a1be104fea11a251d71dcae1945852b11db6`; main `55984f88cdd13e3c74d23958f16881311e80d94e`. All three refs verified unchanged before acceptance. Nontruncated tree inventory: 13 host test scripts. Actual logs inspected, not inferred from run success.
- Guard: run 47349661233 job 145098430663, 135 tests PASS, next G5.3, NO-GO.
- Fast: run 47349661295 job 145098431265, 13 scripts, 4.374 s, capture SHA256 3a9ac7da2e298554f85e53095c0e126ac2261f06df09d0facfdfea85aabb1b83.
- Global: same run job 145098431804, 783.973 s, capture SHA256 b6035857a58ced8fa15ce7d96e1c50a78f0dfc4bedbf046d3a9744811d05ca5d. Both real captures bind exact HEAD, exit 0, no journal/device mutation or product acceptance.
- Identity/codecs/upstream-media: run 47349661106 jobs 145098431742, 145098431274, 145098431779, all success, actual Rust test groups 17/21 and 20/44/7, codec fixtures PASS.
- Normal push: run 47349661112 attempt 1 built and uploaded artifact 15850109662 but immediate REST retrieval failed HTTP 404; root cause unproven, never accepted that artifact. Reran failed job without source/workflow change. Attempt 2 jobs 145113957579 and 145113959164 success, actual uploaded-byte verification completed. Two same-name artifacts remain visible: select by exact ID 15852061815, not name alone.
- SSH opt-in: operator dispatched on exact SHA, run 47352448245 jobs 145108142125 and 145108348962 success, mode 1, actual uploaded-byte verification completed.
- Both package audits: original compiler ZIP/archive restore, ARMv7 iOS 9.3 signed executable (Rust deployment 9.0), imports, embedded XML/DER equality, keychain group com.lmhdez.zapfast-legacy.preview, codec license hashes, normal marker absence and SSH positive markers/label. No device action.

| Evidence | Normal | SSH |
|---|---|---|
| Artifact ID | 15852061815 | 15851620626 |
| ZIP bytes | 36620725 | 36626973 |
| ZIP SHA256 | 61aa1b2d98786b56921e2fac4c25e40b53dd303be7c4d688ce304641190bf490 | 108ff99fa63b785bc778c254af9b4ab00c8187755b6715f77314b199bf9d01d7 |
| IPA SHA256 | c49d6badc1126aeccdfd758cbe21fbbe289c67bb667a0f358d2542b0f5c38b97 | d01959789655b3278cc4546f481dacd48e1ab3c0701cdafaf6791c1785437d63 |
| Executable SHA256 | 8e38de6dd396c05e899ce97999e646d4320c9740217623d68a24a5f8c86e4c4d | f7e975c52b2c9adb5c5c0f7c76fd51dfa493d2460d66598c38ee86e66ca53313 |
| Expiry UTC | 2027-01-03T14:38:13Z | 2027-01-03T14:27:15Z |

R4 PASS at the exact candidate, not at the later documentation-only publication SHA. No changes to product/workflows/guard/canonical ledger. R5 next; no implementation launch. G5.3 remains BLOCKED until actual cloud evidence; 16/19 NO-GO.
