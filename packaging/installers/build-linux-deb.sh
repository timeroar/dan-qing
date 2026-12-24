#!/usr/bin/env bash
# Build a DanQing Debian package (.deb) from a Linux portable tar.gz.
#
# Usage:
#   VERSION=0.2.0 packaging/installers/build-linux-deb.sh <x64|arm64> [PORTABLE_DIR] [OUT_DIR]
#
#   PORTABLE_DIR  directory holding DanQing-<VERSION>-linux-<arch>-portable.tar.gz (default: dist)
#   OUT_DIR       directory for danqing_<VERSION>_<amd64|arm64>.deb (default: dist)
#
# Layout matches the locally built v0.1.0 packages:
#   /opt/danqing/            portable payload (binary + license materials), minus the portable share/ tree
#   /usr/bin/danqing         launcher that execs /opt/danqing/danqing
#   /usr/share/applications/danqing.desktop
#   /usr/share/icons/hicolor/scalable/apps/danqing-final.svg
#   /usr/share/doc/danqing/  copyright, NOTICE, THIRD_PARTY.md, REBUILD.md.gz, README.Debian
#
# Requires: bash, tar, dpkg-deb. fakeroot is used when available.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
VERSION="${VERSION:?VERSION is required (e.g. 0.1.0)}"
ARCH="${1:?usage: $0 <x64|arm64> [PORTABLE_DIR] [OUT_DIR]}"
PORTABLE_DIR="${2:-dist}"
OUT_DIR="${3:-dist}"

case "$ARCH" in
  x64) DEB_ARCH=amd64 ;;
  arm64) DEB_ARCH=arm64 ;;
  *) echo "unknown arch: $ARCH (expected x64 or arm64)" >&2; exit 1 ;;
esac

command -v dpkg-deb >/dev/null 2>&1 || { echo "dpkg-deb not found" >&2; exit 1; }

TAR="${PORTABLE_DIR}/DanQing-${VERSION}-linux-${ARCH}-portable.tar.gz"
[ -f "$TAR" ] || { echo "missing $TAR" >&2; exit 1; }

WORK="$(mktemp -d "${TMPDIR:-/tmp}/danqing-deb.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT
ROOT="${WORK}/danqing_${VERSION}_${DEB_ARCH}"
mkdir -p "$WORK/extract" "$ROOT" "$OUT_DIR"

tar -C "$WORK/extract" -xzpf "$TAR"
TOP="${WORK}/extract/DanQing-${VERSION}-linux-${ARCH}-portable"
[ -d "$TOP" ] || { echo "unexpected portable layout in $TAR" >&2; exit 1; }
[ -f "$TOP/danqing" ] || { echo "danqing binary missing in $TAR" >&2; exit 1; }

mkdir -p \
  "$ROOT/opt/danqing" \
  "$ROOT/usr/bin" \
  "$ROOT/usr/share/applications" \
  "$ROOT/usr/share/icons/hicolor/scalable/apps" \
  "$ROOT/usr/share/doc/danqing" \
  "$ROOT/DEBIAN"

# Application payload (binary + license materials)
cp -a "$TOP"/. "$ROOT/opt/danqing/"
chmod 755 "$ROOT/opt/danqing/danqing"

# PATH wrapper
cat > "$ROOT/usr/bin/danqing" <<'WRAP'
#!/bin/sh
exec /opt/danqing/danqing "$@"
WRAP
chmod 755 "$ROOT/usr/bin/danqing"

# Desktop entry with absolute Exec
if [ -f "$TOP/share/applications/danqing.desktop" ]; then
  sed -e 's|^Exec=.*|Exec=/usr/bin/danqing %u|' \
      -e 's|^Icon=.*|Icon=danqing-final|' \
      -e '/^MimeType=/d' \
      "$TOP/share/applications/danqing.desktop" > "$ROOT/usr/share/applications/danqing.desktop"
  echo 'MimeType=x-scheme-handler/trdanqing;' >> "$ROOT/usr/share/applications/danqing.desktop"
else
  cat > "$ROOT/usr/share/applications/danqing.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=DanQing
Name[zh]=丹青
Exec=/usr/bin/danqing %u
Icon=danqing-final
Terminal=false
Categories=Graphics;2DGraphics;RasterGraphics;
MimeType=x-scheme-handler/trdanqing;
DESKTOP
fi
chmod 644 "$ROOT/usr/share/applications/danqing.desktop"

if [ -f "$TOP/share/icons/hicolor/scalable/apps/danqing-final.svg" ]; then
  cp "$TOP/share/icons/hicolor/scalable/apps/danqing-final.svg" \
    "$ROOT/usr/share/icons/hicolor/scalable/apps/danqing-final.svg"
else
  cp "$REPO_ROOT/assets/logo/danqing-final.svg" \
    "$ROOT/usr/share/icons/hicolor/scalable/apps/danqing-final.svg"
fi
chmod 644 "$ROOT/usr/share/icons/hicolor/scalable/apps/danqing-final.svg"

# Debian docs
cp "$ROOT/opt/danqing/LICENSE" "$ROOT/usr/share/doc/danqing/copyright"
cp "$ROOT/opt/danqing/NOTICE" "$ROOT/usr/share/doc/danqing/NOTICE"
cp "$ROOT/opt/danqing/THIRD_PARTY.md" "$ROOT/usr/share/doc/danqing/THIRD_PARTY.md"
gzip -9 -n -c "$ROOT/opt/danqing/REBUILD.md" > "$ROOT/usr/share/doc/danqing/REBUILD.md.gz"
cat > "$ROOT/usr/share/doc/danqing/README.Debian" <<README
DanQing (丹青) ${VERSION}
Installed under /opt/danqing with a launcher at /usr/bin/danqing.
Configuration and data directories remain compatible with the former ShadeWisp paths.
README
chmod 644 "$ROOT/usr/share/doc/danqing/"*

# Approximate installed size in KiB
SIZE_K="$(du -sk "$ROOT/opt" "$ROOT/usr" | awk '{s+=$1} END{print s}')"

cat > "$ROOT/DEBIAN/control" <<CONTROL
Package: danqing
Version: ${VERSION}
Section: graphics
Priority: optional
Architecture: ${DEB_ARCH}
Maintainer: timeroar <https://github.com/timeroar/dan-qing>
Installed-Size: ${SIZE_K}
Depends: libc6
Recommends: libfreetype6, libfontconfig1, libxkbcommon0, libxcb1
Homepage: https://github.com/timeroar/dan-qing
Description: DanQing (丹青) — open-source AI image studio
 DanQing is a desktop AI image generation and editing app built with Rust and
 GPUI. This package installs the same binary shipped in the portable release,
 plus desktop entry and icon. Licensed under the Apache License, Version 2.0.
CONTROL
chmod 755 "$ROOT/DEBIAN"
chmod 644 "$ROOT/DEBIAN/control"

# Remove portable share tree from /opt (already installed system-wide)
rm -rf "$ROOT/opt/danqing/share"

DEB="${OUT_DIR}/danqing_${VERSION}_${DEB_ARCH}.deb"
rm -f "$DEB"
echo "Building $DEB"
if command -v fakeroot >/dev/null 2>&1; then
  fakeroot dpkg-deb --build --root-owner-group "$ROOT" "$DEB"
else
  dpkg-deb --build --root-owner-group "$ROOT" "$DEB"
fi
dpkg-deb -I "$DEB"
dpkg-deb -c "$DEB"
