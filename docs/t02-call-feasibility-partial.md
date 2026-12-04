# T02 Partial Call Feasibility Analysis (code-ci-only)

Engine revision: `c0d5bac823da23e23d0b749de947241fb5e67000` (`oxidezap/whatsapp-rust`)

## Observed Feature Graph & Media Architecture
- `voip-control` (`wacore/voip-control`): signaling and `CallPhase`/`CallSession` state machine only; returns `MediaSetupError::NoBackend` without an engine backend.
- `voip-engine-wacore` / `voip-runtime` (`voip-control` + `wacore/voip`): sans-IO VoIP engine (SRTP, SFrame, WAHKDF).
- `voip-relay-native`: `voip-runtime` + `tokio-runtime` (`tokio/macros`, `tokio/net`) + `rtc-dtls` (`crypto-ring`, reusing `ring` without a second crypto library) + `rtc-sctp` + `rtc-datachannel` + `rtc-shared`.
- `voip-mlow`: `voip-runtime` + `wacore/voip-mlow` (built-in 16 kHz / 960-sample PCM/MLOW adapter).
- `voip-encoded`: encoded Opus/MLOW payload transport without the Rust `opus` crate (compatible with static `libopus 1.6.1` from `native/media/build-codecs.sh`).
- Video path (`src/voip/video.rs`): pre-encoded H.264 Constrained Baseline (`avc1.42E01F`) Annex-B access units with repeated SPS/PPS (`VideoSource` / `VideoSink`), requiring iOS `AVFoundation` / `VideoToolbox` hardware capture/encode/decode verification on A5.

## Physical Blocker (`av_hardware_permissions`)
- Execution scope is `code-ci-only` (`agy/cloud-go.json` schema 4).
- Physical iPad2,4 (A5 ARMv7, iOS 9.3.5) AVFoundation/VideoToolbox/AudioUnit/CoreAudio hardware capability, mic/camera permissions, and ARMv7 target link/canary observation are unavailable in this session.
- `T02` is therefore recorded `BLOCKED` per `agy/launch-prompt.md` §6; independent tasks (`T03`–`T22`) proceed without excluding call requirements (`T23` remains blocked on `T02`).
