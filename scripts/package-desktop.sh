#!/usr/bin/env bash
# Stage a relocatable desktop demo: the binary next to the app component.
#
#   scripts/package-desktop.sh [--debug] [OUT_DIR]
#
# Default output is dist/desktop and the profile is release. The desktop binary
# embeds the page assets, so only the component needs to sit beside it.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

out="dist/desktop"
profile="release"
cargo_flags=(--release)
for arg in "$@"; do
  case "$arg" in
    --debug)
      profile="debug"
      cargo_flags=()
      ;;
    *)
      out="$arg"
      ;;
  esac
done

if [[ ! -f target/taracea-files.component.wasm ]]; then
  ./scripts/build-web.sh
fi

link_flags=()
rustc_host="$(rustc -vV)"
if [[ "$rustc_host" == *"-linux-musl"* ]]; then
  link_flags=(-C target-feature=-crt-static -C link-arg=-L/usr/lib -C link-arg=-L/lib)
fi

cargo rustc "${cargo_flags[@]}" -p taracea-demo-host --bin taracea-files-desktop \
  --features desktop -- "${link_flags[@]}"

rm -rf "$out"
mkdir -p "$out"
cp "target/$profile/taracea-files-desktop" "$out/"
cp target/taracea-files.component.wasm "$out/"
cat > "$out/README.txt" <<'EOF'
Taracea Files desktop demo

Run ./taracea-files-desktop [--open DIR] [--root DIR]

It serves the embedded renderer on an ephemeral loopback port, runs the app
component in wasmtime, and opens a native window. The broker root is the
directory passed with --open/--root (the current directory by default).
EOF
echo "packaged: $out"
ls -1 "$out"
