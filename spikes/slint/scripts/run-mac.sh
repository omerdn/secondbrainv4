#!/bin/sh
# Runs the desktop build signed in with the local test account. Optional: SLINT_BACKEND=winit-skia|winit-femtovg|winit-software
cd "$(dirname "$0")/.." || exit 1
read -r email password < .local
SPIKE_LOGIN="${SPIKE_SERVER:-http://127.0.0.1:8080}|$email|$password" exec ./target/release/slint-spike
