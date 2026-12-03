# P6.9G correction: upstream media parity and cumulative TDD

Date: 2026-12-03. Status: active corrective qualification; no release or device installation.
User requirement: compare defined upstream sources, stop treating 4 MiB as a photo/file limit, and preserve all previous features through unit, functional and global regression tests. This supersedes the earlier incremental JPEG/PDF-only completion narrative, not the existing architecture/security decisions.

## Source hierarchy and observed semantics

- [ADR-0003](adr/0003-reuse-first-application-ui.md) defines the sources. Behavioral reference: [ZapFast 0.21.3 c50a0d511930b4b56630b4deaa77449f8dc46d4c](https://github.com/crmne/zapfast/tree/c50a0d511930b4b56630b4deaa77449f8dc46d4c), inspected worker.rs 13845–14180: upload_media, whatsapp_audio_mime, whatsapp_video_mime, prepare_media, prepare_document, prepare_sticker. Also inspected the separately recorded 3b1cb3c96c3a10d67c5be6d223284f5dfb307831. Both inspected classifiers agree. The desktop dependency pin differs from our engine; no automatic upgrade.
- Engine [Oxidezap c0d5bac823da23e23d0b749de947241fb5e67000](https://github.com/oxidezap/whatsapp-rust/tree/c0d5bac823da23e23d0b749de947241fb5e67000): src/upload.rs 554–615, wacore/src/upload.rs 490–614, wacore/src/download.rs 133 onward, src/media.rs. Confirmed file-backed UploadSource is supported (reader_from arbitrary offset, exact encrypted length), streaming encryption uses an 8 KiB read buffer, upload_stream uses the HTTP execute_upload interface, and automatic sidecar is generated for Audio/Ptt/Video/Gif. This is not a claim that the current selected iOS HTTP adapter, decoder, or device achieves a fixed RSS. Verify the actual adapter, retransmission, blocking/cancellation, sidecar growth and disk usage.
- [Ninegram 336fe613098e4cba5f14de50a2d422b3ce1f8f5e](https://github.com/IlyaBOT/ninegram/tree/336fe613098e4cba5f14de50a2d422b3ce1f8f5e) is the UIKit shell, not protocol/format authority.
- [ipad2-revival MediaBudget.h](https://github.com/LMhdez/ipad2-revival/blob/main/patches/wazzup/MediaBudget.h) blob 8a3bb3d0ec2e821aa007001ed9c5b4a4207a2aee: previous receive policy already distinguished 10 MiB photo, 32 MiB video, 16 MiB audio, 1 MiB sticker; 128 MiB disk budget. MediaSpool.h blob 1de4d232501f0460ba192b11858c723423960620 documents unlinked private temporary file ownership. These are design evidence, not service limits or approved source imports. Wazzup original source/license remains blocked per ADR-0003. Audit exact source and license before copying components.
- [Context7 /oxidezap/whatsapp-rust docs](https://github.com/oxidezap/whatsapp-rust/blob/main/_autodocs/api-reference/media.md) and [Firecrawl upstream API documentation](https://whatsapp-rust.jlucaso.com/api/upload) corroborate streaming and MIME roles; current docs may differ from pinned code, which is authoritative. Apple [CGImageSource](https://developer.apple.com/documentation/imageio/cgimagesource) supports file URL/data provider sources; SDK9 and device behavior must be qualified.

## Media coverage matrix (send; not a claim of receive parity)

| Input/feature | Verified desktop/protocol behavior | Legacy state / required adaptation |
|---|---|---|
| JPEG | Preserve JPEG bytes; thumbnail/dimensions | Candidate only; 4 MiB and 12 MP restrictions not accepted as product limits |
| PNG, WebP photo, BMP, TIFF | Decode and encode JPEG | Missing; ImageIO or existing WebP decoder, bounded downsampling/encoding; preserve as document when unsupported |
| HEIC/HEIF, RAW, other modern photos | Not in upstream inline classifier; document fallback | Missing; no assumption of native iOS9 HEIF decode; original as document; compatible codec only after audit |
| MP4 | Video, poster/duration/dimensions, sidecar | Missing send; use AVFoundation metadata/poster without full decode |
| MOV, WebM, MKV, AVI, other video | Document fallback; desktop explicitly avoids unsupported video message due to silent loss | Missing; preserve bytes, no forced transcode |
| MP3, M4A, AAC, AMR, OGG | audio/mpeg, audio/mp4, audio/aac, audio/amr, audio/ogg; aliases normalized | Missing send; distinguish audio from voice, verify actual codecs |
| PTT/voice | Dedicated audio metadata/ptt and sidecar, waveform where available | Missing send and recording; reuse Opus/AVFoundation where compatible |
| GIF | Dedicated GIF video send uses MP4 and gifPlayback; raw unclassified file can be document | Missing; no invented conversion support |
| Static and animated WebP sticker | Sticker media key/type, dimensions and animation metadata; maker uses libwebp | Missing send; reuse audited decoder/encoder, sticker metadata and packs semantics |
| PDF and all other documents | Explicit document or fallback, original bytes/name/MIME | PDF candidate only; generic documents missing |
| Captions, replies, forward/CDN reuse, view once, multiple attachments | Desktop source implements these pathways; verify individually | Pending; preserve protections, ordering and nonpersistent protected data |
| Link thumbnails, sticker packs, round video, live photos, product/catalog and protocol-only media | Separate classes, not ordinary attachment formats | Inventory separately; no blanket promise to enable unsupported service features |

## Correction to size policy

4 MiB remains a temporary safety ceiling only for the existing buffered ABI, not an accepted file-size/product limit. Do not remove the ceiling until a qualified alternative exists. Do not simply increase Vec/NSData sizes or force low-resolution input. Target path: explicit selection -> private file-backed source (prefer descriptor ownership, no follow, no arbitrary remote paths) -> limited metadata/thumbnail -> upstream streaming encryption into private ciphertext spool -> repeatable offset reader -> upstream upload_stream -> existing send/ACK correlation and archive policy. Reserve disk dynamically using actual encrypted length, free space and concurrent working set; one transfer initially; cleanup/cancellation and crash recovery. Do not persist plaintext temporary files unnecessarily. File size limits must distinguish service limits, available storage, transfer timeout, decode budget and sidecar/working-set budget. Keep original-as-document mode and normal-image mode. 16 MiB and 48 MiB are regression fixtures, not production limits; test realistic larger files, boundaries, format aliases and fallback, not artificially padded headers as a substitute for real media fixtures. Physical peak RSS and performance against a prior candidate must be measured, including iOS picker internals.

## Global TDD correction / evidence

- Existing ADR-0002 requires RED, GREEN, REFACTOR, QUALIFY. User now explicitly requires cumulative global, unit and functional testing. Do not progress feature implementation when existing suite fails; a test-first commit in Draft may intentionally be RED, never deploy/merge it. No deleting/weakening previous tests to pass. Verify the exact commit, actual job execution and failure reason; no skipped-as-success. New tests are added before functional code. Any exception documented.
- CI #53 (47179054619) and #54 (47180136579) failed at independent Objective-C preview compilation, -Warc-retain-cycles on pending block. Fixed weak capture in 80bd0a963e011d0a1aaa79eacfca8fa2e78b036c; ARMv7 requalification pending.
- Linux #148 (47179727745) and #149 (47179743327) passed prior subset, not global feature qualification.
- 7a57315ce424167f172628123c2a9578d5cc564a expands host from 10/17 to all 17 existing public offline contracts, independent named tests. CI #154/#155/#157 failed on newly introduced regex escaping, not a feature result; 894cbbb262bd503dbbeeb1c3cd259d654414c26b fixes regex. Inventory guard fails on missing/extra contracts. 
- b25dc5263f838274024842c2961ccf3377d29a22 makes integrated CI run on candidate native/script changes, checkout exact github.sha, cumulative current Python host tests, fail prerequisite gate instead of skip. Historical qualification sources remain pinned for original canary references. CI #55 gate passed; ARMv7 job still compiling at last observation.
- e3cdaee5393861d2a7f7bb0bd7d5fee6f908b5eb adds a separate RED contract using synthetic UploadResponse metadata for 16 MiB+1 JPEG and 48 MiB+3 PDF. Current builder still rejects them at 4 MiB; expected failure must be observed in the named test before GREEN. No real upload or large file acceptance asserted. f85bbdfd90598b978f0c2ac0ca46816af0ff221b registers 18th host test and runs pinned upstream upload/download unit and offline HTTP retry/resume tests. 69270c48ed695069b0816fdf03e26e75999bafcc adds corresponding ARMv7 physical canary marker.
- All existing host policy, identity, encrypted archive, pagination, codec, history, routing, receipts, and send tests retained. ARMv7 compile does not execute UIKit or canaries on hardware. Unit success does not prove service interoperability.

## Required gates before progress/release

1. Obtain actual full RED output; fix harness failures and distinguish them from feature RED. All previous 17 contracts must pass separately.
2. Implement smallest metadata-size correction and streaming file transport using pinned upstream, add RED/GREEN tests for real large files, offset/resume, auth/tamper rejection, bounded IO, cleanup, wrong route, cancel, storage exhaustion and hash equality.
3. For each matrix row: failing functional fixture first; run existing contracts, upstream offline tests, codec fixtures and exact ARMv7 link. Preserve previous JPEG/PDF, history, group sender isolation, ACKs and archive invariants.
4. Actual iPad acceptance: prior physical baseline, pairing/resume only when authorized, UI and real synthetic media fixtures, RSS, responsiveness, disk cleanup, restart, non-destructive history. No account data or credentials in logs; no real-service tests in CI.
5. Controlled live interoperability only after explicit authorization. Draft PR #3 remains unmerged; no installation or account operation in this checkpoint.

No feature parity or production-readiness claim until the above gates are satisfied.
