# ZFL-RECONNECT-01 — mutation lookup with closed history

Physical iPad2,4, iOS 9.3.5, 2026-12-12 10:12 UTC.
Candidate `4bd10cb5fe3cfe92a616cf98d910434a01839597`. Installation and pre-launch data comparison passed. The previous startup watchdog no longer prevented the interface from opening. The operator selected Primary Account and Reconnect; process terminated with EXC_CRASH (SIGABRT), main thread, about 49 seconds after launch.

Mach-O UUID `d2537fc5-921a-3051-8db3-d6c9de5a86e6`, verified against IPA; all five app addresses in Last Exception Backtrace resolved:

- `matchingMessagesDialog:rawId:participant:` +334
- `handleMutationEvent:` +2022
- `event:` +16798
- `tick:` +654
- `main` +102

The matcher constructed `@[_messages,_olderRows]`. The older history buffer is intentionally nil before opening a history window and after closing one. NSArray literals cannot contain nil. This explains the stack and is a concrete source defect; the exception reason string was not included in the report.

Fix: substitute empty arrays for absent buffers in mutation lookup; handle absent collections explicitly when calculating replacement indices. Preserve participant and dialog matching and archive mutation handling. Add a synthetic native routing fixture for live-only, populated history, and closed history, with participant isolation and missing-ID checks. Add host source-contract coverage for the real matcher and fixture. The native fixture remains a device-side startup diagnostic; the Linux host checks do not execute UIKit.

No session reset, storage schema change, keychain change, archive rollback, or Rust change. Post-crash live data integrity and physical reconnection remain unverified. CI must qualify the exact new candidate; physical launch and reconnect are mandatory. FINAL_ACCEPTED=false.
