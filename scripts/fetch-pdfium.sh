#!/usr/bin/env bash
# Downloads a prebuilt PDFium (https://github.com/bblanchon/pdfium-binaries) into
# src-tauri/resources/pdfium so it ships inside the app bundle.
set -euo pipefail

VERSION="${PDFIUM_VERSION:-latest}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DEST="$ROOT/src-tauri/resources/pdfium"

case "$(uname -s)-$(uname -m)" in
  Darwin-*)        ASSET="pdfium-mac-univ.tgz" ;;   # universal: arm64 + x86_64
  Linux-x86_64)    ASSET="pdfium-linux-x64.tgz" ;;
  Linux-aarch64)   ASSET="pdfium-linux-arm64.tgz" ;;
  MINGW*|MSYS*|CYGWIN*) ASSET="pdfium-win-x64.tgz" ;;
  *) echo "No PDFium build for $(uname -s)-$(uname -m)" >&2; exit 1 ;;
esac
ASSET="${PDFIUM_ASSET:-$ASSET}"

if [ "$VERSION" = "latest" ]; then
  URL="https://github.com/bblanchon/pdfium-binaries/releases/latest/download/$ASSET"
else
  URL="https://github.com/bblanchon/pdfium-binaries/releases/download/$VERSION/$ASSET"
fi

if ls "$DEST"/*pdfium* >/dev/null 2>&1 && [ "${FORCE:-0}" != "1" ]; then
  echo "PDFium already in $DEST (FORCE=1 to refetch)"; exit 0
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
echo "Downloading $URL"
curl -fsSL "$URL" -o "$WORK/pdfium.tgz"
mkdir -p "$WORK/x" "$DEST"
tar -xzf "$WORK/pdfium.tgz" -C "$WORK/x"
# The library is in lib/ on macOS and Linux, bin/ on Windows.
find "$WORK/x" \( -name 'libpdfium.dylib' -o -name 'libpdfium.so' -o -name 'pdfium.dll' \) -exec cp {} "$DEST/" \;
cp "$WORK/x/LICENSE" "$DEST/LICENSE" 2>/dev/null || true
ls -l "$DEST"
