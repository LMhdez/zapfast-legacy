# P7 physical qualification — candidate CI81

Status: automated qualification PASS; device acceptance PENDING. No production approval.
Target: iPad2,4 / iOS 9.3.5 / ARMv7 / 512 MB; exact candidate 866fda075949e82c0aa4c8c39158316794956e30.
CI72 is last known installed baseline, not a new physical observation.

## Gates (ordered)

1. Read-only staging: run `python3 scripts/stage-p7.py --rollback /absolute/path/to/CI72/candidate.ipa` on the Pi. Require stopped Preview, unique containers, exact installed binary, empty session and no pending diagnostic request. If any check fails, stop; do not delete data or kill a process. Require exact CI81 ZIP digest, CI218 regression, IPA member policy, codec licenses, ARMv7, iOS deployment, XML/DER entitlement equality and exact rollback hash. Preserve manifest; no device writes.
2. Installation: only after reviewing manifest and creating an exact update procedure pinned to observed IPA/executable digests. Preserve data container and bounded prior reports; no uninstall, no auto retry or rollback. Verify installed executable and retained data. Record before/after hashes.
3. Offline startup: manually launch installed candidate; record fresh aggregate report and PID, presentation/lifecycle contract, zero account activity, RAM baseline, background/foreground transitions. Do not interpret stale reports as acceptance.
4. Controlled authorized test account (separate explicit operator authorization): link/resume once, then test foreground reconnect opt-in. Confirm new engine only after clean join and store release. Use distinct test message IDs; no real chat data in evidence.
5. Controlled network interruption: keep Pi administration connectivity intact; only change iPad network manually. Test one eligible recovery with idle outbound queue; reconnect and send a new controlled message once. Repeat interruption; verify no second automatic attempt. Manual disconnect/background during pending recovery cancels it. Revocation/protocol error and uncertain-send cases must not be manufactured against production accounts; use fixtures or explicitly controlled test environment.
6. Notifications: explicitly authorize or deny UIKit settings. Test visible chat, other chat, own outbound message, group participant collision, duplicate event, history import, expired timestamp, finite background teardown, badge updates and clearing after opening chat. No promise of delivery while suspended or terminated. Check actual device UI and absence of message content in lock-screen alert. Test saturation/expiry by fixture, not 1024 real messages.
7. Resources: measure foreground idle/connected, message delivery and recovery, background teardown and repeated cycles; record timestamped RSS, CPU (where supported), crashes, jetsam and clean shutdown. Compare against same CI72 workload when baseline is available. Report missing values as unavailable, not zero. No invented performance threshold; set acceptance budget after observed comparable measurements.
8. Exit: each case PASS/FAIL/BLOCKED with commit, run, evidence, and exact scope. Keep CI72 rollback available. No P8 transition before mandatory physical cases and resource acceptance; unreachable background push remains a separate architectural requirement.

## Current limitations

Local unread counts and deduplication are process-memory only; freshness 120 seconds past / 5 seconds future is heuristic. The 1024-key cap fails closed without eviction. No APNs or persistent background connection. No claim of production-equivalent delivery or durable read state. Installation, live testing, rollback execution and resource acceptance are not performed by this document.
