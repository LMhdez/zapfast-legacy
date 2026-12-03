#!/usr/bin/env bash
set -euo pipefail
set -euo pipefail
cargo +1.100.0 test --locked -p wacore --lib upload::tests -- --nocapture
cargo +1.100.0 test --locked -p wacore --lib download::tests -- --nocapture
cargo +1.100.0 test --locked -p whatsapp-rust --no-default-features --features mobile-core,tokio-runtime,tokio-transport,ureq-client,sqlite-storage-bundled --lib upload::tests -- --nocapture
