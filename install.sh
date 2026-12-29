#!/usr/bin/env bash
set -euo pipefail

TMP_BIN=""
STAGED_BIN=""
USE_SUDO=""
cleanup() {
    [ -n "$TMP_BIN" ] && rm -f "$TMP_BIN"
    if [ -n "$STAGED_BIN" ]; then
        if [ -n "$USE_SUDO" ]; then
            sudo -n rm -f "$STAGED_BIN" 2>/dev/null || true
        else
            rm -f "$STAGED_BIN" 2>/dev/null || true
        fi
    fi
}
trap cleanup EXIT

if [ "$(id -u)" -eq 0 ] && [ -n "${SUDO_USER:-}" ]; then
    echo "[!] Please run install.sh as your regular user (not via sudo)." >&2
    echo "    The script calls sudo only when writing to /usr/local/bin." >&2
    exit 1
fi

echo "================================================================"
echo "   🚀 Installing Acer Display Center & Monitor CLI Suite (amctl)"
echo "================================================================"

OS=$(uname -s)
ARCH=$(uname -m)
TRIPLE=""
ALT_TRIPLE=""
IS_MUSL=0
if [ "$OS" = "Linux" ]; then
    if (ldd --version 2>&1 || true) | grep -qi musl || ls /lib/ld-musl-*.so.1 >/dev/null 2>&1; then
        IS_MUSL=1
    fi
    case "$ARCH" in
        x86_64|amd64)
            if [ "$IS_MUSL" -eq 1 ]; then
                TRIPLE="x86_64-unknown-linux-musl"
                ALT_TRIPLE="x86_64-unknown-linux-gnu"
            else
                TRIPLE="x86_64-unknown-linux-gnu"
            fi
            ;;
        aarch64|arm64)
            if [ "$IS_MUSL" -eq 1 ]; then
                TRIPLE="aarch64-unknown-linux-musl"
                ALT_TRIPLE="aarch64-unknown-linux-gnu"
            else
                TRIPLE="aarch64-unknown-linux-gnu"
            fi
            ;;
        armv7l|armv7|armhf)
            TRIPLE="armv7-unknown-linux-gnueabihf"
            ;;
        i686|i586|i486|i386)
            TRIPLE="i686-unknown-linux-gnu"
            ;;
        riscv64)
            TRIPLE="riscv64gc-unknown-linux-gnu"
            ;;
    esac
elif [ "$OS" = "Darwin" ]; then
    case "$ARCH" in
        arm64|aarch64)
            TRIPLE="aarch64-apple-darwin"
            ;;
        x86_64)
            TRIPLE="x86_64-apple-darwin"
            ;;
    esac
fi

# 1. Locate local release binary matching host architecture or download from GitHub release
BIN_PATH=""
if [ -f "target/release/acer_monitor_cli" ]; then
    BIN_PATH="target/release/acer_monitor_cli"
elif [ -n "$TRIPLE" ] && [ -f "target/$TRIPLE/release/acer_monitor_cli" ]; then
    BIN_PATH="target/$TRIPLE/release/acer_monitor_cli"
fi

if [ -z "$BIN_PATH" ]; then
    TMP_BIN=$(mktemp "${TMPDIR:-/tmp}/amctl.XXXXXX")
    for CANDIDATE in "$TRIPLE" "$ALT_TRIPLE"; do
        [ -z "$CANDIDATE" ] && continue
        DOWNLOAD_URL="https://github.com/sidhantjohnaind/acer-display-center/releases/latest/download/amctl-$CANDIDATE"
        echo "[*] Downloading latest standalone binary ($CANDIDATE)..."
        if curl -sSL --show-error --fail --proto '=https' --proto-redir '=https' --tlsv1.2 --retry 3 --retry-delay 2 "$DOWNLOAD_URL" -o "$TMP_BIN"; then
            chmod +x "$TMP_BIN"
            BIN_PATH="$TMP_BIN"
            echo "[+] Downloaded binary successfully."
            break
        fi
    done

    if [ -z "$BIN_PATH" ]; then
        if [ -f "Cargo.toml" ]; then
            echo "[*] Compiling binary locally with Cargo..."
            cargo build --release
            BIN_PATH="target/release/acer_monitor_cli"
        else
            echo "[!] Error: No pre-built binary available/downloaded for '$OS/$ARCH'." >&2
            echo "[!] No local Cargo.toml found in $(pwd) to build from source." >&2
            exit 1
        fi
    fi
fi

# 2. Install binary atomically to /usr/local/bin or ~/.local/bin
# Staging in TARGET_DIR + mv replaces symlinks without following them
# and avoids "Text file busy" when the existing binary is running.
TARGET_DIR="/usr/local/bin"
if [ -d "$TARGET_DIR" ] && [ -w "$TARGET_DIR" ]; then
    USE_SUDO=""
elif command -v sudo >/dev/null 2>&1 && (sudo -n true 2>/dev/null || sudo -v 2>/dev/null); then
    USE_SUDO="sudo"
    $USE_SUDO mkdir -p "$TARGET_DIR"
else
    USE_SUDO=""
    TARGET_DIR="$HOME/.local/bin"
    mkdir -p "$TARGET_DIR"
fi

STAGED_BIN=$($USE_SUDO mktemp "$TARGET_DIR/.acer_monitor_cli.XXXXXX")
$USE_SUDO install -m 755 "$BIN_PATH" "$STAGED_BIN"
if [ "$OS" = "Linux" ]; then
    $USE_SUDO mv -fT "$STAGED_BIN" "$TARGET_DIR/acer_monitor_cli"
else
    $USE_SUDO mv -f "$STAGED_BIN" "$TARGET_DIR/acer_monitor_cli"
fi
STAGED_BIN=""
$USE_SUDO ln -sfn "$TARGET_DIR/acer_monitor_cli" "$TARGET_DIR/amctl"
$USE_SUDO ln -sfn "$TARGET_DIR/acer_monitor_cli" "$TARGET_DIR/amc"
INSTALLED_AMCTL="$TARGET_DIR/amctl"
echo "[+] Installed binary to $INSTALLED_AMCTL"

if [ "$OS" = "Darwin" ]; then
    $USE_SUDO xattr -d com.apple.quarantine "$TARGET_DIR/acer_monitor_cli" 2>/dev/null || true
    if [ "$ARCH" = "arm64" ] && ! command -v m1ddc >/dev/null 2>&1; then
        echo "[!] Note: For hardware DDC/CI monitor control on Apple Silicon, install m1ddc (e.g. 'brew install m1ddc')."
    elif [ "$ARCH" = "x86_64" ] && ! command -v ddcctl >/dev/null 2>&1; then
        echo "[!] Note: For hardware DDC/CI monitor control on Intel macOS, install ddcctl (e.g. 'brew install ddcctl')."
    fi
    echo ""
    echo "================================================================"
    echo "   ✅ macOS Installation Successful!"
    echo "   • Run 'amctl --help' for CLI commands"
    echo "   • Run 'amctl gui' to open Acer Display Center"
    echo "   • Run 'amctl info' to inspect connected monitor hardware"
    echo "================================================================"
    exit 0
fi

# 3. Ensure i2c-dev module is loaded and user is in i2c group
TARGET_USER="${USER:-$(id -un)}"
if [ -n "$USE_SUDO" ] || [ "$(id -u)" -eq 0 ]; then
    if ! grep -q "^i2c_dev " /proc/modules 2>/dev/null; then
        $USE_SUDO modprobe i2c-dev || true
        if ! grep -qxF "i2c-dev" /etc/modules-load.d/i2c-dev.conf 2>/dev/null; then
            echo "i2c-dev" | $USE_SUDO tee -a /etc/modules-load.d/i2c-dev.conf >/dev/null 2>&1 || true
        fi
    fi
    if getent group i2c >/dev/null 2>&1 && ! id -nG "$TARGET_USER" 2>/dev/null | grep -qw i2c; then
        $USE_SUDO usermod -aG i2c "$TARGET_USER" 2>/dev/null || true
        echo "[!] Added '$TARGET_USER' to group 'i2c'. Log out and back in for group changes to apply."
    fi
fi

# 4. Configure Linux Systemd User Startup Service (preferred over XDG autostart when available)
SYSTEMD_ENABLED=0
if command -v systemctl >/dev/null 2>&1; then
    XDG_CFG="${XDG_CONFIG_HOME:-$HOME/.config}"
    case "$XDG_CFG" in /*) ;; *) XDG_CFG="$HOME/.config" ;; esac
    SYSTEMD_USER_DIR="$XDG_CFG/systemd/user"
    mkdir -p "$SYSTEMD_USER_DIR"
    cat << EOF > "$SYSTEMD_USER_DIR/acer-display-center.service"
[Unit]
Description=Acer Display Center IPC & Background Daemon
After=graphical-session.target

[Service]
Type=simple
ExecStart="$INSTALLED_AMCTL" tray
Restart=on-failure
RestartSec=3

[Install]
WantedBy=graphical-session.target
EOF
    if systemctl --user daemon-reload 2>/dev/null; then
        systemctl --user reenable acer-display-center.service || true
        systemctl --user restart acer-display-center.service || true
        SYSTEMD_ENABLED=1
        echo "[+] Configured and restarted systemd user service (acer-display-center.service)"
    fi
fi

# 5. Configure XDG Autostart Desktop Entry only for non-systemd desktop sessions
XDG_CFG="${XDG_CONFIG_HOME:-$HOME/.config}"
case "$XDG_CFG" in /*) ;; *) XDG_CFG="$HOME/.config" ;; esac
AUTOSTART_DIR="$XDG_CFG/autostart"
if [ "$SYSTEMD_ENABLED" -eq 0 ]; then
    mkdir -p "$AUTOSTART_DIR"
    cat << EOF > "$AUTOSTART_DIR/acer-display-center.desktop"
[Desktop Entry]
Type=Application
Name=Acer Display Center Tray Daemon
Comment=Acer Monitor Control Background Tray & Quick Settings
Exec="$INSTALLED_AMCTL" tray
Icon=display
Terminal=false
Categories=Utility;Settings;
X-GNOME-Autostart-enabled=true
EOF
    echo "[+] Created XDG autostart entry ($AUTOSTART_DIR/acer-display-center.desktop)"
else
    rm -f "$AUTOSTART_DIR/acer-display-center.desktop"
fi

# 6. Install Desktop App Launchers (GUI and Tray)
XDG_DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
case "$XDG_DATA" in /*) ;; *) XDG_DATA="$HOME/.local/share" ;; esac
APP_DIR="$XDG_DATA/applications"
mkdir -p "$APP_DIR"
cat << EOF > "$APP_DIR/acer-display-center.desktop"
[Desktop Entry]
Type=Application
Name=Acer Display Center
Comment=Acer Monitor Quick Settings & System Tray
Exec="$INSTALLED_AMCTL" gui
Icon=display
Terminal=false
Categories=Utility;Settings;HardwareSettings;
EOF

cat << EOF > "$APP_DIR/acer-display-center-tray.desktop"
[Desktop Entry]
Type=Application
Name=Acer Display Center (Tray Only)
Comment=Acer Monitor Background System Tray Daemon
Exec="$INSTALLED_AMCTL" tray
Icon=display
Terminal=false
Categories=Utility;Settings;
EOF
echo "[+] Created Application Launchers (GUI & Tray) in $APP_DIR"

echo ""
echo "================================================================"
echo "   ✅ Linux Installation Successful!"
echo "   • Background IPC Daemon is active and starts on login"
echo "   • Run 'amctl --help' for CLI commands"
echo "   • Run 'amctl info' to inspect connected monitor hardware"
echo "================================================================"
