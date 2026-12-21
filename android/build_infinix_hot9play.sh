#!/usr/bin/env bash
set -euo pipefail

# Build native ARM64 library for Infinix Hot 9 Play (Helio A22/A25, API 28+).
# Requires: rustup target aarch64-linux-android, Android NDK r26+, cargo-ndk.
ABI="arm64-v8a"
PLATFORM="28"

echo "==> Checking target aarch64-linux-android"
rustup target add aarch64-linux-android

echo "==> Building release library for Infinix Hot 9 Play (${ABI}, API ${PLATFORM})"
cargo ndk -t "${ABI}" -p "${PLATFORM}" -o ./target/android-jniLibs build --release --lib

echo "==> Output:"
ls -lh "./target/android-jniLibs/${ABI}/"
