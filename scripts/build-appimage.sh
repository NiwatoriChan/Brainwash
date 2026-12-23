#!/usr/bin/env bash
# Build a portable x86_64 Linux AppImage for Brainwash.
#
# Usage: scripts/build-appimage.sh [options]
#   --release                Build release binary (default)
#   --debug                  Build debug binary
#   --binary <path>          Use a pre-built brainwash binary instead of running cargo build
#   --out-dir <dir>          Output directory (default: dist)
#   --version <ver>          Version string for artifact filename (default: workspace version)
#   --appimagetool <path>    Path to appimagetool binary/AppImage (or set APPIMAGETOOL)
#   --no-strip               Do not strip the staged binary inside AppDir
#   --no-verify              Skip extracting and smoke-checking the produced AppImage
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PROFILE="release"
BINARY_PATH=""
OUT_DIR="${ROOT}/dist"
VERSION=""
APPIMAGETOOL_BIN="${APPIMAGETOOL:-}"
STRIP_BIN=1
VERIFY=1

while [ "$#" -gt 0 ]; do
  case "$1" in
    --release) PROFILE="release" ;;
    --debug) PROFILE="debug" ;;
    --binary)
      shift
      BINARY_PATH="${1:?missing value for --binary}"
      ;;
    --binary=*) BINARY_PATH="${1#--binary=}" ;;
    --out-dir)
      shift
      OUT_DIR="${1:?missing value for --out-dir}"
      ;;
    --out-dir=*) OUT_DIR="${1#--out-dir=}" ;;
    --version)
      shift
      VERSION="${1:?missing value for --version}"
      ;;
    --version=*) VERSION="${1#--version=}" ;;
    --appimagetool)
      shift
      APPIMAGETOOL_BIN="${1:?missing value for --appimagetool}"
      ;;
    --appimagetool=*) APPIMAGETOOL_BIN="${1#--appimagetool=}" ;;
    --no-strip) STRIP_BIN=0 ;;
    --no-verify) VERIFY=0 ;;
    --help|-h)
      sed -n '2,12p' "$0"
      exit 0
      ;;
    *)
      echo "error: unknown option: $1" >&2
      exit 2
      ;;
  esac
  shift
done

if [ -z "$VERSION" ]; then
  VERSION="$(awk -F'"' '/^version[[:space:]]*=/{print $2; exit}' "$ROOT/Cargo.toml")"
fi
if [ -z "$VERSION" ]; then
  echo "error: could not determine workspace version from $ROOT/Cargo.toml" >&2
  exit 1
fi

run_cargo() {
  if [ -n "${IN_NIX_SHELL:-}" ] || command -v cargo >/dev/null 2>&1; then
    cargo "$@"
  elif command -v nix-shell >/dev/null 2>&1; then
    nix-shell "$ROOT/shell.nix" --run "$(printf '%q ' cargo "$@")"
  else
    echo "error: cargo not found in PATH" >&2
    exit 1
  fi
}

if [ -z "$BINARY_PATH" ]; then
  CARGO_ARGS=(build --manifest-path "$ROOT/Cargo.toml" --locked -p mybrain-app --bin brainwash)
  if [ "$PROFILE" = "release" ]; then
    CARGO_ARGS+=(--release)
  fi
  echo "Building Brainwash ($PROFILE, x86_64)..."
  run_cargo "${CARGO_ARGS[@]}"
  TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
  BINARY_PATH="$TARGET_DIR/$PROFILE/brainwash"
fi

if [ ! -f "$BINARY_PATH" ]; then
  echo "error: expected binary not found: $BINARY_PATH" >&2
  exit 1
fi

if [ -z "$APPIMAGETOOL_BIN" ]; then
  if command -v appimagetool >/dev/null 2>&1; then
    APPIMAGETOOL_BIN="$(command -v appimagetool)"
  else
    echo "error: appimagetool not found in PATH (pass --appimagetool <path> or set APPIMAGETOOL)" >&2
    exit 1
  fi
fi
if [ ! -x "$APPIMAGETOOL_BIN" ]; then
  echo "error: appimagetool is not executable: $APPIMAGETOOL_BIN" >&2
  exit 1
fi

APP_ID="io.github.niwatorichan.brainwash"
DESKTOP_SRC="$ROOT/assets/linux/${APP_ID}.desktop"
APPDATA_SRC="$ROOT/assets/linux/${APP_ID}.appdata.xml"
ICON_PNG_SRC="$ROOT/assets/icons/brainwash-256.png"
ICON_SVG_SRC="$ROOT/assets/icons/brainwash.svg"

for required in "$DESKTOP_SRC" "$APPDATA_SRC" "$ICON_PNG_SRC" "$ICON_SVG_SRC"; do
  if [ ! -f "$required" ]; then
    echo "error: required packaging asset missing: $required" >&2
    exit 1
  fi
done

WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/brainwash-appimage.XXXXXX")"
trap 'rm -rf "$WORK_DIR"' EXIT

APPDIR="$WORK_DIR/Brainwash.AppDir"
mkdir -p \
  "$APPDIR/usr/bin" \
  "$APPDIR/usr/share/applications" \
  "$APPDIR/usr/share/icons/hicolor/256x256/apps" \
  "$APPDIR/usr/share/icons/hicolor/scalable/apps" \
  "$APPDIR/usr/share/metainfo"

cp "$BINARY_PATH" "$APPDIR/usr/bin/brainwash"
chmod 755 "$APPDIR/usr/bin/brainwash"

if [ "$STRIP_BIN" -eq 1 ] && command -v strip >/dev/null 2>&1; then
  echo "Stripping staged binary..."
  strip --strip-unneeded "$APPDIR/usr/bin/brainwash" || true
fi

cp "$DESKTOP_SRC" "$APPDIR/${APP_ID}.desktop"
cp "$DESKTOP_SRC" "$APPDIR/usr/share/applications/${APP_ID}.desktop"
cp "$ICON_PNG_SRC" "$APPDIR/${APP_ID}.png"
cp "$ICON_PNG_SRC" "$APPDIR/.DirIcon"
cp "$ICON_PNG_SRC" "$APPDIR/usr/share/icons/hicolor/256x256/apps/${APP_ID}.png"
cp "$ICON_SVG_SRC" "$APPDIR/usr/share/icons/hicolor/scalable/apps/${APP_ID}.svg"
cp "$APPDATA_SRC" "$APPDIR/usr/share/metainfo/${APP_ID}.appdata.xml"

cat > "$APPDIR/AppRun" <<'EOF'
#!/bin/sh
set -eu
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/brainwash" "$@"
EOF
chmod 755 "$APPDIR/AppRun"

mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"
OUT_APPIMAGE="$OUT_DIR/Brainwash-${VERSION}-x86_64.AppImage"
rm -f "$OUT_APPIMAGE" "${OUT_APPIMAGE}.sha256"

echo "Packaging AppImage: $OUT_APPIMAGE"
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$APPIMAGETOOL_BIN" --no-appstream "$APPDIR" "$OUT_APPIMAGE"
chmod 755 "$OUT_APPIMAGE"

if [ "$VERIFY" -eq 1 ]; then
  echo "Verifying AppImage extraction..."
  VERIFY_DIR="$WORK_DIR/verify"
  mkdir -p "$VERIFY_DIR"
  (
    cd "$VERIFY_DIR"
    "$OUT_APPIMAGE" --appimage-extract >/dev/null
    test -x "$VERIFY_DIR/squashfs-root/AppRun"
    test -x "$VERIFY_DIR/squashfs-root/usr/bin/brainwash"
    test -f "$VERIFY_DIR/squashfs-root/${APP_ID}.desktop"
    test -f "$VERIFY_DIR/squashfs-root/${APP_ID}.png"
  )
fi

if command -v sha256sum >/dev/null 2>&1; then
  (
    cd "$OUT_DIR"
    sha256sum "$(basename "$OUT_APPIMAGE")" > "$(basename "$OUT_APPIMAGE").sha256"
  )
fi

echo "Built AppImage: $OUT_APPIMAGE"
ls -lh "$OUT_APPIMAGE"
