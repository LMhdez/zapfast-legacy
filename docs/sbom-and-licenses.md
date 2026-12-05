# ZapFast Legacy SBOM & Third-Party Licenses

## Pinned C Codec Libraries (`native/media/build-codecs.sh`)

| Component | Version | License | Verification SHA-256 |
|---|---|---|---|
| `libwebp` (+ `libwebpdemux`, `sharpyuv`) | `1.6.0` | BSD-3-Clause (COPYING / PATENTS bundled) | `e4ab7009bf0629fd11982d4c2aa83964cf244cffba7347ecd39019a9e38c4564` |
| `libogg` | `1.3.6` | BSD-3-Clause (`COPYING` bundled) | `83e6704730683d004d20e21b8f7f55dcb3383cdf84c0daedf30bde175f774638` |
| `opus` | `1.6.1` | BSD-3-Clause (`COPYING` bundled) | `6ffcb593207be92584df15b32466ed64bbec99109f007c82205f0194572411a1` |
| `opusfile` | `0.12` | BSD-3-Clause (`COPYING` bundled) | `118d8601c12dd6a44f52423e68ca9083cc9f2bfe72da7a8c1acb22a80ae3550b` |

## Core Rust Engine & iOS 9.3 SDK Frameworks

- **Upstream Engine (`whatsapp-rust`)**: pinned commit `c0d5bac823da23e23d0b749de947241fb5e67000` (MIT). Locked `Cargo.lock` with bundled `libsqlite3-sys` (`sqlite-storage-bundled`), `diesel` 2.4, `rustls`, `ring`/`RustCryptoProvider`, `zeroize`, `subtle`, `tokio`, `wacore`.
- **UI Donor Base**: pinned in `.github/workflows/zapfast-p43.yml` (MIT), patched minimally via `native/ui/patch-live-donor.py`.
- **LLVM ARMv7 Toolchain Archive**: `iOSToolchain-x86_64.tar.xz` pinned to exact byte length `86163280` and SHA-256 `a72a7a577e2fbe2838b6b5e9c72034fa7d114af96f0e1d4b016f18730ce4056e`, verified before extraction via `scripts/verify-toolchain-archive.py` (`ZFL-A01-004`).
- **Linked iOS 9.3 Frameworks**: `Foundation`, `UIKit`, `CoreGraphics`, `QuartzCore`, `AVFoundation`, `CoreMedia`, `CoreVideo`, `Security`, `CoreFoundation`, `ImageIO`, `Photos`, `AudioToolbox`, `VideoToolbox`.
## Preview distribution evidence

Each profile generates an SPDX 2.3 document and distribution inventory from the actual `cargo rustc` ARMv7 release build and the Preview linker map. The Cargo artifact stream records the selected `whatsapp-rust` package, features, custom target and target libraries alongside separately inventoried host tools and build dependencies. The inventory records which static archive members retain symbols in the link map. Rust target inputs without directly attributable members remain in the disclosure because ThinLTO can inline across crates. The inventory lists unattributed engine objects explicitly.

Codec entries use the versions above and record SHA-256 per archive. The link map identifies selected archive members, including the distinction between an archive built as part of a codec distribution and members selected for the executable. The Preview inventory covers libwebp, libogg, opus and opusfile.

`Rust-THIRD-PARTY-NOTICES.txt` lists the target components and declared licenses. `Rust-License-Texts.zip` contains source notices, including the Oxidezap workspace MIT license, the libsignal curve BSD notice and the Buffa notice for waproto. The [pinned supplemental sources](../qualification/preview-notice-sources.json) supply the Rust 1.100.0 and WebRTC.rs workspace terms, and the crc32c license declaration, Apache license text and Zlib attribution. Build inventory entries record source URLs and digests for these texts. The generator converts the reviewed Cargo legacy slash spellings to SPDX `OR` expressions and preserves the original declaration in the inventory. Any missing text or unknown declaration is reported explicitly. The first-party package retains `NOASSERTION` because no repository-wide license declaration was available.

The build validates the SPDX document with SPDX Tools and bundles it, the inventory, the Rust notice index and source texts, both upstream MIT licenses and the codec notices. Uploaded-artifact readback verifies the signed executable hash, link-map and archive evidence, relevant directory contents and notice digests, and compares the embedded inventory and texts with the corresponding uploaded files. The namespace includes the exact commit, run attempt, normal/SSH profile, and executable SHA-256.

The ARMv7 verifier recomputes all code pages through the signature boundary and validates the XML/DER entitlement hashes and any requirements blob. The distribution ZIP digest covers the packaged resources. On-device trust and installation are tracked under T26.
