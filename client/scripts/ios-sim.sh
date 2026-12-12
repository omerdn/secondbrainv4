#!/bin/sh
# Builds the app for the iOS simulator as target/Routune.app (no Xcode project needed).
set -e
cd "$(dirname "$0")/.."
# The simulator reads entitlements from the binary, not from the signature (as Xcode does it).
IPHONEOS_DEPLOYMENT_TARGET=15.0 cargo rustc -p client-app --release --target aarch64-apple-ios-sim --bin routune -- \
  -C link-arg=-Wl,-sectcreate,__TEXT,__entitlements,"$PWD/ios/Simulator.entitlements"
app=target/Routune.app
rm -rf "$app" && mkdir -p "$app"
cp ios/Info.plist "$app/"
cp target/aarch64-apple-ios-sim/release/routune "$app/"
codesign --force --sign - "$app"
echo "$PWD/$app"
