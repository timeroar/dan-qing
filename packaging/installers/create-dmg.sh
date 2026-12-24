#!/usr/bin/env bash
# Create an unsigned, compressed (UDZO) DanQing DMG with hdiutil. macOS only.
#
# Usage:
#   VERSION=0.2.0 packaging/installers/create-dmg.sh <arm64|x64> [WORK_DIR] [OUT_DIR]
#
#   WORK_DIR  directory containing macos-<arch>/DanQing.app produced by create-macos-app.sh
#             (default: dist/installer-work)
#   OUT_DIR   directory for DanQing-<VERSION>-macos-<arch>.dmg (default: dist)
#
# DMG root layout matches the v0.1.0 DMG installers: DanQing.app and an
# "Applications" symlink to /Applications. No signing or notarization is performed.
set -euo pipefail

VERSION="${VERSION:?VERSION is required (e.g. 0.1.0)}"
ARCH="${1:?usage: $0 <arm64|x64> [WORK_DIR] [OUT_DIR]}"
WORK_DIR="${2:-dist/installer-work}"
OUT_DIR="${3:-dist}"

case "$ARCH" in
  arm64|x64) ;;
  *) echo "unknown arch: $ARCH (expected arm64 or x64)" >&2; exit 1 ;;
esac

if [ "$(uname -s)" != "Darwin" ]; then
  echo "create-dmg.sh must run on macOS (hdiutil required). This host is $(uname -s)." >&2
  exit 1
fi
command -v hdiutil >/dev/null 2>&1 || { echo "hdiutil not found" >&2; exit 1; }

WORK="${WORK_DIR}/macos-${ARCH}"
APP="${WORK}/DanQing.app"
STAGE="${WORK}/dmg-stage"
OUT="${OUT_DIR}/DanQing-${VERSION}-macos-${ARCH}.dmg"

[ -d "$APP" ] || { echo "missing $APP; run create-macos-app.sh first" >&2; exit 1; }

rm -rf "$STAGE" "$OUT"
mkdir -p "$STAGE" "$OUT_DIR"
cp -Rp "$APP" "$STAGE/DanQing.app"
ln -s /Applications "$STAGE/Applications"

hdiutil create -volname "DanQing ${VERSION}" -srcfolder "$STAGE" -ov -format UDZO "$OUT"
hdiutil verify "$OUT"
ls -lh "$OUT"
