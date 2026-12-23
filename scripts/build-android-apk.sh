#!/usr/bin/env bash
# Build and sign a native Android APK for Brainwash (powered by Rune) without Gradle.
#
# Usage: scripts/build-android-apk.sh [options]
#   --release                        Build Rust cdylib with --release (default)
#   --debug                          Build Rust cdylib in debug profile
#   --abi <abi[,abi...]>             Target ABI(s): arm64-v8a, armeabi-v7a, x86_64, x86
#                                    (default: arm64-v8a; comma-separated builds a universal APK)
#   --strip <none|debuginfo|symbols> Native .so strip mode in APK (default: symbols for release,
#                                    debuginfo for debug; target/ .so stays untouched)
#   --compress-native-libs           Deflate lib/<abi>/*.so and classes*.dex (-9) and set
#                                    android:extractNativeLibs="true" on staged manifest
#   --minify                         Shrink and optimize DEX with R8 (falls back to d8)
#   --compact                        Shorthand enabling --compress-native-libs and --minify
#   --out-dir <dir>                  Output directory (default: dist)
#   --version <ver>                  Version string for artifact filename (default: workspace version)
#   --install                        Install and launch on connected adb device after building
#
# Signing (optional; falls back to an auto-generated debug keystore when unset):
#   ANDROID_KEYSTORE_PATH (or RUNE_ANDROID_KEYSTORE)
#   ANDROID_KEYSTORE_PASS (or RUNE_ANDROID_STORE_PASS)
#   ANDROID_KEY_ALIAS     (or RUNE_ANDROID_KEY_ALIAS)
#   ANDROID_KEY_PASS      (or RUNE_ANDROID_KEY_PASS; defaults to keystore pass)
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PROFILE="release"
ABI_CSV="arm64-v8a"
STRIP_MODE=""
COMPRESS_NATIVE_LIBS=0
MINIFY=0
OUT_DIR="${ROOT}/dist"
VERSION=""
INSTALL=0

while [ "$#" -gt 0 ]; do
  case "$1" in
    --release) PROFILE="release" ;;
    --debug) PROFILE="debug" ;;
    --abi)
      shift
      ABI_CSV="${1:?missing value for --abi}"
      ;;
    --abi=*) ABI_CSV="${1#--abi=}" ;;
    --strip)
      shift
      STRIP_MODE="${1:?missing value for --strip}"
      ;;
    --strip=*) STRIP_MODE="${1#--strip=}" ;;
    --compress-native-libs) COMPRESS_NATIVE_LIBS=1 ;;
    --minify) MINIFY=1 ;;
    --compact)
      COMPRESS_NATIVE_LIBS=1
      MINIFY=1
      ;;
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
    --install) INSTALL=1 ;;
    --help|-h)
      sed -n '2,24p' "$0"
      exit 0
      ;;
    *)
      echo "error: unknown option: $1" >&2
      exit 2
      ;;
  esac
  shift
done

if [ -z "$STRIP_MODE" ]; then
  if [ "$PROFILE" = "release" ]; then
    STRIP_MODE="symbols"
  else
    STRIP_MODE="debuginfo"
  fi
fi

case "$STRIP_MODE" in
  none|debuginfo|symbols) ;;
  *)
    echo "error: invalid --strip '$STRIP_MODE' (expected none, debuginfo, or symbols)" >&2
    exit 2
    ;;
esac

if [ -z "$VERSION" ]; then
  VERSION="$(awk -F'"' '/^version[[:space:]]*=/{print $2; exit}' "$ROOT/Cargo.toml")"
fi
if [ -z "$VERSION" ]; then
  echo "error: could not determine workspace version from $ROOT/Cargo.toml" >&2
  exit 1
fi

for cmd in cargo python3 kotlinc zip; do
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "error: required command not found in PATH: $cmd" >&2
    exit 1
  fi
done

PKG="mybrain-android"
LIB_STEM="brainwash_android"
ANDROID_CRATE_DIR="$ROOT/crates/mybrain-android"
SRC_MANIFEST="$ANDROID_CRATE_DIR/AndroidManifest.xml"
RES_DIR="$ANDROID_CRATE_DIR/res"
MIN_API=26

if [ ! -f "$SRC_MANIFEST" ]; then
  echo "error: AndroidManifest.xml not found: $SRC_MANIFEST" >&2
  exit 1
fi

# Parse comma-separated ABI list
IFS=',' read -r -a RAW_ABIS <<< "$ABI_CSV"
ABIS=()
for raw_abi in "${RAW_ABIS[@]}"; do
  abi="$(printf '%s' "$raw_abi" | tr -d '[:space:]')"
  [ -n "$abi" ] || continue
  case "$abi" in
    arm64-v8a|armeabi-v7a|x86_64|x86) ;;
    *)
      echo "error: unsupported ABI '$abi' (expected arm64-v8a, armeabi-v7a, x86_64, or x86)" >&2
      exit 2
      ;;
  esac
  duplicate=0
  for existing in "${ABIS[@]+"${ABIS[@]}"}"; do
    if [ "$existing" = "$abi" ]; then
      duplicate=1
      break
    fi
  done
  if [ "$duplicate" -eq 0 ]; then
    ABIS+=("$abi")
  fi
done
if [ "${#ABIS[@]}" -eq 0 ]; then
  echo "error: at least one Android ABI must be specified" >&2
  exit 2
fi

abi_to_rust_target() {
  case "$1" in
    arm64-v8a) echo "aarch64-linux-android" ;;
    armeabi-v7a) echo "armv7-linux-androideabi" ;;
    x86_64) echo "x86_64-linux-android" ;;
    x86) echo "i686-linux-android" ;;
  esac
}

abi_to_clang_prefix() {
  case "$1" in
    arm64-v8a) echo "aarch64-linux-android" ;;
    armeabi-v7a) echo "armv7a-linux-androideabi" ;;
    x86_64) echo "x86_64-linux-android" ;;
    x86) echo "i686-linux-android" ;;
  esac
}

# Locate Android SDK, NDK, platform jar, and build-tools
SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
if [ -z "$SDK" ] || [ ! -d "$SDK" ]; then
  echo "error: ANDROID_HOME (or ANDROID_SDK_ROOT) is not set or missing" >&2
  exit 1
fi

NDK="${ANDROID_NDK_LATEST_HOME:-${ANDROID_NDK_HOME:-}}"
if [ -z "$NDK" ] && [ -d "$SDK/ndk" ]; then
  NDK="$(ls -1d "$SDK"/ndk/* 2>/dev/null | sort -V | tail -n 1)"
fi
if [ -z "$NDK" ] || [ ! -d "$NDK" ]; then
  echo "error: Android NDK not found (set ANDROID_NDK_LATEST_HOME or ANDROID_NDK_HOME)" >&2
  exit 1
fi

PLATFORM_DIR=""
for cand in $(ls -1d "$SDK"/platforms/android-* 2>/dev/null | sort -V); do
  if [ -f "$cand/android.jar" ]; then
    PLATFORM_DIR="$cand"
  fi
done
BUILD_TOOLS=""
for cand in $(ls -1d "$SDK"/build-tools/* 2>/dev/null | sort -V); do
  if [ -x "$cand/aapt2" ] && [ -x "$cand/d8" ] && [ -x "$cand/zipalign" ] && [ -x "$cand/apksigner" ]; then
    BUILD_TOOLS="$cand"
  fi
done
ANDROID_JAR="${PLATFORM_DIR:+${PLATFORM_DIR}/android.jar}"
if [ -z "$ANDROID_JAR" ] || [ ! -f "$ANDROID_JAR" ] || [ -z "$BUILD_TOOLS" ]; then
  echo "error: Android SDK platform or build-tools (aapt2, d8, zipalign, apksigner) missing under $SDK" >&2
  exit 1
fi

ZIPALIGN_HELP="$("$BUILD_TOOLS/zipalign" 2>&1 || true)"
if ! printf '%s\n' "$ZIPALIGN_HELP" | grep -Eq '(^|[[:space:]])-P([[:space:]]|<)'; then
  echo "error: $BUILD_TOOLS/zipalign does not support -P 16 (install Android SDK Build-Tools 35.0.0+)" >&2
  exit 1
fi

HOST_OS="$(uname -s)"
case "$HOST_OS" in
  Linux) PREBUILT_CANDIDATES=("linux-x86_64") ;;
  Darwin) PREBUILT_CANDIDATES=("darwin-aarch64" "darwin-x86_64") ;;
  *)
    echo "error: unsupported host OS: $HOST_OS" >&2
    exit 1
    ;;
esac

NDK_BIN=""
for candidate in "${PREBUILT_CANDIDATES[@]}"; do
  if [ -d "$NDK/toolchains/llvm/prebuilt/$candidate/bin" ]; then
    NDK_BIN="$NDK/toolchains/llvm/prebuilt/$candidate/bin"
    break
  fi
done
if [ -z "$NDK_BIN" ]; then
  echo "error: Android NDK LLVM prebuilt bin directory not found under $NDK" >&2
  exit 1
fi

find_ndk_clang() {
  local prefix="$1"
  if [ -x "$NDK_BIN/${prefix}${MIN_API}-clang" ]; then
    echo "$NDK_BIN/${prefix}${MIN_API}-clang"
    return 0
  fi
  local best_above_api="" best_above_path="" best_below_api="" best_below_path=""
  for candidate in "$NDK_BIN/${prefix}"*-clang; do
    [ -x "$candidate" ] || continue
    local base api
    base="$(basename "$candidate")"
    api="${base#"$prefix"}"
    api="${api%-clang}"
    case "$api" in
      ''|*[!0-9]*) continue ;;
    esac
    if [ "$api" -gt "$MIN_API" ]; then
      if [ -z "$best_above_api" ] || [ "$api" -lt "$best_above_api" ]; then
        best_above_api="$api"
        best_above_path="$candidate"
      fi
    elif [ "$api" -lt "$MIN_API" ]; then
      if [ -z "$best_below_api" ] || [ "$api" -gt "$best_below_api" ]; then
        best_below_api="$api"
        best_below_path="$candidate"
      fi
    fi
  done
  if [ -n "$best_below_path" ]; then
    echo "$best_below_path"
  elif [ -n "$best_above_path" ]; then
    echo "$best_above_path"
  else
    return 1
  fi
}

# Resolve target directory and pinned Rune Kotlin host sources via cargo metadata
readarray -t META_LINES < <(
  python3 - "$ROOT/Cargo.toml" <<'PY'
import json
import subprocess
import sys
from pathlib import Path

manifest = sys.argv[1]
raw = subprocess.check_output(
    ["cargo", "metadata", "--format-version", "1", "--manifest-path", manifest],
    text=True,
)
meta = json.loads(raw)
target_dir = meta["target_directory"]
rune_dir = None
for pkg in meta["packages"]:
    if pkg["name"] == "rune":
        rune_dir = str(Path(pkg["manifest_path"]).parent)
        break
if not rune_dir:
    sys.stderr.write("error: could not locate `rune` package in cargo metadata\n")
    sys.exit(1)
print(target_dir)
print(rune_dir)
PY
)
TARGET_DIR="${CARGO_TARGET_DIR:-${META_LINES[0]}}"
RUNE_CRATE_DIR="${META_LINES[1]}"
RUNE_KOTLIN_DIR="$RUNE_CRATE_DIR/android/src/main/java/dev/rune"
RUNE_PROGUARD_RULES="$RUNE_CRATE_DIR/android/proguard-rules.pro"

if [ ! -d "$RUNE_KOTLIN_DIR" ]; then
  echo "error: Rune Kotlin host directory not found: $RUNE_KOTLIN_DIR" >&2
  exit 1
fi

prepare_manifest_for_compressed_libs() {
  python3 - "$1" "$2" <<'PY'
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

ANDROID_NS = "http://schemas.android.com/apk/res/android"
ATTR = f"{{{ANDROID_NS}}}extractNativeLibs"
src = Path(sys.argv[1])
dst = Path(sys.argv[2])

prefixes = {}
for _, (prefix, uri) in ET.iterparse(src, events=("start-ns",)):
    if prefix and uri not in prefixes:
        prefixes[uri] = prefix
        ET.register_namespace(prefix, uri)
tree = ET.parse(src)
if ANDROID_NS not in prefixes:
    ET.register_namespace("android", ANDROID_NS)

app = tree.getroot().find("application")
if app is None:
    sys.stderr.write(f"error: {src} is missing <application>\n")
    sys.exit(1)
val = app.attrib.get(ATTR)
if val is not None and val.strip().lower() != "true":
    sys.stderr.write(f'error: {src} sets android:extractNativeLibs="{val}", conflicting with --compress-native-libs\n')
    sys.exit(1)
app.set(ATTR, "true")
tree.write(dst, encoding="utf-8", xml_declaration=True)
PY
}

# Build Rust cdylib for each requested ABI
declare -A BUILT_SOS
CARGO_PROFILE_ARGS=()
if [ "$PROFILE" = "release" ]; then
  CARGO_PROFILE_ARGS=(--release)
fi

for abi in "${ABIS[@]}"; do
  TARGET="$(abi_to_rust_target "$abi")"
  PREFIX="$(abi_to_clang_prefix "$abi")"
  CC_PATH="$(find_ndk_clang "$PREFIX")" || {
    echo "error: Android NDK clang not found for $abi (${PREFIX}*-clang) in $NDK_BIN" >&2
    exit 1
  }
  CXX_PATH="${CC_PATH}++"
  AR_PATH="$NDK_BIN/llvm-ar"
  TARGET_ENV="${TARGET//-/_}"
  TARGET_UPPER="$(printf '%s' "$TARGET_ENV" | tr '[:lower:]' '[:upper:]')"

  echo "Building $PKG for $abi ($TARGET, $PROFILE)..."
  env \
    "CC_${TARGET_ENV}=$CC_PATH" \
    "CXX_${TARGET_ENV}=$CXX_PATH" \
    "AR_${TARGET_ENV}=$AR_PATH" \
    "CARGO_TARGET_${TARGET_UPPER}_LINKER=$CC_PATH" \
    cargo build \
      --manifest-path "$ROOT/Cargo.toml" \
      --locked \
      --target "$TARGET" \
      -p "$PKG" \
      ${CARGO_PROFILE_ARGS[@]+"${CARGO_PROFILE_ARGS[@]}"}

  SO_PATH="$TARGET_DIR/$TARGET/$PROFILE/lib${LIB_STEM}.so"
  if [ ! -f "$SO_PATH" ]; then
    echo "error: expected shared library not found: $SO_PATH" >&2
    exit 1
  fi

  # Verify JNI_OnLoad is exported
  if ! "$NDK_BIN/llvm-nm" -D --defined-only "$SO_PATH" | awk '{print $NF}' | sed 's/@.*//' | grep -qx "JNI_OnLoad"; then
    echo "error: required symbol JNI_OnLoad missing from $SO_PATH" >&2
    exit 1
  fi
  echo "Verified JNI_OnLoad export in $SO_PATH"
  BUILT_SOS["$abi"]="$SO_PATH"
done

# Stage APK workspace
if [ "${#ABIS[@]}" -eq 1 ]; then
  ABI_LABEL="${ABIS[0]}"
else
  ABI_LABEL="universal"
fi

WORK="$TARGET_DIR/android/$PKG/work-$ABI_LABEL"
rm -rf "$WORK"
mkdir -p "$WORK/dex" "$WORK/apk"

EFFECTIVE_MANIFEST="$SRC_MANIFEST"
if [ "$COMPRESS_NATIVE_LIBS" -eq 1 ]; then
  prepare_manifest_for_compressed_libs "$SRC_MANIFEST" "$WORK/AndroidManifest.xml"
  EFFECTIVE_MANIFEST="$WORK/AndroidManifest.xml"
fi

AAPT2_LINK_ARGS=(
  link
  -I "$ANDROID_JAR"
  --manifest "$EFFECTIVE_MANIFEST"
  --min-sdk-version "$MIN_API"
)

if [ -d "$RES_DIR" ] && [ -n "$(find "$RES_DIR" -type f -print -quit)" ]; then
  echo "Compiling Android resources from $RES_DIR..."
  "$BUILD_TOOLS/aapt2" compile --dir "$RES_DIR" -o "$WORK/compiled-res.zip"
  AAPT2_LINK_ARGS+=(--auto-add-overlay "$WORK/compiled-res.zip")
fi

if [ "$MINIFY" -eq 1 ]; then
  AAPT2_LINK_ARGS+=(--proguard "$WORK/aapt2-proguard-rules.pro")
fi
AAPT2_LINK_ARGS+=(-o "$WORK/unaligned.apk")

echo "Linking Android manifest and resources..."
"$BUILD_TOOLS/aapt2" "${AAPT2_LINK_ARGS[@]}"

echo "Compiling Rune Kotlin host (dev.rune)..."
kotlinc -cp "$ANDROID_JAR" -jvm-target 11 -d "$WORK/classes.jar" "$RUNE_KOTLIN_DIR"/*.kt

# Locate kotlin-stdlib.jar (following symlinks on kotlinc)
KOTLIN_STDLIB=""
KOTLINC_REAL="$(readlink -f "$(command -v kotlinc)")"
KOTLINC_ROOT="$(cd "$(dirname "$KOTLINC_REAL")/.." && pwd)"
for candidate in \
  "${KOTLIN_HOME:-}/lib/kotlin-stdlib.jar" \
  "${KOTLIN_HOME:-}/libexec/lib/kotlin-stdlib.jar" \
  "$KOTLINC_ROOT/lib/kotlin-stdlib.jar" \
  "$KOTLINC_ROOT/libexec/lib/kotlin-stdlib.jar" \
  "/usr/share/kotlinc/lib/kotlin-stdlib.jar"; do
  if [ -n "$candidate" ] && [ -f "$candidate" ]; then
    KOTLIN_STDLIB="$candidate"
    break
  fi
done
if [ -z "$KOTLIN_STDLIB" ]; then
  echo "error: kotlin-stdlib.jar not found (set KOTLIN_HOME)" >&2
  exit 1
fi

D8_INPUTS=("$WORK/classes.jar" "$KOTLIN_STDLIB")
USED_R8=0
if [ "$MINIFY" -eq 1 ]; then
  JAVA_BIN=""
  if [ -n "${JAVA_HOME:-}" ] && [ -x "$JAVA_HOME/bin/java" ]; then
    JAVA_BIN="$JAVA_HOME/bin/java"
  elif command -v java >/dev/null 2>&1; then
    JAVA_BIN="$(command -v java)"
  fi
  D8_JAR="$BUILD_TOOLS/lib/d8.jar"
  if [ -n "$JAVA_BIN" ] && [ -f "$D8_JAR" ] && "$JAVA_BIN" -cp "$D8_JAR" com.android.tools.r8.R8 --version >/dev/null 2>&1; then
    R8_PG_ARGS=(--pg-conf "$WORK/aapt2-proguard-rules.pro")
    if [ -f "$RUNE_PROGUARD_RULES" ]; then
      R8_PG_ARGS+=(--pg-conf "$RUNE_PROGUARD_RULES")
    fi
    echo "Shrinking and dexing JVM bytecode with R8..."
    "$JAVA_BIN" -cp "$D8_JAR" com.android.tools.r8.R8 \
      --release \
      --lib "$ANDROID_JAR" \
      --min-api "$MIN_API" \
      --output "$WORK/dex" \
      "${R8_PG_ARGS[@]}" \
      "${D8_INPUTS[@]}"
    USED_R8=1
  else
    echo "warning: --minify requested, but R8 or java unavailable; falling back to d8" >&2
  fi
fi

if [ "$USED_R8" -eq 0 ]; then
  echo "Dexing JVM bytecode with d8..."
  "$BUILD_TOOLS/d8" --lib "$ANDROID_JAR" --min-api "$MIN_API" --output "$WORK/dex" "${D8_INPUTS[@]}"
fi

cp "$WORK"/dex/classes*.dex "$WORK/apk/"

LLVM_STRIP="$NDK_BIN/llvm-strip"
SO_ZIP_PATHS=()
for abi in "${ABIS[@]}"; do
  SO_SRC="${BUILT_SOS[$abi]}"
  mkdir -p "$WORK/apk/lib/$abi"
  STAGED_SO="$WORK/apk/lib/$abi/lib${LIB_STEM}.so"
  if [ "$STRIP_MODE" = "none" ]; then
    cp "$SO_SRC" "$STAGED_SO"
  else
    STRIP_FLAG="--strip-debug"
    if [ "$STRIP_MODE" = "symbols" ]; then
      STRIP_FLAG="--strip-all"
    fi
    if [ -x "$LLVM_STRIP" ] && "$LLVM_STRIP" "$STRIP_FLAG" -o "$STAGED_SO" "$SO_SRC" && [ -f "$STAGED_SO" ]; then
      echo "Stripped $abi .so ($STRIP_MODE): $(du -h "$SO_SRC" | cut -f1) -> $(du -h "$STAGED_SO" | cut -f1)"
    else
      echo "warning: llvm-strip $STRIP_FLAG unavailable or failed; packaging unstripped $SO_SRC" >&2
      cp "$SO_SRC" "$STAGED_SO"
    fi
  fi
  SO_ZIP_PATHS+=("lib/$abi/lib${LIB_STEM}.so")
done

echo "Packaging APK entries..."
(
  cd "$WORK/apk"
  if [ "$COMPRESS_NATIVE_LIBS" -eq 1 ]; then
    zip -q -9 "$WORK/unaligned.apk" classes*.dex "${SO_ZIP_PATHS[@]}"
  else
    zip -q -9 "$WORK/unaligned.apk" classes*.dex
    zip -q -0 "$WORK/unaligned.apk" "${SO_ZIP_PATHS[@]}"
  fi
)

echo "Aligning APK for 16 KiB page boundaries..."
"$BUILD_TOOLS/zipalign" -f -P 16 4 "$WORK/unaligned.apk" "$WORK/aligned.apk"
"$BUILD_TOOLS/zipalign" -c -P 16 4 "$WORK/aligned.apk"

# Signing configuration (release secrets if provided, otherwise debug keystore)
KEYSTORE="${ANDROID_KEYSTORE_PATH:-${RUNE_ANDROID_KEYSTORE:-}}"
STORE_PASS="${ANDROID_KEYSTORE_PASS:-${RUNE_ANDROID_STORE_PASS:-}}"
KEY_ALIAS="${ANDROID_KEY_ALIAS:-${RUNE_ANDROID_KEY_ALIAS:-}}"
KEY_PASS="${ANDROID_KEY_PASS:-${RUNE_ANDROID_KEY_PASS:-}}"

if [ -n "$KEYSTORE" ]; then
  if [ ! -f "$KEYSTORE" ]; then
    echo "error: release keystore not found: $KEYSTORE" >&2
    exit 1
  fi
  : "${STORE_PASS:?ANDROID_KEYSTORE_PASS (or RUNE_ANDROID_STORE_PASS) is required with keystore}"
  : "${KEY_ALIAS:?ANDROID_KEY_ALIAS (or RUNE_ANDROID_KEY_ALIAS) is required with keystore}"
  KEY_PASS="${KEY_PASS:-$STORE_PASS}"
  SIGN_KIND="release"
else
  KEYSTORE="$TARGET_DIR/android/debug.keystore"
  STORE_PASS="android"
  KEY_ALIAS="androiddebugkey"
  KEY_PASS="android"
  SIGN_KIND="debug"
  if [ ! -f "$KEYSTORE" ]; then
    mkdir -p "$(dirname "$KEYSTORE")"
    keytool -genkeypair -noprompt \
      -keystore "$KEYSTORE" \
      -storepass "$STORE_PASS" \
      -keypass "$KEY_PASS" \
      -alias "$KEY_ALIAS" \
      -keyalg RSA \
      -keysize 2048 \
      -validity 10000 \
      -dname "CN=Brainwash Debug,O=Brainwash,C=US" >/dev/null 2>&1
  fi
fi

mkdir -p "$OUT_DIR"
OUT_DIR="$(cd "$OUT_DIR" && pwd)"
OUT_APK="$OUT_DIR/Brainwash-${VERSION}-android-${ABI_LABEL}.apk"
rm -f "$OUT_APK" "${OUT_APK}.sha256"

echo "Signing APK ($SIGN_KIND keystore)..."
BW_KS_PASS="$STORE_PASS" BW_KEY_PASS="$KEY_PASS" "$BUILD_TOOLS/apksigner" sign \
  --ks "$KEYSTORE" \
  --ks-key-alias "$KEY_ALIAS" \
  --ks-pass "env:BW_KS_PASS" \
  --key-pass "env:BW_KEY_PASS" \
  --out "$OUT_APK" \
  "$WORK/aligned.apk"

echo "Verifying APK alignment and signature..."
"$BUILD_TOOLS/zipalign" -c -P 16 4 "$OUT_APK"
"$BUILD_TOOLS/apksigner" verify --print-certs "$OUT_APK"

if command -v sha256sum >/dev/null 2>&1; then
  (
    cd "$OUT_DIR"
    sha256sum "$(basename "$OUT_APK")" > "$(basename "$OUT_APK").sha256"
  )
fi

echo "Built APK: $OUT_APK"
ls -lh "$OUT_APK"

if [ "$INSTALL" -eq 1 ]; then
  APP_ID="$(awk -F'"' '/package=/{print $2; exit}' "$SRC_MANIFEST")"
  echo "Installing and launching $APP_ID..."
  adb install -r "$OUT_APK"
  adb shell am start -n "$APP_ID/dev.rune.RuneActivity"
fi
