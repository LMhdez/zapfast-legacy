# ADR-0001 — Native ARMv7 client architecture feasibility

Date: 2026-12-01
Status: Proposed; GO for feasibility validation only; NO-GO for full application development until device gates pass.

## Context and decision

Target: iPad 2 (Apple A5, 512 MB), iOS 9.3.5. Independent native client, direct service connectivity, no browser, bridge server or dependency on Wazzup. Prefer upstream Oxidezap mobile-core with native UIKit and a narrow C ABI. Reuse portable ZapFast code only after dependency, licensing and API compatibility review. Do not port the desktop stack wholesale.

## Evidence

- P0 run [46702248258](https://github.com/LMhdez/zapfast-legacy/actions/runs/46702248258): Rust 1.100.0 core and std compile as ARMv7; observed LC_VERSION_MIN_IPHONEOS 10.0.0, not iOS 9.
- P0.2 run [46703993938](https://github.com/LMhdez/zapfast-legacy/actions/runs/46703993938): upstream whatsapp-rust 0.8.0 commit c0d5bac823da23e23d0b749de947241fb5e67000, mobile-core, builds without source modifications. No executable/device test.
- P0.3 run [46713914693](https://github.com/LMhdez/zapfast-legacy/actions/runs/46713914693), job 142880627441: upstream static library with synthetic C ABI canary and Tokio runtime compiled; native control linked and signed with iOS 9.3 SDK. Strict diagnostic link of Rust code against legacy SDK failed with _clock_gettime and _fclonefileat unresolved. These are the observed failures for this canary, not an exhaustive audit of the full engine. No device execution.
- Rust 1.100.0 minimum iOS 10: compiler/rustc_target/src/spec/base/apple/mod.rs; modern std time implementation invokes clock_gettime. Rust 1.73.0 library/std/src/sys/unix/time.rs contains historical Apple mach_absolute_time/gettimeofday implementation.
- ZapFast commit 3b1cb3c96c3a10d67c5be6d223284f5dfb307831 pins a different Oxidezap revision (719f29498124acaede51c555c8f1c7a1c423fb3d); source reuse is not yet demonstrated.

## Alternatives
1. Modern Rust legacy platform backport: preferred for investigation; preserves upstream protocol/crypto and avoids large rewrite.
2. Revived Go target + whatsmeow: fallback investigation, not qualified for iOS 9.
3. Full C/C++ rewrite: high protocol and security maintenance cost; not preferred.
4. Desktop/browser bridge: inconsistent with autonomous native requirement.

## Mandatory gates before development

- G1: genuine iOS 9 deployment target at compilation/link; no fabricated binary metadata, undefined-symbol suppression or disabled certificate checks. Restore compatible clock implementation and ordinary file copy path; audit ABI/imports on target.
- G2: signed executable runs on physical A5: crypto known-answer tests, secure randomness, thread/atomic/timer tests and bounded allocations. No production credentials.
- G3: real portable engine plus host adapters exercise synthetic transport, reconnect, encrypted protocol exchange, persistent session state and crash recovery.
- G4: SQLite schema and migration tests, secrets protected by platform-supported storage, bounded queues and media. Check actual dependencies and licenses.
- G5: strict TLS validation, actual direct service pairing/send/receive/reconnect with authorized test account only; recognize unofficial protocol risk. No account resets or modifications to existing client.
- G6: physical UIKit lifecycle, suspension/reconnect, media fixtures, RSS and responsiveness budgets on A5. Background notification parity is not assumed.

Decision remains provisional until device acceptance. Compilation is necessary but not sufficient. No user data, private repo code, device identifiers or secrets included.
