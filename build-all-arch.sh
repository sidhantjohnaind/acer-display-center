#!/usr/bin/env bash
# Multi-Architecture & Multi-OS Master Release Builder for Acer Monitor CLI (amctl)
set -euo pipefail

cd "$(dirname "$0")"
mkdir -p dist

echo "🚀 Building [1/4] AMD64 Linux Native Binary & AppImage..."
cargo build --release --target x86_64-unknown-linux-gnu
cp -f "target/x86_64-unknown-linux-gnu/release/acer_monitor_cli" "dist/amctl-x86_64-unknown-linux-gnu"
if command -v appimagetool >/dev/null 2>&1 || [ -n "${APPIMAGETOOL:-}" ]; then
    ARCH=x86_64 bash ./build-appimage.sh "target/x86_64-unknown-linux-gnu/release/acer_monitor_cli"
    cp -f "amctl-x86_64.AppImage" "dist/amctl-x86_64.AppImage"
else
    echo "[!] Skipping AppImage: appimagetool not found in PATH."
fi

if command -v x86_64-w64-mingw32-gcc >/dev/null 2>&1; then
    echo "🚀 Building [2/4] Windows AMD64 Native EXE..."
    cargo build --release --target x86_64-pc-windows-gnu
    cp -f "target/x86_64-pc-windows-gnu/release/acer_monitor_cli.exe" "dist/amctl-x86_64-pc-windows-gnu.exe"
    if [ -f "target/x86_64-pc-windows-gnu/release/acer_display_center.exe" ]; then
        cp -f "target/x86_64-pc-windows-gnu/release/acer_display_center.exe" "dist/acer_display_center-x86_64-pc-windows-gnu.exe"
    fi
else
    echo "[!] Skipping Windows cross-build: x86_64-w64-mingw32-gcc not found."
fi

if command -v aarch64-linux-gnu-gcc >/dev/null 2>&1; then
    echo "🚀 Building [3/4] ARM64 Linux (Raspberry Pi 4/5 & ARM64 Servers)..."
    PKG_CONFIG_ALLOW_CROSS=1 \
    CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
    cargo build --release --target aarch64-unknown-linux-gnu
    cp -f "target/aarch64-unknown-linux-gnu/release/acer_monitor_cli" "dist/amctl-aarch64-unknown-linux-gnu"
fi

if command -v riscv64-linux-gnu-gcc >/dev/null 2>&1; then
    echo "🚀 Building [4/4] RISC-V 64 Linux..."
    PKG_CONFIG_ALLOW_CROSS=1 \
    CARGO_TARGET_RISCV64GC_UNKNOWN_LINUX_GNU_LINKER=riscv64-linux-gnu-gcc \
    cargo build --release --target riscv64gc-unknown-linux-gnu
    cp -f "target/riscv64gc-unknown-linux-gnu/release/acer_monitor_cli" "dist/amctl-riscv64gc-unknown-linux-gnu"
fi

echo "✅ All available multi-architecture binaries packaged in dist/:"
ls -lh dist/
