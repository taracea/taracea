#!/usr/bin/env bash
# Build the desktop demo and boot it headless under Xvfb.
#
# It needs webkit2gtk-4.1, gtk+-3.0, Xvfb and dbus-run-session. On Alpine:
#   apk add webkit2gtk-4.1-dev xvfb dbus
# On Debian/Ubuntu:
#   apt-get install libwebkit2gtk-4.1-dev libgtk-3-dev xvfb dbus
#
# The reference container is musl, where the final binary must link dynamically
# against the system WebKit. Those flags only apply to the bin, so dependencies
# keep the normal cache.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

if [[ ! -d apps/demo-host/web/generated/app || ! -f target/taracea-files.component.wasm ]]; then
  ./scripts/build-web.sh
fi

link_flags=()
# Capture first: with `pipefail`, `grep -q` closes the pipe and rustc exits on
# SIGPIPE, which would make the detection falsely fail.
rustc_host="$(rustc -vV)"
if [[ "$rustc_host" == *"-linux-musl"* ]]; then
  link_flags=(-C target-feature=-crt-static -C link-arg=-L/usr/lib -C link-arg=-L/lib)
fi

cargo rustc -p taracea-demo-host --bin taracea-files-desktop \
  --features desktop -- "${link_flags[@]}"

display="${TARACEA_DISPLAY:-:99}"
Xvfb "$display" -screen 0 1280x800x24 >/tmp/taracea-xvfb.log 2>&1 &
xvfb=$!
broker="$(mktemp -d)"
cleanup() {
  kill "$xvfb" 2>/dev/null || true
  rm -rf "$broker"
}
trap cleanup EXIT
sleep 0.5

DISPLAY="$display" \
WEBKIT_DISABLE_COMPOSITING_MODE=1 \
WEBKIT_DISABLE_DMABUF_RENDERER=1 \
LIBGL_ALWAYS_SOFTWARE=1 \
GDK_BACKEND=x11 \
dbus-run-session -- ./target/debug/taracea-files-desktop \
  --root "$broker" --smoke
