#!/bin/sh
# Builds the Ruwel showcase for the browser (wasm + WebGPU) into out/web, with Rune's own
# web-build.sh. Needs a rustup toolchain with the wasm32-unknown-unknown target and
# wasm-bindgen-cli 0.2.129 (the version in Cargo.lock). Run ./setup.sh first.
# Then serve it: python3 -m http.server 8000 -d out/web, and open http://localhost:8000
# in a browser with WebGPU (Chrome or Edge).
set -eu
H=$(cd "$(dirname "$0")" && pwd)
# Homebrew's keg-only rustup, if installed, provides the wasm32 standard library.
[ -d /opt/homebrew/opt/rustup/bin ] && PATH="/opt/homebrew/opt/rustup/bin:$PATH" && export PATH
cd "$H/rune-intui"
"$H/vendor/rune/scripts/web-build.sh" ruwel-showcase --out "$H/out/web" "$@"
