# AGY-FIX-01 residual correction

Corrective baseline `4c12ee84583f15aaec8ccb8250683f70a8a7c6cf`. Scope and initial findings are recorded in [A11/CP01](https://github.com/LMhdez/zapfast-legacy/issues/5#issuecomment-7443575150) and [A11/CP02](https://github.com/LMhdez/zapfast-legacy/issues/5#issuecomment-7443675734).

The [corrective manifest](../agy/fix-audit-01-evidence.json) contains 75 findings (46 P1, 25 P2, 4 P3) and five SMOKE items. The three A10 evidence findings augment the 77 existing entries. Existing executor dispositions and independent baseline observations are retained. The corrected A00-001/002/003 and A10-001 traces point to their own verification criteria. The H04 owner decision is recorded in [ADR 0008](adr/0008-multi-device-coordination-h04.md).

| ID | Regression and evidence |
|---|---|
| A01-003 | Cargo artifact and linker-map fixture, duplicate profile namespace check, invalid slash, phantom/missing codec, incorrect version, altered SPDX record and notice digest rejection. Independent SPDX validation and upload readback run in P4.3. |
| A10-003 | Full signed range and DER slot coverage checks on in-memory fixtures. P4.3 additionally hashes published Preview code pages and application entitlement slots. |
| A10-005 | The global capture and both P4.3 gates run the required AGY suite. P6.9A runs it on the fix branch. Missing, skipped, failing or repeated required tests fail the qualification check. Exact test IDs are recorded in the global capture manifest and log. |
| A10-006 | Host C99 tests assert exact handle ownership across two decoder generation changes. Isolated callback suppression and double-disposal mutations hit the intended assertions. |
| A07-004 | Linux post-exec VmHWM samples plus an 8 MiB controlled allocation under two launcher memory footprints. Time covers the synthetic C workload interval. The results are host measurements. |
| A10-004 | Duplicate IDs, swapped roots/tests, and stale source references fail validation of the 80-entry manifest. |
| A10-001 | C99 behavior tests for archive persistence handoff, bounded recorder duration and capture generation, presence TTL and eviction eligibility, the batch cancellation boundary and document-menu ownership. Local mutations remove the actual behavior. Objective-C call-site checks and the existing Rust archive reopen tests cover adjacent layers. Device callback delivery remains pending T26. |

The exact workflow outcomes, artifact IDs and SHA-256 digests are recorded in the AGY-FIX-01 checkpoint on [Issue #5](https://github.com/LMhdez/zapfast-legacy/issues/5). This record tracks offline qualification. Installation, live service checks, and physical metrics require T26.

The fix-branch push triggers the SSH profile through a thin workflow that calls the existing P4.3 definition at the same commit. The ordinary P4.3 push and its manual dispatch inputs are preserved. The two profiles publish distinct artifact names, with P6.9A and AGY global evidence completing the four run records.
