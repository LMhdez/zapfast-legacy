# R1 — reconciled source candidate (2026-12-04)
Status: CANDIDATE, not PASS; canonical G5.3 BLOCKED, NO-GO. R0 snapshot retained unchanged. Before R1, guard 47317381582 job 144987769739 completed success; actual log 74 tests. Integration advanced from 9cacbb6b0624d1ad94bdbad5352383e9e58e5615 to 6e1a123b9296f793a18486b9ff39760507d52844: only docs/development-roadmap.md (+4) and scripts/stage-p7-ssh.py (+110); update R1 input pin, not historical R0. Exact source trees inspected nontruncated: prep 11aefcc73c129d0ee932f46b62fc7c56e1ca89ba 149 blobs, integration 6e1a123b9296f793a18486b9ff39760507d52844 107, main 55984f88cdd13e3c74d23958f16881311e80d94e 74; common base 51009561562522b14ba1f0ed98eb3ae54ee2c0cb. Main delta remains only docs/development-roadmap.md. No source deletion.

## Reconciliation
Copy 14 changed integration blobs byte-for-byte; retain all unchanged integration blobs; only two workflow conflicts resolved. Integration roadmap remains exact; complete divergent main roadmap copied as historical evidence at docs/agy-main-roadmap-history.md (same blob 4b8aa3f9c21d26b6939397b1e17613a692b7d419, not current plan). Comparison found 19 headings absent from integration (P6.9A/B physical identity, C1 proposal, personal scope and deferred backlog, D/E history/media/contacts), plus historical milestone edits; R2 must use the historical evidence only after checking current source and approved scope. No blind overwrite. Do not feed both long roadmaps to the cloud agent by default. Previous prep roadmap had no headings absent from integration; R0 immutable snapshot retained.

P43 base is exact latest integration workflow; only prep push branch added, original qualified compiler restore command substituted, upload step ID restored, prior byte/hash/Preview package audit appended gated to normal mode only. Keep explicit workflow_dispatch boolean default false, compile-time ZFL_SSH_QUALIFICATION=1 only on explicit dispatch, normal marker exclusion, distinct qualification artifact/display label. Existing SSH dispatch is not normal package qualification; separate downloaded artifact audit required at R4. P69 identity base exact integration workflow plus prep branch only, verified equal to prior prep. No historical physical predicate changed. Raise current required host script inventory from 8 to 12 (preserve exact historical 7 baseline mode); extend syntax inventory to P7 scripts; test missing each P7 script. Historical G5.1 workflow/capture remains pinned, to be superseded by R4-specific rehearsal rather than rewriting historic test evidence.

## Copied paths / immutable blobs
- docs/adr/0006-ssh-only-live-qualification.md 00541eaf365fd6148fda9e3485fbdafdd3262dfd
- docs/development-roadmap.md 871efdf25c0926ed0c2b26423e45fdf2daafab4e
- docs/p7-physical-qualification.md 8f0fd87caa3ec6ca46479b4df0214559f64c73c3
- native/ui/ZFLLiveBackend.m 2f74307220e902bf964e3b90e3a32f64cb67b089
- native/ui/ZFLSSHQualification.h ad78b6504767a78e325235f38bdc84f35f1a66f1
- scripts/install-p7.py 18b475705b74d585429717ec23cb7b2602f182df
- scripts/p7-ssh-status.py 7f815df2388ccf583529899f3cfed157cfea5063
- scripts/preview-launch-p7.py 9d969864d5fb2cf891d816faf792a0cf36fd3cdd
- scripts/preview-recovery-package.py c81cf6bfcafe7aee3f4a78ed3b7a45e809a09c06
- scripts/report-p7-live.py be7ff713bb60c2beffdbdac07f3a7ece40615ba6
- scripts/stage-p7-ssh.py b6efbd434e4258b651dec96507ae714ab292109e
- scripts/stage-p7.py 80dda2c9446d91faeb063e974fdf11a91037acf9
- scripts/test-p7-ssh-qualification.py 7bde905cc4dfee90fff97ec4662017952e96d202
- scripts/test-p7-ssh-status.py 09255480fc9295fc8d70725efb2b87a50df8f2b6

## Acceptance still required
Verify remote tree all 107 integration blobs exact except two workflow resolutions, prior prep files retained, 12 named host scripts required, guard actual logs incl new inventory test, exact candidate P43 and identity push jobs/normal artifact verification. No CI assumption or install/device/account action. R1 transition only after required checks. R4 will separately requalify final changed launch candidate, including explicit SSH variant. No changes to canonical ledger or main/integration branches. ADR0006 remains PROPOSED.

## R1 candidate correction (pre-acceptance)
First candidate f3dacb01e7879fff62489b4c8e26910dcafcee81 published and tree read-back verified: 162 blobs, all 107 integration blobs identical except two explicit workflow conflicts, no old prep path removed, 12 test scripts. While reviewing before acceptance, detected that unconditional P7 syntax inventory would reject the exact historical baseline. Make it conditional on baseline=False, add a negative/current and positive/historical unit test. Preserve historical mode and all current tests; no inferred CI result. Previous candidate superseded, its CI is not evidence for the corrected SHA.

## Host rehearsal pin alignment
The retained G3.2 host-rehearsal workflow still checked out the older eight-script integration a619615ec0334020e4ba80bba597f14be72e9936. Current 12-script inventory would reject that input by design. Align all three integration-source pin occurrences to exact R1 integration 6e1a123b9296f793a18486b9ff39760507d52844; preserve the separate historical baseline audit pin, global and offline commands, permissions and timeouts. Historical G3.2 runs remain unchanged as evidence. This is a separate CI input correction, not weakening the required inventory. R1 remains candidate pending exact corrected SHA checks; no repeated polling or inferred acceptance.

## R1 qualification and incremental drift — 2026-12-04
Actual logs: guard 47322077020 job145003817941 76 tests; fast 47322077035 job145003818241 12 runner tests, historical7/current12 scripts PASS; global job145003817643 all selected 17+21+20+44+7 and codecs PASS. Product candidate db5a83d0479b654f894fbbbf9a2471d9e64f088e run47321981485 gate145003493660 and ARMv7 job145003624272 PASS; artifact15837150248 36621490 bytes sha256:541fdcc0c19d50ee0060b469049659ffbf52767a3dbd1f4f3ec454f5c776a764, IPA75e1a899cc69e5996dacff9daf40e5dd8925a502c1a4fcd7b66a753e9010b415, executable c3a596ede674239d09892c755efb4f9c5e6ac0273f952c7a608ea797522aec0c 34710160 bytes, XML/DER and nine licenses verified, device_changed=false. Identity run47321981577 all jobs PASS actual 17+21+20+44+7 tests and codecs. These are historical exact candidate results, not final launch qualification. Integration drift to 535bda7acf323060d82caea028719837575b2718 changes only four paths: docs/development-roadmap.md, scripts/install-p7-ssh.py, scripts/preview-launch-p7-ssh.py, scripts/test-p7-ssh-launch-backups.py. Copy exact blobs, require 13 current scripts, preserve historical seven, align host rehearsal pin. No native or engine changes; R4 exact final build still required. R1 remains pending current inventory/guard checks. No device action.
