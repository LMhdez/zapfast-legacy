# P6.8 / P6.8-R qualification record

Status: accepted for synthetic diagnostics only (2026-12-03). This is not a production archive release.

## Exact qualified builds

- CI32 run 46983585697: keychain/paging baseline, executable f9cdd0c83993091d4b591bbd5458d16b80105aa3a455f1aba984854a7ec4202f.
- CI34 run 46997815720: normal synthetic persistence across independent processes, executable 97fa1423c2e7359ccbcc1266bcbfb202b967ded077e4732c269b052c61f0ffaf; create PID1007, reopen PID1497, eight authenticated rows, cleanup and key absence confirmed, stopped.
- CI35 run 47057283634: isolated recovery, source pin 7e8d6993ebfe2fc553bba014816183cac958bf46, workflow head e67b2916d6a7b2711207622e3e23a25c883c81d1, artifact 15695681522, archive SHA256 570d0c7f6edb0582c93b759e5166980ca7171f0e059f6043c7def1d98fb36154, IPA c66f61e27bbfe062d322c1ff8f4804a905e8769886eaea9dea98d060a2d35b29, executable 14d1016d6e99a24a091b8b8151ed39440548235c13274fac426c464608f615cb, 33036224 bytes. This exact build is last observed installed/stopped on iPad2,4 iOS9.3.5.

## Recovery evidence

| Scenario | Injection PID | Cleanup PID | Delete OSStatus | After delete | Result |
|---|---:|---:|---:|---:|---|
| Identity only | 3032 | 3821 | -25300 | -25300 | PASS |
| Orphan key | 4489 | 5309 | 0 | -25300 | PASS |
| Encrypted fixture archive | 6027 | 6897 | 0 | -25300 | PASS |
| Key already absent | 7621 | 8519 | -25300 | -25300 | PASS |

All eight phases accepted with exact correlated nonces, independent processes, terminal result contracts, fixture metadata, request cleanup, inactive aggregate, verified stop and preserved reports. Archive cases authenticated eight rows and retained a 28672-byte SQLite file before cleanup. Four nonaggregate historical reports remain unchanged; original CI34 aggregate and rollback IPA are privately retained on the operator's Pi along with all eight local acceptance JSON files. See development-roadmap.md for the chronological evidence. Screen blank notification observed; persistent physical screen state not independently verified.

## Host tooling

Historical scripts are immutable qualification tools, not general installers. Use original pinned revisions for CI34 reconciliation/stop: b9d36e2349654b263f64915ac2b2f440965ef74d (old diagnostic blob required). CI35 installer/staging: ff51a7fda77a1d66f11cc8c83fdc74039d0d95a6. Accepted optimized batch: 9ae6b14db93b2d013ae7d6c3636e5af6e8336b67; runner blob 35230a6edc6da3ecf1ffbf859167b7a33a6482ec. The batch hashes locally staged packages instead of downloading CI35 ZIP on every phase. Second invocation refused existing evidence before launch. Do not delete acceptance files or repeat the completed batch. CI runs 47067515500 / 47067515448 (push) and 47067525949 / 47067525759 (PR) completed successfully.

## Scope and limitations

- Logical fault checkpoints return intentionally; they are not actual crashes, abrupt process kills or power-loss tests.
- Native preflight validates names, lengths, owner, modes, file types and links; same-length identity corruption is not authenticated. No protection claim against concurrent privileged modification or all TOCTOU races. Missing identity and failures after final unlink may require manual investigation.
- All key deletion is restricted to fixed synthetic services and exact account/group. Never apply the diagnostic cleanup semantics to real message archives.
- No production archive, linked account, message sync or real message persistence has been exercised. No scalability, memory, CPU or endurance benchmark. Rollback IPA availability does not establish successful rollback or full data preservation.
- Merge of this record and qualification tooling does not physically qualify any later build; no automatic deployment.

## Next gate (proposal)

Before production persistence, establish a separate architecture decision: authenticated archive identity and recovery semantics; explicit provisioning versus resume; no destructive recovery on missing/mismatched key; single-writer transactions and nonce durability; integration of the existing Rust archive with authenticated inbound/outbound events; bounded read-only paging; synthetic scale and failure tests before any linked account. Preserve the existing live client path until independently validated. No production activation is authorized by this qualification.
