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
- **Bundled SBOM & Notices (`ZFL-A01-003`)**: CI generates and embeds `SBOM.spdx.json` (SPDX 2.3 covering pinned C codecs and Cargo dependency graph via `scripts/generate-sbom.py`), `Rust-THIRD-PARTY-NOTICES.txt`, `whatsapp-rust-LICENSE.txt`, `Ninegram-LICENSE.txt`, and `Codec-Licenses/` inside `Payload/ZapFastPreview.app/`.
- **Entitlements**: No undocumented entitlements (`get-task-allow` / APNs / PushKit excluded cleanly). License notices copied inside IPA staging bundle via `build-codecs.sh` and `zapfast-p43.yml`.
