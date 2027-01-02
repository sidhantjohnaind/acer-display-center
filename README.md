# Acer Display Center & Monitor CLI Suite (`amctl`) 🖥️⚡

[![Rust](https://img.shields.io/badge/Rust-2021-orange.svg)](https://www.rust-lang.org/)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%2011%2F10%20%7C%20Linux%20%7C%20macOS-blue.svg)]()
[![Arch](https://img.shields.io/badge/Arch-x86__64%20%7C%20ARM64%20%7C%20ARMv7%20%7C%20x86%20%7C%20RISC--V%2064%20%7C%20musl-purple.svg)]()

> A high-performance, pure Rust GUI & CLI suite for controlling Acer, **AOPEN** (Acer's sub-brand — see [AOPEN Monitor Support](#-aopen-monitor-support--remarks)), and generic VESA MCCS monitors via DDC/CI on Windows 10/11 (`x86_64`, `ARM64`, `i686` with static CRT), macOS (Apple Silicon `11.0+` & Intel `10.15+` via `m1ddc` / `ddcctl`), and Linux (`x86_64`, `ARM64`, `ARMv7`, `i686` with `GLIBC 2.17+`, `RISC-V 64`, and static-pie `musl`). Includes the **Acer Display Center GUI Flyout**, **Prompted In-App Auto-Updater**, **Native System Tray Daemon**, **App Launch Auto-Mode Rules**, **Global Hotkeys Customizer**, **Sub-Millisecond IPC Engine**, and **Automated Hardware Watchers**.

<p align="center">
  <img src="assets/acer_display_center.png" alt="Acer Display Center Quick Settings UI" width="420" />
</p>

---

## ⚡ 1-Click Instant Install

### 🪟 Windows (1-Click PowerShell)
Open PowerShell and run:
```powershell
irm https://raw.githubusercontent.com/sidhantjohnaind/acer-display-center/main/install.ps1 | iex
```
*Auto-detects `AMD64`, `ARM64` (with `x86_64` fallback), and `x86` (including WOW64), installs `amctl.exe` & `acer_display_center.exe` to `%LocalAppData%\Programs\acer_monitor_cli`, adds to PATH, creates Start Menu & Desktop shortcuts, registers Windows logon auto-start, and immediately launches the background System Tray daemon.*

### 🐧 Linux & 🍎 macOS (1-Click Shell)
Open your terminal and run:
```bash
curl -sSL https://raw.githubusercontent.com/sidhantjohnaind/acer-display-center/main/install.sh | bash
```
*Auto-detects your OS and architecture (Linux `x86_64`, `ARM64`, `ARMv7`, `i686`, `RISC-V 64`, `musl` with glibc fallback; macOS Apple Silicon & Intel). Downloads over HTTPS with retries, installs atomically to `/usr/local/bin` (or `~/.local/bin`) without `Text file busy` errors, configures `i2c-dev` and the `systemd` user service (`graphical-session.target`) on Linux (avoiding duplicate XDG autostart entries), and removes `com.apple.quarantine` on macOS.*

---

## 📋 Table of Contents

- [✨ Key Features](#-key-features)
- [🖥️ Acer Display Center GUI & System Tray Daemon](#️-acer-display-center-gui--system-tray-daemon)
- [📦 Installation & Releases](#-installation--releases)
  - [1-Click Web Install](#-1-click-instant-install)
  - [Direct Binary Downloads](#-direct-binary-downloads-latest-release)
  - [Compatibility Matrix](#-compatibility--runtime-notes)
  - [Linux Manual Setup](#-linux-manual-setup-any-distro--architecture)
  - [Universal Cross-Platform Tray & Widgets](#-universal-cross-platform-system-tray--quick-settings)
- [🛠️ Usage & Command Reference](#️-usage--command-reference)
  - [Display & Audio Basics](#display--audio-basics)
  - [Hardware Presets & Acer Banked VCP Controls](#hardware-presets--acer-banked-vcp-controls)
  - [Smooth Fading & Transitions](#smooth-fading--transitions)
  - [Query, Information & Diagnostics](#query-information--diagnostics)
  - [Multi-Monitor Management](#multi-monitor-management)
  - [Automation & Background Daemons](#automation--background-daemons)
- [🖥️ AOPEN Monitor Support & Remarks](#-aopen-monitor-support--remarks)
- [⌨️ Keyboard Shortcuts & Global Hotkey Binding](#️-keyboard-shortcuts--global-hotkey-binding)
- [📄 License](#-license)

---

## ✨ Key Features

* **🎨 Acer Display Center Pro Studio UI**: Pure Rust dark studio Quick Settings flyout (<kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>M</kbd>) with top-right positioning, custom frameless window titlebars on all popups, a **5-section Left Vector Icon Rail** (`Display`, `Gaming`, `Color`, `Auto`, `Tools`, with vector power icon on `Off`), **Live Vector Monitor Hero Card**, **Control Center Pill Sliders**, **9 Complementary Color Themes** (tint-matched canvas, surfaces, borders & text), **UI Scale** (`100%` / `115%` / `125%`), and `[ 📌 Pin ]` auto-dismiss control.
* **⬆️ Prompted In-App Auto-Updater**: Header bar update button (vector icons) checks GitHub Releases, opens an in-window **confirmation modal** before installing, downloads the matching OS/architecture binary over HTTPS, validates the executable format (ELF / PE / Mach-O), atomically replaces the running binary, and offers one-click restart.
* **🎯 App Launch Auto-Mode Rules (Windows & Linux)**: Automatically switch Display Mode (plus optional **Brightness %** and **Blue Light** overrides) when selected executables or apps launch, with optional **On Exit** restore (`Keep`, `Previous`, or target mode) via a refined popup window (`app_rules.json`) featuring custom vector icons, an aligned 2×2 control grid, bordered input with clear button & Enter-to-add, async filtered **Running Apps** picker, paused-watcher warning banner, active-rule highlight, and inline toast feedback.
* **🔄 Dynamic Hardware Sync & Smart Monitor Filtering**: Automatically filters out unsupported non-DDC/CI monitors, prioritizes Acer displays, and syncs physical registers reliably.
* **🪟 Native System Tray Daemon (`amctl tray`)**:
  - Multi-resolution crisp tray icon (`16×16`–`64×64`), global hotkeys, and background app-launch watcher.
  - Cascading right-click menu with **live real-time state indicators** (`(Current: 75%)`, `● (Current)`).
  - Modern **Dark Studio Report Viewer modal** (`diag`, `energy`, `caps`, `edid`, `info`) with one-click copy.
* **⚙️ Standalone Hotkeys Customizer**: Dedicated `640×600` popup window to edit, add, or rebind system-wide shortcuts with instant JSON persistence.
* **📊 Interactive Visualizers**: Live **AimPoint Reticle Preview** (`Dot`, `Cross`, `Triangle`), live **Gamma Response Curve Graph** (`1.8`–`2.6`), and live **RGB Spectrum Balance Bar**.
* **🖥️ Full Display & Audio Control**: Adjust Brightness, Contrast, Volume, Mute, Power, and Input source (`DP`, `HDMI1`, `HDMI2`, `Auto`, `Next`).
* **🎮 Acer Hardware Banked VCPs**: Direct hardware access to Black Boost, OverDrive (`od`), AimPoint Crosshair (`aim`), Blue Light Filter (`bluelight`), Gamma, Color Temperature (`colortemp`), and Refresh Rate Counter (`refreshnum`).
* **🎛️ 8 Physical Hardware Presets**: Direct access to the monitor's 8 physical OSD modes (`action`, `standard`, `hdr`, `eco`, `racing`, `sports`, `graphics`, `user`) with EEPROM profile support.
* **✨ Unified HDR Bridge & Return Preset**: Synchronizes OS HDR with Monitor Hardware HDR in a single atomic switch on **Windows 10/11** (native CCD API + SDR White Level slider), **Linux GNOME/Ubuntu Wayland** (`org.gnome.Mutter.DisplayConfig` / `gdctl`), **KDE Plasma** (`kscreen-doctor`), and **Hyprland** (`hyprctl`), and automatically restores your chosen **HDR Return Preset** when turning HDR off.
* **🌊 Smooth Parameter Fading**: Transition brightness, contrast, or volume smoothly over custom time durations (`fade`).
* **☀️ Solar Circadian Auto-Scheduler**: Automatically shifts display brightness and color temperature between day and night based on GPS coordinates.
* **🌙 Smart Inactivity Idle Dimmer**: Dims screen after inactivity, with automatic inhibition during media playback.
* **⚡ Sub-Millisecond IPC Socket Server**: Background server daemon (`server`) listening on local IPC for instant hotkey handling (`send`).
* **🌍 Broad Multi-OS & Multi-Arch Support**: Prebuilt binaries for **Windows** (`x86_64`, `ARM64`, `i686` with static CRT), **Linux** (`x86_64`, `ARM64`, `ARMv7`, `i686` on `GLIBC 2.17+`, `RISC-V 64`, and static-pie `musl`), and **macOS** (`ARM64` `11.0+` & `Intel` `10.15+`).

---

## 🖥️ Acer Display Center GUI & System Tray Daemon

### 1. Quick Access GUI Flyout (`amctl gui`)
Press **<kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>M</kbd>** or left-click the System Tray icon to open the flyout:

<p align="center">
  <img src="assets/tab_display.png" width="32%" alt="Display Tab - Monitor Hero Card, Pill Sliders, Presets & Quick Controls" />
  <img src="assets/tab_gaming.png" width="32%" alt="Gaming Tab - OverDrive, Black Boost, AimPoint Reticle Preview & FPS HUD" />
  <img src="assets/tab_color.png" width="32%" alt="Color Tab - Color Temp, Blue Light Shield, Live Gamma Curve & RGB Balance" />
</p>
<p align="center">
  <img src="assets/tab_auto.png" width="32%" alt="Auto Tab - App Launch Auto-Mode, Hotkeys, Unified HDR & Low GPU Mode" />
  <img src="assets/tab_tools.png" width="32%" alt="Tools Tab - Complementary Themes, UI Scale, Maintenance & Reports" />
  <img src="assets/app_rules_popup.png" width="32%" alt="App Launch Auto-Mode Rules Popup Window" />
</p>

- **Left Vector Icon Rail**: Crisp custom-drawn vector icons for `Display`, `Gaming`, `Color`, `Auto`, and `Tools`, plus a bottom utility dock (`Theme`, `30 FPS / Max Hz`, `⏻ Off`).
- **Display Tab**: Live Vector Monitor Hero Card, Control Center pill sliders (Brightness, Contrast, Volume + Mute), 8 Display Presets, Input Source switcher, and Quick Eye & Motion controls (Blue Light & OverDrive).
- **Gaming & Esports**: OverDrive (`Extreme` / `Normal` / `Off`), Black Boost (0–10), AimPoint Crosshair with live reticle preview (`Dot` / `Cross` / `Triangle`), Refresh Rate (Hz / FPS) HUD, and Quick Game Presets.
- **Color & Eye Shield**: Color Temperature (`Warm` / `Normal` / `Cool` / `BlueLight` / `User`), Blue Light Filter (Level 1–4), Gamma Curve (`1.8`–`2.6`) with live response graph, Color Space profiles, and RGB Gain with live balance bar.
- **Auto Tab & Popups**: Refined App Launch Auto-Mode Rules popup (browse executable or async filtered running-apps picker, clear/Enter input, aligned 2×2 grid for On Launch, On Exit restore, Brightness & Blue Light overrides, paused-watcher banner, active-rule highlight, inline toast), Global Hotkeys Customizer popup, Unified HDR Bridge (Windows, GNOME Wayland, KDE, Hyprland), HDR Return Preset, and Low GPU Mode (30 FPS vs Native Hz).
- **Header & Tools Tab**: Header bar **Update** button (in-window confirmation prompt, download, verification, atomic install & restart), 9 Complementary Color Themes (with dual-tone swatches), UI Scale (`100%` / `115%` / `125%`), OSD Keylock, Display Sync, Diagnostics, Energy, Caps, EDID, Info, and Factory Reset.

### 2. Live System Tray Context Menu (`amctl tray`)
Right-click the notification area icon for instant access to cascading hardware controls and dynamic shortcut accelerators:

<p align="center">
  <img src="assets/tray_menu.png" width="300" alt="Acer Display Center System Tray Context Menu" />
</p>

- `🚀 Open Acer Display Center` (Dynamic accelerator key binding lookup)
- `🔄 Refresh Monitor State Now`
- `🎮 Picture Presets` (Action, Racing, Sports, Standard, ECO, Graphics, HDR Game, User)
- `☀️ Brightness` (100%, 75%, 50%, 25%, 10% Night Dim, 0%, +10%, -10%)
- `🌓 Contrast` (80% down to 20%)
- `🎯 Gaming & Esports` (AimPoint Crosshairs, Toggle FPS/Hz HUD, OverDrive Extreme/Normal/Off, Black Boost 0–10)
- `🎨 Color & Eye Shield` (Blue Light Level 1–4, Color Temp, Gamma 1.8–2.6, Color Space sRGB/DCI-P3/Rec.709/HDR)
- `🔌 Input Source` (DP, HDMI 1, HDMI 2, Auto Select, Next Input)
- `🔊 Audio` (Toggle Mute, Volume 0–100%, Volume +/-10%)
- `🛠️ Hardware Tools & Power` (Unified HDR, Standby Power Off, Power LED, Solar Scheduler, Diagnostics, Calibration Patterns)
- `⚙️ Global Hotkeys` (Master Toggle & Quick Configurator)

---

## 📦 Installation & Releases

### 🚀 Direct Binary Downloads (Latest Release)

| Platform | Architecture | Binary Package | Description |
| :--- | :--- | :--- | :--- |
| **🪟 Windows** | `x86_64` (AMD64) | [**`acer_display_center.exe`**](https://github.com/sidhantjohnaind/acer-display-center/releases/latest/download/acer_display_center.exe) \| [**`amctl.exe`**](https://github.com/sidhantjohnaind/acer-display-center/releases/latest/download/amctl.exe) | Windows 10/11 64-bit (`+crt-static`, no VC++ Redistributable needed) |
| **🪟 Windows** | `aarch64` (ARM64) | [**`acer_display_center-aarch64-pc-windows-msvc.exe`**](https://github.com/sidhantjohnaind/acer-display-center/releases/latest/download/acer_display_center-aarch64-pc-windows-msvc.exe) \| [**`amctl-aarch64-pc-windows-msvc.exe`**](https://github.com/sidhantjohnaind/acer-display-center/releases/latest/download/amctl-aarch64-pc-windows-msvc.exe) | Native Windows 11 ARM64 / Snapdragon X (`+crt-static`) |
| **🪟 Windows** | `i686` (32-bit x86) | [**`acer_display_center-i686-pc-windows-msvc.exe`**](https://github.com/sidhantjohnaind/acer-display-center/releases/latest/download/acer_display_center-i686-pc-windows-msvc.exe) \| [**`amctl-i686-pc-windows-msvc.exe`**](https://github.com/sidhantjohnaind/acer-display-center/releases/latest/download/amctl-i686-pc-windows-msvc.exe) | 32-bit Windows 10 (`+crt-static`) |
| **🐧 Linux (glibc)** | `x86_64` (amd64) | [**`amctl-linux-x86_64`**](https://github.com/sidhantjohnaind/acer-display-center/releases/latest/download/amctl-linux-x86_64) | `GLIBC 2.17+` GUI, Tray, CLI & IPC Server |
| **🐧 Linux (glibc)** | `aarch64` (ARM64) | [**`amctl-linux-arm64`**](https://github.com/sidhantjohnaind/acer-display-center/releases/latest/download/amctl-linux-arm64) | `GLIBC 2.17+` ARM64 Linux, Raspberry Pi 4/5, SBCs |
| **🐧 Linux (glibc)** | `armv7` (`armhf`) | [**`amctl-linux-armv7`**](https://github.com/sidhantjohnaind/acer-display-center/releases/latest/download/amctl-linux-armv7) | `GLIBC 2.17+` 32-bit ARM Linux & older Raspberry Pi |
| **🐧 Linux (glibc)** | `i686` (32-bit x86) | [**`amctl-linux-i686`**](https://github.com/sidhantjohnaind/acer-display-center/releases/latest/download/amctl-linux-i686) | `GLIBC 2.17+` 32-bit x86 Linux |
| **🐧 Linux (glibc)** | `riscv64gc` (RISC-V 64) | [**`amctl-linux-riscv64`**](https://github.com/sidhantjohnaind/acer-display-center/releases/latest/download/amctl-linux-riscv64) | RISC-V 64-bit Linux boards & emulators (`GLIBC 2.27+`) |
| **🐧 Linux (musl)** | `x86_64` (amd64) | [**`amctl-linux-x86_64-musl`**](https://github.com/sidhantjohnaind/acer-display-center/releases/latest/download/amctl-linux-x86_64-musl) | Static-PIE (zero libc dependency) for Alpine/Void/minimal CLI & daemon |
| **🐧 Linux (musl)** | `aarch64` (ARM64) | [**`amctl-linux-arm64-musl`**](https://github.com/sidhantjohnaind/acer-display-center/releases/latest/download/amctl-linux-arm64-musl) | Static-PIE ARM64 CLI & daemon for Alpine/minimal Linux |
| **🍎 macOS** | `aarch64` (Apple Silicon) | [**`amctl-macos-arm64`**](https://github.com/sidhantjohnaind/acer-display-center/releases/latest/download/amctl-macos-arm64) \| [**`acer_display_center-macos-arm64`**](https://github.com/sidhantjohnaind/acer-display-center/releases/latest/download/acer_display_center-macos-arm64) | macOS `11.0+` M1–M4+ Macs (uses `m1ddc`: `brew install m1ddc`) |
| **🍎 macOS** | `x86_64` (Intel) | [**`amctl-macos-x86_64`**](https://github.com/sidhantjohnaind/acer-display-center/releases/latest/download/amctl-macos-x86_64) \| [**`acer_display_center-macos-x86_64`**](https://github.com/sidhantjohnaind/acer-display-center/releases/latest/download/acer_display_center-macos-x86_64) | macOS `10.15+` Intel Macs (uses `ddcctl`: `brew install ddcctl`) |

### 🧩 Compatibility & Runtime Notes

| OS | Supported Versions | Notes |
| :--- | :--- | :--- |
| **Linux (glibc)** | CentOS/RHEL 7+, Debian 8+, Ubuntu 14.04+, Fedora, Arch, Raspberry Pi OS | Verified max `GLIBC_2.17` on `x86_64`, `aarch64`, `armv7`, and `i686`. Dynamically links only `libm`, `libpthread`, `libc`, and `libdl`; X11/Wayland/OpenGL are loaded via `dlopen`. Requires `i2c-dev` + `i2c` group for DDC/CI. |
| **Linux (musl)** | Alpine Linux, Void musl, minimal containers | `static-pie` builds cover CLI & daemon with zero shared library dependencies. Opening the GUI requires the glibc build (for runtime `dlopen`). |
| **Windows** | Windows 10 & 11 (`x86_64`, `ARM64`, `i686`) | Statically linked CRT (`+crt-static`) — no VC++ Redistributable needed. Windows 7/8/8.1 are not supported by standard Rust MSVC targets. |
| **macOS** | Apple Silicon `11.0+`, Intel `10.15+` | Ad-hoc signed (not Apple Developer ID notarized; `install.sh` clears `com.apple.quarantine`). Hardware DDC/CI requires `m1ddc` (Apple Silicon) or `ddcctl` (Intel). OS HDR toggling is not yet implemented on macOS. |

---

### 🪟 Windows 1-Click Install
Open PowerShell and run:
```powershell
irm https://raw.githubusercontent.com/sidhantjohnaind/acer-display-center/main/install.ps1 | iex
```
This performs the complete Windows setup:
1. Auto-detects `AMD64`, `ARM64` (falls back to `x86_64` if needed), or `x86` and installs `amctl.exe`, `acer_monitor_cli.exe`, & `acer_display_center.exe` into `%LocalAppData%\Programs\acer_monitor_cli`, adding it to your user `PATH`.
2. Creates **Acer Display Center** Start Menu & Desktop shortcuts with the custom app icon (`app.ico`).
3. Auto-registers and starts the **Pure Rust System Tray Daemon** (`amctl tray`) on Windows logon.

To launch or restart the System Tray Daemon manually:
```powershell
amctl tray
```

### 🐧 Linux & 🍎 macOS 1-Click Install
```bash
curl -sSL https://raw.githubusercontent.com/sidhantjohnaind/acer-display-center/main/install.sh | bash
```

### 🐧 Linux Manual Setup (Any Distro / Architecture)
Download the binary for your architecture from [Releases](https://github.com/sidhantjohnaind/acer-display-center/releases):
```bash
# Example for x86_64 (amd64):
wget https://github.com/sidhantjohnaind/acer-display-center/releases/latest/download/amctl-linux-x86_64 -O amctl
chmod +x amctl
sudo mv amctl /usr/local/bin/

# Ensure i2c-dev module is loaded for DDC/CI hardware bus communication:
sudo modprobe i2c-dev
echo "i2c-dev" | sudo tee /etc/modules-load.d/i2c-dev.conf
sudo usermod -aG i2c $USER
```

### 🗑️ Uninstallation

#### Windows (1-Click Uninstall):
Run `uninstall.bat` or execute in PowerShell:
```powershell
.\uninstall.ps1
```
*Stops background tray processes, unregisters Windows Scheduled Tasks and Startup items, and removes binary folders and PATH entries.*

#### Linux:
```bash
./uninstall.sh
```
*Stops systemd background services, deletes `/usr/local/bin/amctl` and `~/.local/bin` binaries, and removes desktop shortcuts and autostart entries.*


### ⚙️ Building from Source

#### 1. Prerequisites & Toolchain Setup

First, install the Rust compiler and toolchain if you haven't already:
```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

**Linux Prerequisites**:
Ensure `build-essential`, `pkg-config`, and the `i2c-dev` kernel module are installed:
```bash
sudo apt update && sudo apt install -y build-essential pkg-config
sudo modprobe i2c-dev
```

#### 2. Native Compilation

Clone the repository and build the optimized release binary:
```bash
git clone https://github.com/sidhantjohnaind/acer-display-center.git
cd acer-display-center
cargo build --release
```

- **Linux Output**: `target/release/acer_monitor_cli`
- **Windows Output**: `target/release/acer_monitor_cli.exe`

#### 3. Cross-Compiling for Other Architectures

You can cross-compile `acer_monitor_cli` for Linux ARM64 (Raspberry Pi), Linux RISC-V 64, and Windows on ARM:

```bash
# 🐧 Linux ARM64 / Raspberry Pi (aarch64)
sudo apt install -y gcc-aarch64-linux-gnu
rustup target add aarch64-unknown-linux-gnu
CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
cargo build --release --target aarch64-unknown-linux-gnu
# Binary: target/aarch64-unknown-linux-gnu/release/acer_monitor_cli

# 🧪 Linux RISC-V 64 (riscv64gc)
sudo apt install -y gcc-riscv64-linux-gnu
rustup target add riscv64gc-unknown-linux-gnu
CARGO_TARGET_RISCV64GC_UNKNOWN_LINUX_GNU_LINKER=riscv64-linux-gnu-gcc \
cargo build --release --target riscv64gc-unknown-linux-gnu
# Binary: target/riscv64gc-unknown-linux-gnu/release/acer_monitor_cli

# 🪟 Windows x86_64 (from Linux)
sudo apt install -y mingw-w64
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
# Binary: target/x86_64-pc-windows-gnu/release/acer_monitor_cli.exe

# 💻 Windows on ARM / Snapdragon X Elite (ARM64)
rustup target add aarch64-pc-windows-msvc
cargo build --release --target aarch64-pc-windows-msvc
# Binary: target/aarch64-pc-windows-msvc/release/acer_monitor_cli.exe
```

---

## 🧩 Universal Cross-Platform System Tray & Quick Settings

`amctl` includes a universal, pure Rust System Tray and Quick Settings GUI that works seamlessly across **Windows**, **Linux** (KDE, GNOME, XFCE, Cinnamon, Sway, Hyprland, Waybar), and other desktop environments:

1. **Universal StatusNotifierItem / System Tray (`amctl tray`)**:
   - Native notification area icon across Windows & Linux with live cascading menus for Brightness, Presets, Inputs, HDR toggle, and Quick Settings.
   - Zero external runtime library dependencies (100% pure Rust DBus / Win32).

2. **Frame Studio Quick Settings GUI (`amctl gui`)**:
   - Sleek dark mode hardware control center with 9 accent color themes, hardware OSD keylock, live sensor graphs, and calibration test patterns.

3. **Rofi / Dmenu Quick Launcher Widget** (`rofi-acer.sh`):
   - Fast keyboard-driven menu for i3, Sway, Hyprland, XFCE, and Openbox window managers.
   - Launch anytime with `./rofi-acer.sh`.

4. **Waybar Status Bar Widget** (`waybar/`):
   - Custom widget configuration (`config.jsonc`) and glassmorphic CSS (`style.css`) for Hyprland/Sway bars.



---

## 🛠️ Usage & Command Reference

You can use `amctl`, `amc`, or `acer_monitor_cli` interchangeably.

### Display & Audio Basics

```bash
amctl brightness 80            # Set brightness to 80%
amctl brightness +10 --osd     # Increase brightness by 10% with visual OSD banner
amctl contrast 75              # Set contrast to 75%
amctl volume 50                # Set volume to 50%
amctl volume -5 --osd          # Decrease volume by 5% with OSD banner
amctl mute toggle --osd        # Toggle mute/unmute with OSD banner
amctl input next               # Cycle to the next input channel
amctl input dp                 # Switch directly to DisplayPort (dp, hdmi1, hdmi2, auto)
amctl power off                # Turn off monitor display power (on | off)
```

### Hardware Presets & Acer Banked VCP Controls

```bash
amctl preset hdr               # Apply hardware HDR mode (user, standard, eco, graphics, action, racing, sports, hdr, reading, movie)
amctl blackboost 5             # Adjust Black Boost level (0-10)
amctl bluelight 70             # Set Blue Light filter (0, 50, 60, 70, 80)
amctl colortemp warm           # Set color temperature (warm, normal, cool, bluelight, user)
amctl gamma 22                 # Set gamma level (18, 20, 22, 24, 26)
amctl od 2                     # Set OverDrive level (0=Off, 1=Normal, 2=Extreme)
amctl aim 1                    # Set AimPoint crosshair overlay type (0=Off, 1-3=Crosshair style)
amctl refreshnum on            # Enable hardware refresh rate counter OSD (on | off)
amctl indicator off            # Turn off front power LED indicator (on | off)
amctl keylock on               # Lock front panel OSD buttons (on | off)
amctl unlock                   # Emergency unlock OSD buttons and power button
amctl reset                    # Factory reset monitor settings
```

### 🎨 Hardware RGB Gain & Color Calibration

Directly inspect and control the physical Red (`0x16`), Green (`0x18`), and Blue (`0x1A`) hardware gain registers:

```bash
amctl gain                     # Read current Red, Green, and Blue gain levels
amctl gain red 75              # Set Red gain to 75%
amctl gain green 50            # Set Green gain to 50%
amctl gain blue 50             # Set Blue gain to 50%
amctl gain 50 50 50            # Set R G B levels in a single atomic command
amctl gain reset               # Reset hardware RGB Gain back to neutral (50 / 50 / 50)
amctl bias red 50              # Set Red Bias (Black Level) (0x6C)
```

### 🕵️ Interactive VCP Register Change Recorder

Discover and map unknown hardware features on **any monitor** by comparing snapshots before and after changing physical OSD settings:

```bash
amctl record                   # Take baseline snapshot, change OSD on monitor, press Enter to diff
```

### Smooth Fading & Transitions

Fades brightness, contrast, or volume smoothly from a starting value to an ending value over a specified duration in milliseconds (default: 1000ms):

```bash
amctl fade brightness 10 90 2000    # Fade brightness from 10% to 90% over 2 seconds
amctl fade volume 80 10 1500        # Fade volume from 80% down to 10% over 1.5 seconds
```

### Query, Information & Diagnostics

```bash
amctl list                     # List connected DDC/CI monitors
amctl list --json              # Output monitor list in JSON format
amctl info                     # Print detailed capabilities and current VCP values
amctl info --json              # Output detailed monitor info as JSON
amctl caps                     # Display raw MCCS capability string report
amctl scan                     # Probe common VCP feature codes
amctl scan --json              # Output probe scan results as JSON
amctl watch-vcp                # Watch and detect real-time VCP code value changes (for any Acer or generic/non-Acer monitor)
amctl watch-vcp 0x10 0x12 0x60 # Watch specific VCP codes in real-time
amctl watch-vcp --all          # Probe and monitor all 256 VCP codes (0x00-0xFF)
amctl watch-vcp --json         # Stream real-time VCP change events in JSON
amctl edid                     # Display hardware EDID panel readout
amctl diag                     # Generate a full system diagnostic report
amctl energy                   # Estimate current wattage draw and annual energy cost
amctl test-pattern gradient    # Render diagnostic test pattern (red, green, blue, white, black, grid, gradient)
amctl get 0x10                 # Read raw VCP code (e.g. 0x10 = Brightness)
amctl get-bluelight            # Get current Blue Light level
amctl get-gamma                # Get current Gamma level
amctl get-colortemp            # Get current Color Temp
amctl get-od                   # Get current OverDrive level
amctl get-blackboost           # Get current Black Boost level
```

### Multi-Monitor Management

Pass a monitor specifier at the end of any command to target specific displays:
- **By Index**: `0`, `1`, etc.
- **By Model Substring**: `VG271U`, `Nitro`, etc.
- **All Monitors**: `all`

```bash
amctl brightness 100 0         # Set brightness of monitor 0 to 100%
amctl preset eco VG271U        # Apply ECO preset to monitor matching 'VG271U'
amctl brightness 50 all        # Set brightness to 50% across ALL monitors
amctl sync                     # Sync secondary monitors' brightness & contrast to master monitor
amctl balance --offset -15     # Balance secondary monitors with relative offset to master display
```

### Automation & Background Daemons

```bash
# Solar circadian schedule based on latitude/longitude coordinates
amctl solar-schedule --lat 28.61 --lon 77.20 --day-b 90 --night-b 15 --night-ct warm

# Smart Idle Dimmer (dims display after 5 mins idle, pauses dimming when watching video via MPRIS)
amctl idle-dimmer --idle-secs 300 --dim-to 10

# Auto-Profile Switcher (applies profile JSON when process is active)
amctl auto-profile --rule "hl2.exe:gaming.json"

# Hotplug Monitor Watcher (detects display connection changes)
amctl watch-monitors

# System Tray Application (runs in notification area next to clock)
amctl tray

# Install/enable systemd user background service on Linux
amctl install-service

# IPC Server Daemon (runs IPC socket server for sub-millisecond hotkey commands)
amctl server
amctl send brightness +10      # Send command to active server daemon
```

### Profile Management

Save monitor settings to JSON configuration files and restore them at any time:

```bash
amctl profile save workspace.json    # Save current monitor settings to JSON
amctl profile load workspace.json    # Restore settings from JSON file
```

### Shell & Status Bar Integration

```bash
# Output Waybar configuration block
amctl waybar-config

# Generate shell completion script
amctl completions bash > /etc/bash_completion.d/amctl
amctl completions zsh > ~/.zsh/completion/_amctl
amctl completions fish > ~/.config/fish/completions/amctl.fish
```

---

## ⚡ Advanced: Raw Banked VCP Control

Acer (and Acer-owned **AOPEN**) hardware utilizes custom banked register mapping over VCP codes `0xE0`, `0xE7`, and `0xE9`. Advanced users can directly read or write banked registers:

```bash
# Write selector register and set bank value
amctl rawbank e0 0x04 2        # Write OverDrive selector (0x04) = 2 (Extreme)

# Read banked register selector value
amctl getbank e7 0x00          # Read Blue Light selector (0x00)
```

> **Privacy warning:** On some Acer/AOPEN firmware, `0xE0` selector `3` (read via `0xE1`) returns characters resembling part of the monitor's serial number. Redact `0xE0=3` and EDID serial fields before posting register dumps or diagnostics publicly.

---

## 🖥️ AOPEN Monitor Support & Remarks

**AOPEN** is a subsidiary/sub-brand owned by Acer, and many AOPEN monitors share the same underlying Acer/Novatek scaler firmware and banked DDC/CI registers (`0xE0`/`0xE1` and `0xE7`/`0xE8`).

### Verified Model: AOPEN 27HC5U S3 (`AOP0D8F`, Novatek scaler)
Reported via `ddcutil` over HDMI on Linux in issue [#1](https://github.com/sidhantjohnaind/acer-display-center/issues/1) (full notes: [iwtga/aopen-27hc5u](https://github.com/iwtga/aopen-27hc5u)). Note that these codes were confirmed directly with `ddcutil`; `amctl` itself has not yet been tested end-to-end on this model.

| Select | Setting | Reported Max | Result |
| :--- | :--- | :---: | :--- |
| `0xE0=0` | Key lock (`keylock`) | `1` | `0–1` written and read back |
| `0xE0=4` | OverDrive (`od`) | `2` | `0–2` written and read back |
| `0xE0=5` | Refresh rate number (`refreshnum`) | `1` | `0–1` written and read back |
| `0xE0=6` | AimPoint (`aim`) | `1` | Reads `0`; writing `1` is ignored |
| `0xE7=0` | Blue light (`bluelight`) | `4` | `0–4` written and read back |
| `0xE7=1` | Gamma (`gamma`) | `4` | `0–4` written and read back |
| `0xE7=2` | Color temperature (`colortemp`) | `4` | `0–4` written and read back |
| `0xE9=0` | Color space (`colorspace`) | — | Selector not accepted |

### Important Remarks & Caveats
- **AimPoint (`0xE0=6` / `0xE1`)**: Reported max is `1` and writing `1` is silently ignored on the 27HC5U S3. `amctl aim` and `amctl aim next` now respect the reported `max` (erroring when `max == 0`) and read back the register after writing so ignored writes report an error instead of `OK`. The GUI also probes AimPoint and re-syncs if a write is rejected.
- **Blue Light changes Brightness (`0xE7=0` → `0x10`)**: Setting Blue Light to `0` moved brightness to `80` rather than restoring the previous value. `amctl bluelight` now detects and reports when firmware shifts brightness (without blindly reverting it), App Launch Auto-Mode Rules apply Blue Light **before** explicit brightness overrides, and the GUI re-syncs brightness automatically.
- **Color Space (`0xE9=0`)**: Not accepted on the 27HC5U S3; other AOPEN/Acer models may differ.
- **Privacy (`0xE0=3` / `0xE1`)**: Selector `0xE0=3` is advertised and returns characters resembling part of the serial number — redact `0xE0=3` (and EDID serial) before sharing dumps publicly. `amctl getbank e0 3` prints a reminder automatically.

---

## ⌨️ Keyboard Shortcuts & Global Hotkey Binding

You can bind `amctl` commands to global hotkeys on Linux and Windows for instant display control:

### ⚡ Ultra-Fast Sub-Millisecond Hotkeys (via IPC Daemon)

Run the background IPC server (`amctl server` or `systemctl --user enable --now acer-monitor`) and bind hotkeys to `amctl send`:
- `amctl send brightness +10` (Bypasses DDC query overhead for sub-millisecond execution)
- `amctl send brightness -10`

### 🐧 Linux (Hyprland / Sway / i3 / WM)

Add to `hyprland.conf`:
```ini
# Brightness Hotkeys
bind = Super+Alt, Up, exec, amctl brightness +10 --osd
bind = Super+Alt, Down, exec, amctl brightness -10 --osd

# Preset & Rofi Quick Menu
bind = Super+Alt, H, exec, amctl preset hdr
bind = Super+Alt, E, exec, amctl preset eco
bind = Super+Alt, Space, exec, ./rofi-acer.sh
```

Add to `sway/config` or `i3/config`:
```ini
bindsym Mod4+Mod1+Up exec amctl brightness +10 --osd
bindsym Mod4+Mod1+Down exec amctl brightness -10 --osd
bindsym Mod4+Mod1+space exec ./rofi-acer.sh
```

### 🐧 Linux (GNOME / Ubuntu / KDE Plasma)

Open **Settings -> Keyboard -> Keyboard Shortcuts -> Custom Shortcuts**:
- **Name**: `Acer Brightness Up` | **Command**: `amctl brightness +10 --osd` | **Shortcut**: `Super+Alt+Up`
- **Name**: `Acer Brightness Down` | **Command**: `amctl brightness -10 --osd` | **Shortcut**: `Super+Alt+Down`
- **Name**: `Acer HDR Mode` | **Command**: `amctl preset hdr` | **Shortcut**: `Super+Alt+H`

### 🪟 Windows (AutoHotkey Script)

Use the included [`amctl.ahk`](amctl.ahk) AutoHotkey script:
```autohotkey
#!Up::Run, acer_monitor_cli.exe brightness +10 --osd, , Hide
#!Down::Run, acer_monitor_cli.exe brightness -10 --osd, , Hide
#!h::Run, acer_monitor_cli.exe preset hdr, , Hide
#!e::Run, acer_monitor_cli.exe preset eco, , Hide
```

---

## 🗑️ Uninstallation

To completely remove `amctl`, background daemons, desktop entries, and GNOME extensions:

### Linux / macOS
```bash
./uninstall.sh
```

### Windows (PowerShell)
```powershell
.\uninstall.ps1
```

---

## 📄 License

Licensed under the [MIT License](LICENSE).



