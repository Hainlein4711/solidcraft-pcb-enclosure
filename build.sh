#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")"
(cd crate && cargo test --locked)
(cd crate && cargo clippy --tests -- -D warnings)
(cd crate && cargo clippy --target wasm32-unknown-unknown -- -D warnings)
(cd crate && cargo build --release --target wasm32-unknown-unknown)
wasm-tools component new crate/target/wasm32-unknown-unknown/release/pcb_enclosure.wasm -o pcb-enclosure/pcb-enclosure.wasm
solidcraft-cli plugin check pcb-enclosure
solidcraft-cli plugin test pcb-enclosure --require-cases
node scripts/check-docs.mjs
node scripts/check-dialogs.mjs pcb-enclosure
