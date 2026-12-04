# ADR-0006 — SSH-only controlled live qualification

Status: PROPOSED
Date: 2026-12-04
Scope: ZapFast Legacy P7 device qualification; not production remote administration.

## Context and problem

CI81 has passed physical offline launch and two aggregate idle resource observations. The operator is away from the device and has SSH access via the Pi, but cannot physically operate the iPad. No VNC, AutoTouch or Activator was found. Cydia/apt7-lib are installed, but apt-get and apt-cache are absent and APT lists empty. Installing a system-wide tweak or changing firewall policy while remote could compromise the only recovery channel.

The CI81 diagnostic consumer ZFLConsumeDiagnosticRequest accepts bounded, owner-checked, one-shot, short-lived plist requests at startup for a fixed offline allowlist and enforces an empty session again when visible. It cannot perform live pairing/resume/disconnect. Do not remove its empty-session guard or expand its allowlist to authenticated commands.

## Alternatives

1. Veency/Substrate server: generic UI but unqualified iOS 9.3.5 compatibility and system-wide injection, dependency, respring and network exposure risks. Not approved while remote.
2. Temporary HID/screenshot helper: generic UI but private ABI/entitlement and coordinate/orientation fragility; requires separate physical/security qualification.
3. Dedicated qualification-only application command channel using established SSH transport and the existing backend methods: deterministic and scoped, but adds code and requires a distinct qualified build.
4. Defer live acceptance until physical access: lowest change risk but prevents current SSH-only testing.

## Proposed decision

Alternative 3, subject to security review and separate test build qualification. No production control interface. No new daemon, listener, firewall rule, package installation, SpringBoard injection, arbitrary selector execution, shell command, or unrestricted file path. Preserve installed CI81 until a new candidate and rollback are independently qualified.

## Required implementation order and gates

Q1 — Build separation: explicit opt-in compile-time qualification flag, OFF by default; separate workflow/artifact label and provenance. Regression must demonstrate production build excludes the live control entry point. Keep app identity and storage migration policy explicit. A qualification build must not be mistaken for production release.

Q2 — Local transport: independent request namespace and bounded one-shot protocol; mobile ownership, exact 0600, regular single-link file, no symlink, maximum payload, atomic consume before action, short expiry, unique nonce, exact schema, one in-flight request. Local SSH operator explicitly authorizes each operation. Consume only while foreground and within a bounded operator-started qualification window; no background poller. Reuse the normal backend lifecycle and safety checks, not a bypass. Reject malformed, duplicate, stale and disallowed state/action combinations. Include nonce, launch identity and outcome in aggregate response. Never output identifiers, message contents, tokens, pairing codes or phone numbers in telemetry or CI artifacts.

Q3 — Offline first: qualify status and isolated fixture requests using host positive/negative tests and ARMv7 device. No account data read. Prove rejected requests have no side effects; timeout, background and shutdown cancel pending execution. Prove normal build cannot consume the live request.

Q4 — Live scope: design an explicit per-operation state machine for link initiation, manual resume, resume with one automatic reconnect and clean disconnect. Use the existing backend APIs and their checks; no automatic pairing approval. Phone number entered privately by the operator on the Pi via non-echo input, never as command argument or into GitHub/chat. Any pairing code must be accessible only to the authorized operator through a separate ephemeral private output (not aggregate evidence); remove promptly on consumption/expiry and do not persist in CI. The primary WhatsApp device must explicitly approve linking. No extraction of existing credentials, impersonation, or automated approval. A secure mechanism must be implemented and tested before enabling this gate.

Q5 — Network acceptance: do not disable iPad Wi-Fi or alter router, firewall or SSH while the operator is remote. First use an app-scoped controlled transport interruption fixture; distinguish it from a real Wi-Fi interruption. Physical Wi-Fi acceptance remains pending until recovery access is available. If a separate reversible network mechanism is proposed, require independent recovery path and explicit operator approval.

Q6 — Notifications and resources: controlled messages via authorized test account, observe only aggregate counters and local UI behavior through a separately scoped evidence mechanism. No claim that diagnostics alone validate visible banners/permissions. Record connected and idle RSS/CPU, clean store release, repeated cycles, actual supported UI observation; absent data remains unavailable.

Q7 — Removal/exit: terminate qualification window, remove ephemeral requests/responses and private outputs, verify no new listener or persistent service, preserve historical aggregate evidence and known-good rollback. Do not relabel fixture tests as real account/device acceptance or advance P8 until mandatory gates pass.

## Consequences and limitations

Requires another build and non-destructive installation if implemented. Current CI81 has no live SSH command path. Root SSH already has administrative access, but this design must not introduce reusable credential-extraction or generic command functionality. Primary account approval and real notification UI observation cannot be inferred from remote counters. No claim of a fully remote live test until the channel is implemented, reviewed and physically qualified. No device change is authorized by this ADR.
