#!/usr/bin/env bash
# Build a DanQing Windows NSIS setup.exe from a Windows portable zip.
#
# Usage:
#   VERSION=0.2.0 packaging/installers/build-windows-setup.sh <x64|arm64> [PORTABLE_DIR] [OUT_DIR]
#
#   PORTABLE_DIR  directory holding DanQing-<VERSION>-windows-<arch>-portable.zip (default: dist)
#   OUT_DIR       directory for DanQing-<VERSION>-windows-<arch>-setup.exe (default: dist)
#
# Runs on Linux (Debian makensis) and on Windows under Git Bash (NSIS makensis.exe).
# The installer definition is packaging/windows/danqing.nsi, the same script used for
# the locally built v0.1.0 setup.exe files. The setup.exe is unsigned.
#
# Requires: bash, makensis, and unzip or python3 (to unpack the portable zip).
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
VERSION="${VERSION:?VERSION is required (e.g. 0.1.0)}"
ARCH="${1:?usage: $0 <x64|arm64> [PORTABLE_DIR] [OUT_DIR]}"
PORTABLE_DIR="${2:-dist}"
OUT_DIR="${3:-dist}"
NSI="${REPO_ROOT}/packaging/windows/danqing.nsi"
ICO="${ICO:-$REPO_ROOT/assets/logo/danqing-final.ico}"

case "$ARCH" in
  x64|arm64) ;;
  *) echo "unknown arch: $ARCH (expected x64 or arm64)" >&2; exit 1 ;;
esac

MAKENSIS=""
for c in makensis makensis.exe "/c/Program Files (x86)/NSIS/makensis.exe" "/c/Program Files/NSIS/makensis.exe"; do
  if command -v "$c" >/dev/null 2>&1 || [ -x "$c" ]; then MAKENSIS="$c"; break; fi
done
[ -n "$MAKENSIS" ] || { echo "makensis not found; install NSIS" >&2; exit 1; }
[ -f "$ICO" ] || { echo "icon missing: $ICO" >&2; exit 1; }
[ -f "$NSI" ] || { echo "NSIS script missing: $NSI" >&2; exit 1; }

ZIP="${PORTABLE_DIR}/DanQing-${VERSION}-windows-${ARCH}-portable.zip"
[ -f "$ZIP" ] || { echo "missing $ZIP" >&2; exit 1; }

WORK="$(mktemp -d "${TMPDIR:-/tmp}/danqing-setup.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$WORK/extract" "$OUT_DIR"
# NSIS resolves a relative OutFile against the .nsi directory, not the current directory.
OUT_DIR="$(cd "$OUT_DIR" && pwd)"

if command -v unzip >/dev/null 2>&1; then
  unzip -q "$ZIP" -d "$WORK/extract"
elif command -v python3 >/dev/null 2>&1; then
  python3 -m zipfile -e "$ZIP" "$WORK/extract"
else
  echo "need unzip or python3 to unpack $ZIP" >&2; exit 1
fi

TOP="${WORK}/extract/DanQing-${VERSION}-windows-${ARCH}-portable"
PAYLOAD="${WORK}/payload-${ARCH}"
[ -d "$TOP" ] || { echo "unexpected portable layout in $ZIP" >&2; exit 1; }
mkdir -p "$PAYLOAD"
cp -a "$TOP"/. "$PAYLOAD"/
[ -f "$PAYLOAD/danqing.exe" ] || { echo "danqing.exe missing in payload" >&2; exit 1; }
[ -f "$PAYLOAD/LICENSE" ] || { echo "LICENSE missing in payload" >&2; exit 1; }

# APP_VERSION_NUMERIC: three numeric parts (NSIS appends .0)
IFS=. read -r A B C _ <<<"${VERSION}.0.0.0"
NUMERIC="${A}.${B}.${C}"

SETUP="${OUT_DIR}/DanQing-${VERSION}-windows-${ARCH}-setup.exe"
rm -f "$SETUP"

# NSIS is a native program: on Windows under Git Bash, hand it Windows paths.
native() {
  if command -v cygpath >/dev/null 2>&1; then cygpath -w "$1"; else printf '%s' "$1"; fi
}
# NSIS treats backslashes as escapes, so compiler paths must use forward slashes.
# PAYLOAD is also passed with forward slashes, and danqing.nsi joins it with /.
nsppath() { native "$1" | sed 's|\\|/|g'; }
winpath() { native "$1" | sed 's|/|\\|g'; }

echo "Building $SETUP"
"$MAKENSIS" -V2 -INPUTCHARSET UTF8 \
  "-DAPP_VERSION=${VERSION}" \
  "-DAPP_VERSION_NUMERIC=${NUMERIC}" \
  "-DSETUP_PATH=$(nsppath "$SETUP")" \
  "-DPAYLOAD=$(nsppath "$PAYLOAD")" \
  "-DAPP_ARCH=${ARCH}" \
  "-DICO_PATH=$(nsppath "$ICO")" \
  "$(nsppath "$NSI")"

[ -f "$SETUP" ] || { echo "setup.exe was not produced" >&2; exit 1; }
if command -v file >/dev/null 2>&1; then file "$SETUP"; fi
ls -l "$SETUP"
