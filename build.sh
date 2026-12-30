#!/bin/sh
set -eu
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH:$PWD/target/tools"
if ! command -v wasm-bindgen >/dev/null; then
    echo "Install wasm-bindgen-cli with cargo install --locked wasm-bindgen-cli --version 0.2.105" >&2
    exit 1
fi
node scripts/build-garage.mjs
node scripts/build-atlas.mjs
node scripts/build-wallpapers.mjs
export RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=+simd128"
cargo build --locked --release --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --out-dir dist target/wasm32-unknown-unknown/release/galpi.wasm
cargo build --locked --release --target wasm32-unknown-unknown --features gateway --example gateway
cp target/wasm32-unknown-unknown/release/examples/gateway.wasm dist/gateway.wasm
