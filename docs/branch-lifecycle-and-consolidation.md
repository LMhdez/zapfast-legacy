# Branch Lifecycle & Consolidation Manifest

The AGY-FIX-01 residual candidate is on `fix/agy-audit-01`. The branch started this work at `4c12ee84583f15aaec8ccb8250683f70a8a7c6cf`. The Issue #5 checkpoint records the exact subsequent candidate and run IDs. T26 physical acceptance remains pending.

## Snapshot from A11/CP01

| Ref | Audited SHA | Disposition |
|---|---|---|
| `main` | `55984f88cdd13e3c74d23958f16881311e80d94e` | Divergent documentation history. Preserve the 20 exclusive commits. |
| `fix/agy-audit-01` | `4c12ee84583f15aaec8ccb8250683f70a8a7c6cf` | Residual-fix baseline. |
| `implementation/agy-final-offline` | `d2dc087918cef0cab51aea4042774ad8ed7cca15` | Candidate ancestor with H04 Option A approval. |
| `implementation/agy-oneshot` | `a42411c72f895325813e924b4b87e8ff4f392e47` | Candidate ancestor with implementation checkpoints. |
| `prep/agy-oneshot` | `4e43e2c8bd084735f2a98434a434bedcc13f71be` | Exclusive schema-4 provider-managed GO referenced by historical evidence. Preserve this ref and its launch ancestry. |
| `diagnostic/agy-g53-cloud` | `cd248797b0774bc42690ca76e9b92018457ba1e2` | G5.3 write qualification evidence. |
| `qualification/p68-host-persistence` | `54802c5d2faa3a78d4c73061cbe180fa3a44fcee` | Historical host persistence qualification. |
| `qualification/p68-recovery` | `013d1fbd2eb1a5016ddd9fbdb562bc9b75f74db6` | Historical recovery qualification. |
| `qualification/p69-archive-identity` | `86e7a1be104fea11a251d71dcae1945852b11db6` | Divergent draft PR #3 with 36 exclusive commits. |

The auditor found the full `main` roadmap content in the [historical roadmap archive](agy-main-roadmap-history.md), including 149 additions. The current [roadmap](development-roadmap.md) records the project's chronology. The [audit comparison](https://github.com/LMhdez/zapfast-legacy/issues/5#issuecomment-7443575150) found 25 identical blobs across the 32 paths in the exclusive PR #3 delta. Seven paths differ and require semantic reconciliation before an integration decision.

## Integration prerequisites

Keep the exact refs and checkpoint evidence reachable. Prior to any separately authorized consolidation, use durable references for the exclusive GO, PR #3, audit baselines, H04 and qualified candidate, and verify recovery of archived evidence. Obtain T26 acceptance on the exact candidate and review divergent paths before an authorized integration. Any resulting integration SHA requires its own P6.9A, global and dual P4.3 qualification.
