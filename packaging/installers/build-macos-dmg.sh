#!/usr/bin/env bash
# Build an unsigned DanQing macOS DMG installer from a macOS portable tar.gz. macOS only.
#
# Usage:
#   VERSION=0.2.0 packaging/installers/build-macos-dmg.sh <arm64|x64> [PORTABLE_DIR] [OUT_DIR]
#
# Output: OUT_DIR/DanQing-<VERSION>-macos-<arch>.dmg (default OUT_DIR: dist)
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
ARCH="${1:?usage: $0 <arm64|x64> [PORTABLE_DIR] [OUT_DIR]}"
PORTABLE_DIR="${2:-dist}"
OUT_DIR="${3:-dist}"
WORK_DIR="${WORK_DIR:-$OUT_DIR/installer-work}"

if [ "$(uname -s)" != "Darwin" ]; then
  echo "macOS DMG installers are built on macOS (hdiutil). This host is $(uname -s)." >&2
  exit 1
fi

bash "$HERE/create-macos-app.sh" "$ARCH" "$PORTABLE_DIR" "$WORK_DIR"
bash "$HERE/create-dmg.sh" "$ARCH" "$WORK_DIR" "$OUT_DIR"
rm -rf "${WORK_DIR}"
