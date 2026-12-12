#!/bin/sh
# Builds the app for the iOS simulator as target/Routune.app (no Xcode project needed).
set -e
cd "$(dirname "$0")/.."
IPHONEOS_DEPLOYMENT_TARGET=15.0 cargo build --release --target aarch64-apple-ios-sim --bin routune
app=target/Routune.app
rm -rf "$app" && mkdir -p "$app"
cp ios/Info.plist "$app/"
cp target/aarch64-apple-ios-sim/release/routune "$app/"
codesign --force --sign - "$app"
echo "$PWD/$app"
