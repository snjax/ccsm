#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
DEB=""
for dir in src-tauri/target/release/bundle/deb target/release/bundle/deb; do
  if [ -d "$dir" ]; then
    DEB=$(find "$dir" -name "*.deb" | head -1)
    [ -n "$DEB" ] && break
  fi
done

APPIMAGE=""
for dir in src-tauri/target/release/bundle/appimage target/release/bundle/appimage; do
  if [ -d "$dir" ]; then
    APPIMAGE=$(find "$dir" -name "*.AppImage" | head -1)
    [ -n "$APPIMAGE" ] && break
  fi
done

echo "Built artifacts:"
echo "  DEB: $DEB"
echo "  AppImage: $APPIMAGE"

# Validate artifacts exist
test -f "$DEB" || { echo "DEB not found"; exit 1; }
test -f "$APPIMAGE" || { echo "AppImage not found"; exit 1; }

# Inspect .deb metadata
echo "--- .deb metadata ---"
if command -v dpkg-deb >/dev/null 2>&1; then
  dpkg-deb -f "$DEB" Package Version Maintainer Description
else
  tmpdir=$(mktemp -d)
  trap 'rm -rf "$tmpdir"' EXIT
  ar x "$DEB" --output "$tmpdir"
  tar -xOf "$tmpdir"/control.tar.* control | awk '
    /^(Package|Version|Maintainer|Description):/ { print }
  '
fi

# Inspect .deb file list briefly
echo "--- .deb contents (first 20) ---"
if command -v dpkg-deb >/dev/null 2>&1; then
  dpkg-deb -c "$DEB" | head -20
else
  tar -tf "$tmpdir"/data.tar.* | head -20
fi

# AppImage info
echo "--- AppImage size ---"
ls -lh "$APPIMAGE"

echo "Package smoke test passed."
