#!/bin/bash
# Builds target/slint-spike.apk for arm64 with the SDK command line tools only (no Gradle).
# Needs ANDROID_HOME and ANDROID_NDK_HOME (r30 or newer: Slint's prebuilt Skia is built with it).
set -euo pipefail
cd "$(dirname "$0")/.."
: "${ANDROID_HOME:?}" "${ANDROID_NDK_HOME:?}"
toolchain=$(echo "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin)
export CC_aarch64_linux_android="$toolchain/aarch64-linux-android26-clang"
export CXX_aarch64_linux_android="$toolchain/aarch64-linux-android26-clang++"
export AR_aarch64_linux_android="$toolchain/llvm-ar"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CC_aarch64_linux_android"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"
export ANDROID_NDK="$ANDROID_NDK_HOME"
cargo build --release --lib --target aarch64-linux-android

tools=$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)
platform=$(ls -d "$ANDROID_HOME"/platforms/android-* | sort -V | tail -1)
work=target/apk; rm -rf "$work"; mkdir -p "$work/lib/arm64-v8a"
cp target/aarch64-linux-android/release/libslint_spike.so "$work/lib/arm64-v8a/"
# Slint needs the C++ runtime next to it when Skia links it dynamically.
if "$toolchain/llvm-readelf" -d "$work/lib/arm64-v8a/libslint_spike.so" | grep -q 'libc++_shared'; then
  cp "$toolchain/../sysroot/usr/lib/aarch64-linux-android/libc++_shared.so" "$work/lib/arm64-v8a/"
fi
# The manifest has no classes of its own; Slint loads its Java helper from memory.
"$tools/aapt2" link -o "$work/base.apk" --manifest android/AndroidManifest.xml -I "$platform/android.jar"
(cd "$work" && zip -q -0 -r base.apk lib)
"$tools/zipalign" -f -P 16 4 "$work/base.apk" "$work/aligned.apk"
key=target/spike-debug.keystore
[ -f "$key" ] || keytool -genkeypair -keystore "$key" -storepass android -keypass android -alias spike -keyalg RSA -validity 3650 -dname "CN=Slint spike" 2>/dev/null
"$tools/apksigner" sign --ks "$key" --ks-pass pass:android --out target/slint-spike.apk "$work/aligned.apk"
ls -lh target/slint-spike.apk
