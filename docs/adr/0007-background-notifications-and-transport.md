# ADR 0007 — Background notifications and transport wakeups (Offline H04)

Status: PROPOSED — owner decision **pending** (2026-12-05).

## Context

ZapFast Legacy is a personal single-device WhatsApp Web/VoIP companion running on iPad 2 (ARMv7, 512 MB RAM, iOS 9.3.5). During F3 (H04), background notifications and transport wakeups were analyzed under three constraints:

1. No permanent external relay/push server or third-party push backend is authorized or maintained in this repository.
2. Unofficial/sideloaded iOS 9.3.5 builds lack Apple APNs Team-signed VoIP/push entitlements unless provisioned via owner signing certificates.
3. All offline client state uses `ZFLLifecycle` foreground-only supervision (`ZFL_NOTIFICATION_LIMIT = 1024`, replay-excluded `zfl_notification_fresh`, and one-shot authenticated resume only on explicit user opt-in).

## Alternatives Considered

1. **Foreground local alerts + foreground supervision only (Current Default)**
   - No background daemon, no permanent relay server, zero standby battery/RAM drain on 512 MB A5 hardware.
   - Incoming call/message local alerts (`UILocalNotification` redacted when configured) fire when the app wakes or receives events in active/brief background grace periods.
   - Tradeoff: delayed delivery when iOS suspends background execution after long idle intervals.

2. **iOS `UIApplicationBackgroundFetchIntervalMinimum` periodic poll (Local-only)**
   - Reuses `ZFLLifecycle` foreground/resume gate to perform bounded poll bursts when iOS schedules background fetch.
   - Still subject to unpredictable iOS 9 scheduling; risks exceeding 512 MB JetSam memory pressure if triggered unexpectedly.

3. **External Push / Silent Proxy Wakeup Relay**
   - Requires operating an external server holding PushKit/APNs certs + routing metadata or wake triggers.
   - Rejected as default due to operational/privacy footprint, credential management burden, and violation of the zero-permanent-external-service constraint.

## Proposed Decision (Pending Owner Acceptance)

- Keep **Option 1 (zero permanent external service, foreground local alerts + bounded lifecycle resume)** as the immutable production default.
- Provide an **isolated, compile-time disabled-by-default synthetic test branch** (`ZFL_ENABLE_SYNTHETIC_BG_TEST == 0` by default) to test redacted/fresh local notification gating in host harnesses without enabling any background daemon, socket, or push server in normal or SSH-qualification IPAs.
- **Owner decision remains `pending`**: physical acceptance on iPad 2 will determine whether Option 1 suffices or whether owner wants Option 2/3 scoped in a post-acceptance cycle.

## Consequences

- Normal and SSH IPAs contain zero background daemons, PushKit tokens, or external relay URLs.
- Memory ceiling and battery impact stay deterministic for iPad 2 (A5 / 512 MB).
- All notification privacy guarantees (redaction toggle, no unauthenticated alerts, no history replay alerts) remain intact.
