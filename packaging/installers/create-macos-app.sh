#!/usr/bin/env bash
# Create an unsigned DanQing.app bundle from a macOS portable tar.gz.
#
# Usage:
#   VERSION=0.2.0 packaging/installers/create-macos-app.sh <arm64|x64> [PORTABLE_DIR] [WORK_DIR]
#
#   PORTABLE_DIR  directory holding DanQing-<VERSION>-macos-<arch>-portable.tar.gz (default: dist)
#   WORK_DIR      working directory; the bundle is written to WORK_DIR/macos-<arch>/DanQing.app
#                 (default: a temporary directory under the system temp dir is NOT used;
#                  default is "dist/installer-work")
#
# Bundle layout matches the v0.1.0 DMG installers:
#   DanQing.app/Contents/Info.plist, PkgInfo, MacOS/danqing,
#   Resources/{DanQing.icns, LICENSE, LICENSE-COMMERCIAL.md, NOTICE, THIRD_PARTY.md, REBUILD.md, licenses/}
#
# Intended for macOS (uses sips + iconutil for the icon). No signing is performed.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
VERSION="${VERSION:?VERSION is required (e.g. 0.1.0)}"
ARCH="${1:?usage: $0 <arm64|x64> [PORTABLE_DIR] [WORK_DIR]}"
PORTABLE_DIR="${2:-dist}"
WORK_DIR="${3:-dist/installer-work}"
ICON_SRC="${ICON_SRC:-$REPO_ROOT/assets/logo/danqing-final-128.png}"

case "$ARCH" in
  arm64|x64) ;;
  *) echo "unknown arch: $ARCH (expected arm64 or x64)" >&2; exit 1 ;;
esac

PORTABLE_TAR="${PORTABLE_DIR}/DanQing-${VERSION}-macos-${ARCH}-portable.tar.gz"
WORK="${WORK_DIR}/macos-${ARCH}"
APP="${WORK}/DanQing.app"

[ -f "$PORTABLE_TAR" ] || { echo "missing $PORTABLE_TAR" >&2; exit 1; }

rm -rf "$WORK"
mkdir -p "$WORK/extract" "$APP/Contents/MacOS" "$APP/Contents/Resources/licenses"

tar -C "$WORK/extract" -xzpf "$PORTABLE_TAR"
TOP="${WORK}/extract/DanQing-${VERSION}-macos-${ARCH}-portable"
[ -d "$TOP" ] || { echo "unexpected portable layout in $PORTABLE_TAR" >&2; exit 1; }
[ -f "$TOP/danqing" ] || { echo "danqing binary missing in $PORTABLE_TAR" >&2; exit 1; }

cp -p "$TOP/danqing" "$APP/Contents/MacOS/danqing"
chmod 755 "$APP/Contents/MacOS/danqing"

for f in LICENSE LICENSE-COMMERCIAL.md NOTICE THIRD_PARTY.md REBUILD.md; do
  [ -f "$TOP/$f" ] || { echo "license material missing: $f" >&2; exit 1; }
  cp -p "$TOP/$f" "$APP/Contents/Resources/$f"
done
[ -d "$TOP/licenses" ] && cp -Rp "$TOP/licenses/." "$APP/Contents/Resources/licenses/"

# Icon: build DanQing.icns from the repo logo when iconutil/sips are available (macOS).
if command -v iconutil >/dev/null 2>&1 && command -v sips >/dev/null 2>&1 && [ -f "$ICON_SRC" ]; then
  ICONSET="${WORK}/DanQing.iconset"
  mkdir -p "$ICONSET"
  sips -z 16 16     "$ICON_SRC" --out "$ICONSET/icon_16x16.png" >/dev/null
  sips -z 32 32     "$ICON_SRC" --out "$ICONSET/icon_16x16@2x.png" >/dev/null
  sips -z 32 32     "$ICON_SRC" --out "$ICONSET/icon_32x32.png" >/dev/null
  sips -z 64 64     "$ICON_SRC" --out "$ICONSET/icon_32x32@2x.png" >/dev/null
  sips -z 128 128   "$ICON_SRC" --out "$ICONSET/icon_128x128.png" >/dev/null
  sips -z 256 256   "$ICON_SRC" --out "$ICONSET/icon_128x128@2x.png" >/dev/null
  sips -z 256 256   "$ICON_SRC" --out "$ICONSET/icon_256x256.png" >/dev/null
  sips -z 512 512   "$ICON_SRC" --out "$ICONSET/icon_256x256@2x.png" >/dev/null
  sips -z 512 512   "$ICON_SRC" --out "$ICONSET/icon_512x512.png" >/dev/null
  sips -z 1024 1024 "$ICON_SRC" --out "$ICONSET/icon_512x512@2x.png" >/dev/null
  iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/DanQing.icns"
  ICON_KEY=$'\n  <key>CFBundleIconFile</key>\n  <string>DanQing</string>'
else
  ICON_KEY=""
  echo "warning: iconutil/sips unavailable; shipping .app without icns" >&2
fi

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>en</string>
  <key>CFBundleExecutable</key>
  <string>danqing</string>
  <key>CFBundleIdentifier</key>
  <string>com.timeroar.danqing</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>DanQing</string>
  <key>CFBundleDisplayName</key>
  <string>DanQing</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>CFBundleVersion</key>
  <string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key>
  <string>12.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>${ICON_KEY}
  <key>CFBundleURLTypes</key>
  <array>
    <dict>
      <key>CFBundleURLName</key>
      <string>com.timeroar.danqing.import</string>
      <key>CFBundleURLSchemes</key>
      <array>
        <string>trdanqing</string>
      </array>
    </dict>
  </array>
</dict>
</plist>
PLIST

printf 'APPL????' > "$APP/Contents/PkgInfo"

echo "Created $APP"
