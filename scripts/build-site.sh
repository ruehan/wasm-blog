#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH:$PWD/target/tools"

if [ "${VERCEL:-}" = 1 ] && [ "$(uname -sm)" = "Linux x86_64" ]; then
  temp=$(mktemp -d)
  trap 'rm -rf "$temp"' EXIT
  export RUSTUP_TOOLCHAIN=stable
  if ! command -v rustup >/dev/null; then
    curl -fsSL --retry 3 https://sh.rustup.rs -o "$temp/rustup.sh"
    sh "$temp/rustup.sh" -y --profile minimal --default-toolchain stable --no-modify-path
  fi
  rustup target add wasm32-unknown-unknown
  version=0.2.105
  archive="wasm-bindgen-$version-x86_64-unknown-linux-musl"
  curl -fsSL --retry 3 "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/$version/$archive.tar.gz" -o "$temp/tool.tar.gz"
  echo "b391448c4926ac4b11425a6752484d85164e72489d97804461d5e868c643b88a  $temp/tool.tar.gz" | sha256sum -c -
  tar -xzf "$temp/tool.tar.gz" -C "$temp" "$archive/wasm-bindgen"
  export PATH="$temp/$archive:$PATH"
fi

./build.sh
node scripts/export-site.mjs
