#!/usr/bin/env bash
# Script to build standalone Linux .AppImage package for Acer Monitor CLI (amctl)
set -euo pipefail

cd "$(dirname "$0")"

ARCH="${ARCH:-$(uname -m)}"
BIN_SRC="${1:-}"

if [ -z "$BIN_SRC" ]; then
    echo "📦 Building release binary..."
    cargo build --release
    BIN_SRC="target/release/acer_monitor_cli"
fi

if [ ! -f "$BIN_SRC" ]; then
    echo "Error: Binary not found at '$BIN_SRC'." >&2
    exit 1
fi

APPDIR=$(mktemp -d "${TMPDIR:-/tmp}/amctl-appdir.XXXXXX")
trap 'rm -rf "$APPDIR"' EXIT

mkdir -p "$APPDIR/usr/bin"
mkdir -p "$APPDIR/usr/share/icons/hicolor/128x128/apps"

echo "📂 Structuring AppDir..."
install -m 755 "$BIN_SRC" "$APPDIR/usr/bin/amctl"

cat <<EOF > "$APPDIR/amctl.desktop"
[Desktop Entry]
Name=Acer Display Center
Comment=Acer Monitor Quick Settings, Tray & CLI Suite
Exec=amctl
Icon=amctl
Terminal=false
Type=Application
Categories=Settings;HardwareSettings;Utility;
EOF

cat <<'EOF' > "$APPDIR/AppRun"
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
export PATH="${HERE}/usr/bin:${PATH}"
export LD_LIBRARY_PATH="${HERE}/usr/lib${LD_LIBRARY_PATH:+:${LD_LIBRARY_PATH}}"
exec "${HERE}/usr/bin/amctl" "$@"
EOF
chmod +x "$APPDIR/AppRun"

if [ -f "assets/acer_display_center.png" ]; then
    cp "assets/acer_display_center.png" "$APPDIR/amctl.png"
    cp "assets/acer_display_center.png" "$APPDIR/usr/share/icons/hicolor/128x128/apps/amctl.png"
else
    curl -sSL --fail --proto '=https' --tlsv1.2 \
        "https://raw.githubusercontent.com/sidhantjohnaind/acer-display-center/main/assets/acer_display_center.png" \
        -o "$APPDIR/amctl.png"
    cp "$APPDIR/amctl.png" "$APPDIR/usr/share/icons/hicolor/128x128/apps/amctl.png"
fi
ln -sf "amctl.png" "$APPDIR/.DirIcon"

TOOL="${APPIMAGETOOL:-}"
if [ -z "$TOOL" ] && command -v appimagetool >/dev/null 2>&1; then
    TOOL=$(command -v appimagetool)
fi
if [ -z "$TOOL" ]; then
    echo "Error: 'appimagetool' not found in PATH (set APPIMAGETOOL=/path/to/appimagetool)." >&2
    exit 1
fi

OUT_FILE="amctl-${ARCH}.AppImage"
echo "⚡ Generating ${OUT_FILE}..."
ARCH="$ARCH" "$TOOL" "$APPDIR" "$OUT_FILE"

echo "✅ AppImage created successfully: ${OUT_FILE}"
