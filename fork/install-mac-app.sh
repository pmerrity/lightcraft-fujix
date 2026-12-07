#!/usr/bin/env bash
# lightcraft-fujix: build LightCraft.app from this checkout and install it in /Applications.
# Uses upstream's packaging/macos/package.sh (Apple silicon only, ad-hoc signed: fine on this Mac).
# Usage: fork/install-mac-app.sh [--no-open]
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin"
DEST=/Applications/LightCraft.app
BUILT="${CARGO_TARGET_DIR:-$ROOT/target}/macos-package/LightCraft.app"

echo "==> Building LightCraft.app from $ROOT ($(git -C "$ROOT" rev-parse --short HEAD))"
"$ROOT/packaging/macos/package.sh" --arch aarch64

if pgrep -x LightCraft >/dev/null; then
  echo
  echo "==> LightCraft is running. Quit it (Cmd+Q) to finish installing; waiting…"
  while pgrep -x LightCraft >/dev/null; do sleep 2; done
fi

echo "==> Installing $DEST"
rm -rf "$DEST"
ditto "$BUILT" "$DEST"
echo "==> Installed LightCraft $(defaults read "$DEST/Contents/Info" CFBundleShortVersionString)"
[[ "${1:-}" = "--no-open" ]] || open "$DEST"
