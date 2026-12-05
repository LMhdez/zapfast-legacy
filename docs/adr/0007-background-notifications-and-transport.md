# ADR 0007 — Background Notifications and Transport Gating (UI Scope Note)

Status: INFORMATIONAL — Separate from `P8-FINAL-04` (see [ADR 0008](0008-multi-device-coordination-h04.md) for `H04` multi-device/writer coordination).

## Clarification

`P8-FINAL-04` (`H04`) governs optional **multi-device and distributed writer coordination** ([ADR 0008](0008-multi-device-coordination-h04.md)). UI local notifications and foreground-only lifecycle transport remain governed by P7 policy (`ZFLLifecycle` + `docs/adr/0006-ssh-only-live-qualification.md`), documented here alongside the compile-time probe flag:

- Production builds enforce foreground-only supervision (`ZFL_NOTIFICATION_LIMIT = 1024`, replay-excluded `zfl_notification_fresh`, redacted `UILocalNotification`, zero background daemons, zero PushKit/APNs relays).
- `ZFL_ENABLE_SYNTHETIC_BG_TEST` in `native/ui/ZFLLifecycle.h` defaults strictly to `0` at compile time so synthetic background notification gating tests never activate in shipping normal (`0`) or SSH qualification (`1`) IPAs.
- Any post-acceptance expansion (e.g., iOS `UIApplicationBackgroundFetchIntervalMinimum` or external push proxy) remains separate and requires explicit owner approval.
