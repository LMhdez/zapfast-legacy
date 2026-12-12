# ZFL-STARTUP-01 — iPad 2 startup watchdog

Status: physical failure reproduced; source hotfix proposed; new physical launch and full acceptance pending.

- Failed build: `ead9dafde8c21a2f7989d7ea8ca00d0e8be18288`, normal profile.
- Hardware/OS: iPad2,4, iOS 9.3.5 (13G36), ARMv7.
- 2026-12-12 08:47 UTC: scene-create watchdog `0x8badf00d`; 20 s launch budget, 0.578 s app CPU.
- Operator reports installation/executable verification and 13-file pre-launch data comparison PASS.
- Operator symbolication matched installed Mach-O UUID `d3eda215-0682-3b2e-98c7-69be2452c16a`; 11/11 requested addresses resolved using its link map.

## Root cause

```text
-[NGAppDelegate application:didFinishLaunchingWithOptions:]
-[NGAppCoordinator initWithWindow:]
-[NGServiceContainer init]
+[ZFLLiveBackend shared] (dispatch_once)
-[ZFLLiveBackend init]
PresentationContract
-[NGMessageCell configureWithMessage:]
ZFLBubbleViewModelForMessage
ZFLApplicationBackend
+[ZFLLiveBackend shared] (same dispatch_once, blocked)
```

The view-model builder synchronously requested the application singleton while its constructor ran the existing offline presentation fixture. GCD cannot finish that same once token until the constructor returns.

## Fix and gate

Keep the singleton and existing startup presentation fixture. Replace the eager backend lookup in the view-model builder with a weak rich-card delegate published only after initialization returns. Before publication the offline fixture has no delegate, which the card factories already accept; subsequent production cards retain their normal weak delegate behavior.

Add a source-contract regression to the existing host suite; add this exact hotfix branch to the full-parity CI allowlists without skipping parity evidence requirements. This source guard does not execute UIKit and is not proof of device launch. Required: normal and SSH artifact qualification, global and identity checks, then cold-launch of the normal IPA on the actual iPad. No archive, Keychain, session, engine, schema or nonce-policy code changes. No device action is authorized by this document. Never restore pre-launch archives over live state.

FINAL_ACCEPTED=false.
