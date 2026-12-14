#!/usr/bin/env bash
# Build the browser-side app and host components and transpile them with jco.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

out="$root/apps/demo-host/web/generated"
mkdir -p "$out"

cargo build -p taracea-files --target wasm32-unknown-unknown --release
wasm-tools component new \
  target/wasm32-unknown-unknown/release/taracea_files.wasm \
  -o target/taracea-files.component.wasm

cargo build -p taracea-host-web-wasm --target wasm32-unknown-unknown --release
wasm-tools component new \
  target/wasm32-unknown-unknown/release/taracea_host_web_wasm.wasm \
  -o target/taracea-web-host.component.wasm

rm -rf "$out/app" "$out/host"
npx --yes @bytecodealliance/jco@1.43.0 transpile \
  target/taracea-files.component.wasm -o "$out/app" --name files
npx --yes @bytecodealliance/jco@1.43.0 transpile \
  target/taracea-web-host.component.wasm -o "$out/host" --name host

echo "web bindings: $out"
