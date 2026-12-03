# ADR-0003 — Reuse-first application and native UI integration

Date: 2026-12-02
Status: accepted development direction (user explicitly requested reuse); concrete donor selection remains proposed pending qualification.

## Context and problem

The project has physically qualified the ARMv7 iOS 9 offline engine through P2.2, and P3.1 contains an offline C ABI diagnostic. It does not contain an application UI. Developing a chat UI or complete application layer from scratch would duplicate existing work. The user explicitly requested existing ports and ZapFast reuse. Preserve independent linked-device architecture, single-user simplicity, existing Wazzup installation and account data, and qualified security/target constraints.

## Evidence and candidates

- [crmne/zapfast](https://github.com/crmne/zapfast/tree/c50a0d511930b4b56630b4deaa77449f8dc46d4c), inspected 0.21.3, MIT license blob 78b2f8209980c6d6c30fdca8dbcb8a0eb32932d8. Cargo manifest blob 566cddb24f72a83e4efcc103bc6c7ed14361ca25. Desktop Rust egui 0.37/eframe/fastframe; no physical iOS9 ARMv7 evidence. Actual backend.rs (60a8d6cba6637f385a455b02288d60e337c7b36c) defines link states and command/event bridge. src/ui/conversation.rs (710e0e9f65e05f5932170d2684dc7420af985e48) implements conversation behavior using egui. Archive, models, bounded image handling, sticker metadata, themes and worker modules are candidate sources, not yet approved imports. Upstream now pins Oxidezap 719f29498124acaede51c555c8f1c7a1c423fb3d, distinct from our qualified c0d5bac823da23e23d0b749de947241fb5e67000; API reconciliation mandatory. Do not silently upgrade engine, import desktop dependencies or assume archive encryption compatibility.
- [IlyaBOT/ninegram](https://github.com/IlyaBOT/ninegram/tree/336fe613098e4cba5f14de50a2d422b3ce1f8f5e), MIT license blob 79404564c789864cc27ba196bcf6ce735d7b4620. Intended iOS 9.3/10 Objective-C UIKit MVP shell with mock backend; verified NGAppCoordinator.m builds iPad UISplitViewController; NGChatViewController.m uses UITableView reusable cells and composer; NGMessagingBackend.h (accef7d2837c48a923cb369645b3764a9c176555) abstracts list/conversation fetch and text send via completions. Preferred initial UI donor candidate, NOT physically verified. Missing production auth, persistence, rich media, paging, delivery status and live update/error semantics; must adapt interface and qualify on iPad. No Telegram runtime required.
- [Wazzup](https://repo.samcejko.eu/depictions/com.samcejko.wazzup/index.html) public indexed description identifies native iOS 6–10 ARMv7 client with linked-device chats and media; v0.1.2 explicitly compiled-only upstream. Existing local project work provides separate evidence. Firecrawl direct page returned DNS failure; GitHub candidate samcejko/wazzup returned 404; targeted searches did not locate accessible licensed original source. Binary archive availability does not grant source reuse rights. Keep as functional reference; reopen donor evaluation if exact source and license recovered. No binary patch/hook dependency in independent app.
- [LMhdez/ipad2-revival](https://github.com/LMhdez/ipad2-revival): patches/wazzup/MediaBudget.h (8a3bb3d0ec2e821aa007001ed9c5b4a4207a2aee), MediaPreview.h (d79c0211a0f2197ec243205b7268eccb155661dd), MediaSpool, MediaCrypto, MediaPhoto, MediaWebP, MediaTransport and tests are candidates. Audit ownership/licensing, dependencies, standalone interfaces and compatibility before import. Prefer reuse of portable bounded policy/preview components; avoid duplicate crypto/transport stacks and hardcoded offsets or original Wazzup hooks. Keep existing data untouched.
- [Gianluca18092004/whatsappLegacy-objc](https://github.com/Gianluca18092004/whatsappLegacy-objc): historical Objective-C chat controllers and XIBs; upstream reports performance/crash issues; no license verified. Reference only pending permissions.
- [JSQMessagesViewController](https://jessesquires.github.io/JSQMessagesViewController/): reusable chat component alternative if full shell unsuitable; verify historical revision, license and dependencies first.

## Decision and alternatives

Adopt reuse-first direction. A wholesale desktop ZapFast port is not preferred because its graphics and platform dependencies are unqualified. A wholesale Wazzup port is blocked by source/license access. A clean-sheet UIKit application is a fallback only for genuinely missing parts. Start by qualifying the existing Ninegram shell as a separate offline app candidate; use ZapFast application semantics and existing project media modules where compatible. The final donor choice remains provisional. Do not write a competing UI while donor qualification is pending.

## Integration plan / criteria

1. Preserve P2.2 and existing P3.1 diagnostic; verify P3.1 status independently. Pin donor commit, inventory files, source/asset licenses, imports and framework availability; include original license/attribution. Separate donor baseline and local patches.
2. Build the unmodified or minimally compatibility-patched Ninegram shell using the existing ARMv7 iOS 9.3 SDK/Theos pipeline, independent application identity, mock data only. No installation over Wazzup. Test launch, iPad split, rotations, keyboard, scrolling, resource warnings and RSS. Distinguish upstream implementation from actual physical acceptance.
3. Derive live ABI operations from actual donor service boundary and ZapFast command/event model: session state, paged chat/messages, text send, real acknowledgement states, bounded event queues, cancellation and ownership. Reuse upstream implementations with minimal adapters, not duplicate abstractions for their own sake.
4. Integrate offline fixtures first, then explicitly authorized live self-chat using independent session. Adapt existing cells to modern WhatsApp-like visuals, English first, then add media using existing compatible components. Never fake status, previews or data. No full media auto-download or extra permanent infrastructure.
5. Keep existing P1/P2 safety regressions; assess runtime memory against actual shell and realistic workloads. Do not claim compatibility or production approval before physical qualification.

## Consequences and limitations

P3 and P4 may proceed together rather than develop an abstract ABI disconnected from a real UI. Source retrieval was incomplete for Wazzup; Ninegram is an MVP, not a fully functional WhatsApp port. MIT permission does not automatically cover third-party assets/dependencies. No donor files were imported, compiled, or installed as part of this ADR. No new UI implementation was started. No change to device state, user account, existing Wazzup or qualified engine.


## Provenance checkpoint — 2026-12-03

The actual CI34 workflow at [a80f128](https://github.com/LMhdez/zapfast-legacy/blob/a80f128fc6bdfcea6900d035ffbd48d2c4ab335f/.github/workflows/zapfast-p43.yml) checks out the following exact sources. This is a build provenance record, not a blanket production acceptance.

| Role | Repository / revision | Evidence |
| --- | --- | --- |
| Protocol engine | [oxidezap/whatsapp-rust](https://github.com/oxidezap/whatsapp-rust/tree/c0d5bac823da23e23d0b749de947241fb5e67000) | [MIT](https://github.com/oxidezap/whatsapp-rust/blob/c0d5bac823da23e23d0b749de947241fb5e67000/LICENSE); pinned checkout and recorded upstream commit |
| Native UI donor | [IlyaBOT/ninegram](https://github.com/IlyaBOT/ninegram/tree/336fe613098e4cba5f14de50a2d422b3ce1f8f5e) | [MIT](https://github.com/IlyaBOT/ninegram/blob/336fe613098e4cba5f14de50a2d422b3ce1f8f5e/LICENSE); source inventory, hashes, patch and included donor license |
| Desktop behavior reference | [crmne/zapfast](https://github.com/crmne/zapfast/tree/c50a0d511930b4b56630b4deaa77449f8dc46d4c) | Existing ADR inspection; reference/candidate, not a wholesale desktop dependency or a claim that its archive code is imported |
| Build system | [theos/theos](https://github.com/theos/theos/tree/8167f59de02fd32cf45b16bfcb1330dfa5c9974c) | exact checkout |
| SDK | [theos/sdks](https://github.com/theos/sdks/tree/0222fd5413cf4b9af096f37b4621afa2688572f7) | iPhoneOS9.3.sdk |
| LLVM distribution | [L1ghtmann/llvm-project](https://github.com/L1ghtmann/llvm-project/releases/tag/test-210562a) | iOSToolchain-x86_64.tar.xz; CI records downloaded SHA256, not an independently established expected digest |
| Local integration | [daa50b8](https://github.com/LMhdez/zapfast-legacy/commit/daa50b8a7d67ca1b75cb469cab8cc2f553afd71b) | Objective-C adapter and synthetic persistence/recovery; exact additional local source pins in workflow |

GitHub and Firecrawl confirmed the two primary donor trees; GitHub LICENSE files confirm MIT for both primary repositories. Ninegram is an iOS 9/10 UIKit shell with mock backend, not a working WhatsApp or Telegram implementation. P6.7 physical acceptance is narrower than general donor/production qualification. Preserve attribution and verify dependency and asset licenses separately. Use existing upstream crypto, transport, protocol and UI components first; inspect crmne/zapfast for application behavior and portable algorithms where applicable. Do not silently advance upstream revisions or copy unlicensed Wazzup binaries/source. Any imported code must have exact source, license, local diff and qualification recorded. No production session or archive changes authorized by this record.

CI34 completed both gate and rust-armv7 jobs successfully; artifact 15667678454, zapfast-p43-evidence, 34993334 bytes, digest sha256:0d130c84ed2052d855645327f126eb41cf7078efdb06e66b810c2aff66767040. Binary IPA contents and individual hashes still require independent download and preflight; physical P6.8 unqualified.
