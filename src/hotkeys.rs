use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HotkeyBinding {
    pub name: String,
    pub description: String,
    pub mod_ctrl: bool,
    pub mod_alt: bool,
    pub mod_shift: bool,
    pub mod_win: bool,
    pub key: String,
    pub command: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShortcutActionTemplate {
    pub label: &'static str,
    pub description: &'static str,
    pub command: &'static [&'static str],
    pub default_key: &'static str,
}

pub const ACTION_TEMPLATES: &[ShortcutActionTemplate] = &[
    ShortcutActionTemplate { label: "Open Display Center Flyout", description: "Opens the Acer Quick Access flyout GUI", command: &["gui"], default_key: "M" },
    ShortcutActionTemplate { label: "Toggle Unified HDR", description: "Coordinates Windows 11 HDR & Monitor Hardware HDR", command: &["hdr", "both", "toggle"], default_key: "H" },
    ShortcutActionTemplate { label: "Brightness +10%", description: "Increases screen brightness with on-screen OSD", command: &["brightness", "+10", "--osd"], default_key: "UP" },
    ShortcutActionTemplate { label: "Brightness -10%", description: "Decreases screen brightness with on-screen OSD", command: &["brightness", "-10", "--osd"], default_key: "DOWN" },
    ShortcutActionTemplate { label: "ECO Mode Preset", description: "Switches monitor to low-power ECO profile", command: &["preset", "eco"], default_key: "E" },
    ShortcutActionTemplate { label: "Action Gaming Preset", description: "Switches monitor to high-performance Action mode (100% Brightness)", command: &["preset", "action"], default_key: "A" },
    ShortcutActionTemplate { label: "Racing Mode Preset", description: "Switches monitor to ultra-low latency Racing mode", command: &["preset", "racing"], default_key: "R" },
    ShortcutActionTemplate { label: "Sports Mode Preset", description: "Switches monitor to Sports mode", command: &["preset", "sports"], default_key: "S" },
    ShortcutActionTemplate { label: "Standard Preset", description: "Switches monitor to Standard mode", command: &["preset", "standard"], default_key: "N" },
    ShortcutActionTemplate { label: "Graphics Preset", description: "Switches monitor to Graphics mode", command: &["preset", "graphics"], default_key: "G" },
    ShortcutActionTemplate { label: "User Custom Preset", description: "Switches monitor to User custom mode", command: &["preset", "user"], default_key: "U" },
    ShortcutActionTemplate { label: "Dim Screen (10%)", description: "Instantly dims screen to 10% brightness", command: &["brightness", "10", "--osd"], default_key: "D" },
    ShortcutActionTemplate { label: "Max Brightness (100%)", description: "Instantly sets screen to maximum 100% brightness", command: &["brightness", "100", "--osd"], default_key: "B" },
    ShortcutActionTemplate { label: "Volume +10%", description: "Increases monitor speaker volume", command: &["volume", "+10", "--osd"], default_key: "RIGHT" },
    ShortcutActionTemplate { label: "Volume -10%", description: "Decreases monitor speaker volume", command: &["volume", "-10", "--osd"], default_key: "LEFT" },
    ShortcutActionTemplate { label: "Toggle Audio Mute", description: "Mutes or unmutes monitor audio", command: &["mute", "toggle", "--osd"], default_key: "X" },
    ShortcutActionTemplate { label: "AimPoint Crosshair Cycle", description: "Cycles hardware AimPoint crosshair mode", command: &["aim", "next"], default_key: "P" },
    ShortcutActionTemplate { label: "FPS / Hz HUD Counter Toggle", description: "Toggles on-screen refresh rate counter", command: &["refreshnum", "toggle"], default_key: "F" },
    ShortcutActionTemplate { label: "Switch Input to DisplayPort", description: "Switches video input to DP", command: &["input", "dp"], default_key: "1" },
    ShortcutActionTemplate { label: "Switch Input to HDMI 1", description: "Switches video input to HDMI 1", command: &["input", "hdmi1"], default_key: "2" },
    ShortcutActionTemplate { label: "Switch Input to HDMI 2", description: "Switches video input to HDMI 2", command: &["input", "hdmi2"], default_key: "3" },
    ShortcutActionTemplate { label: "Turn Display Off", description: "Sends DDC/CI power off command to monitor", command: &["power", "off"], default_key: "O" },
    ShortcutActionTemplate { label: "Lock Physical OSD Keys", description: "Locks physical monitor buttons to prevent tampering", command: &["keylock", "on"], default_key: "L" },
    ShortcutActionTemplate { label: "Unlock Physical OSD Keys", description: "Unlocks physical monitor buttons", command: &["unlock"], default_key: "K" },
    ShortcutActionTemplate { label: "Sync All Displays", description: "Synchronizes settings across multiple monitors", command: &["sync"], default_key: "Y" },
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HotkeyConfig {
    pub enabled: bool,
    pub bindings: Vec<HotkeyBinding>,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            bindings: vec![
                HotkeyBinding {
                    name: "Open Flyout GUI".into(),
                    description: "Toggles the Acer Display Center Quick Access UI".into(),
                    mod_ctrl: true,
                    mod_alt: true,
                    mod_shift: false,
                    mod_win: false,
                    key: "M".into(),
                    command: vec!["gui".into()],
                },
                HotkeyBinding {
                    name: "Toggle Unified HDR".into(),
                    description: "Coordinates Windows 11 HDR & Monitor Hardware HDR".into(),
                    mod_ctrl: true,
                    mod_alt: true,
                    mod_shift: false,
                    mod_win: false,
                    key: "H".into(),
                    command: vec!["hdr".into(), "both".into(), "toggle".into()],
                },
                HotkeyBinding {
                    name: "Brightness +10%".into(),
                    description: "Increases screen brightness with on-screen OSD".into(),
                    mod_ctrl: true,
                    mod_alt: true,
                    mod_shift: false,
                    mod_win: false,
                    key: "UP".into(),
                    command: vec!["brightness".into(), "+10".into(), "--osd".into()],
                },
                HotkeyBinding {
                    name: "Brightness -10%".into(),
                    description: "Decreases screen brightness with on-screen OSD".into(),
                    mod_ctrl: true,
                    mod_alt: true,
                    mod_shift: false,
                    mod_win: false,
                    key: "DOWN".into(),
                    command: vec!["brightness".into(), "-10".into(), "--osd".into()],
                },
                HotkeyBinding {
                    name: "ECO Mode Preset".into(),
                    description: "Switches monitor to low-power ECO profile".into(),
                    mod_ctrl: true,
                    mod_alt: true,
                    mod_shift: false,
                    mod_win: false,
                    key: "E".into(),
                    command: vec!["preset".into(), "eco".into()],
                },
            ],
        }
    }
}

fn atomic_write_file(path: &std::path::Path, content: &str) -> Result<(), String> {
    let parent = path.parent().unwrap_or_else(|| std::path::Path::new("."));
    let tmp = parent.join(format!(
        ".{}.tmp.{}",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("config"),
        std::process::id()
    ));
    std::fs::write(&tmp, content).map_err(|e| format!("Failed to write '{}': {e}", tmp.display()))?;
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("Failed to replace '{}': {e}", path.display()));
    }
    Ok(())
}

impl HotkeyConfig {
    pub fn config_path() -> PathBuf {
        #[cfg(windows)]
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let p = PathBuf::from(local).join("Programs").join("acer_monitor_cli").join("hotkeys.json");
            if let Some(parent) = p.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            return p;
        }
        #[cfg(not(windows))]
        {
            let xdg = std::env::var("XDG_CONFIG_HOME")
                .ok()
                .map(PathBuf::from)
                .filter(|p| !p.as_os_str().is_empty() && p.is_absolute());
            let base = xdg.or_else(|| std::env::var("HOME").ok().map(|h| PathBuf::from(h).join(".config")));
            if let Some(cfg_dir) = base {
                let p = cfg_dir.join("acer_monitor_cli").join("hotkeys.json");
                if let Some(parent) = p.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                return p;
            }
        }
        PathBuf::from("hotkeys.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        match std::fs::read_to_string(&path) {
            Ok(data) => match serde_json::from_str::<Self>(&data) {
                Ok(cfg) => cfg,
                Err(e) => {
                    // Never overwrite a malformed/partially-written file with defaults
                    eprintln!("Warning: Failed to parse '{}': {e}. Using defaults in memory.", path.display());
                    Self::default()
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let def = Self::default();
                let _ = def.save();
                def
            }
            Err(e) => {
                eprintln!("Warning: Failed to read '{}': {e}. Using defaults in memory.", path.display());
                Self::default()
            }
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        atomic_write_file(&path, &json)?;
        #[cfg(target_os = "linux")]
        {
            let cfg_clone = self.clone();
            std::thread::spawn(move || {
                sync_gnome_shortcuts(&cfg_clone);
            });
        }
        Ok(())
    }

    pub fn find_shortcut_for_command(&self, cmd: &[&str]) -> Option<String> {
        if !self.enabled {
            return None;
        }
        for binding in &self.bindings {
            let matches = binding.command.len() == cmd.len()
                && binding
                    .command
                    .iter()
                    .zip(cmd.iter())
                    .all(|(a, b)| a.eq_ignore_ascii_case(b));
            if matches {
                return Some(binding.to_display_string());
            }
        }
        None
    }

    pub fn menu_item(&self, text: &str, cmd: &[&str]) -> String {
        if let Some(sc) = self.find_shortcut_for_command(cmd) {
            format!("{text}\t{sc}")
        } else {
            text.to_string()
        }
    }
}

impl HotkeyBinding {
    pub fn to_display_string(&self) -> String {
        let mut parts = Vec::new();
        if self.mod_ctrl { parts.push("Ctrl"); }
        if self.mod_alt { parts.push("Alt"); }
        if self.mod_shift { parts.push("Shift"); }
        if self.mod_win { parts.push("Win"); }
        parts.push(self.key.as_str());
        parts.join(" + ")
    }

    pub fn to_gnome_accel(&self) -> String {
        let mut acc = String::new();
        if self.mod_ctrl { acc.push_str("<Primary>"); }
        if self.mod_alt { acc.push_str("<Alt>"); }
        if self.mod_shift { acc.push_str("<Shift>"); }
        if self.mod_win { acc.push_str("<Super>"); }
        let k = match self.key.to_ascii_uppercase().as_str() {
            "UP" => "Up".to_string(),
            "DOWN" => "Down".to_string(),
            "LEFT" => "Left".to_string(),
            "RIGHT" => "Right".to_string(),
            "SPACE" => "space".to_string(),
            "ESC" | "ESCAPE" => "Escape".to_string(),
            "ENTER" | "RETURN" => "Return".to_string(),
            "TAB" => "Tab".to_string(),
            "HOME" => "Home".to_string(),
            "END" => "End".to_string(),
            "PGUP" | "PAGEUP" => "Page_Up".to_string(),
            "PGDN" | "PAGEDOWN" => "Page_Down".to_string(),
            "-" | "MINUS" => "minus".to_string(),
            "=" | "PLUS" | "EQUAL" => "equal".to_string(),
            "," | "COMMA" => "comma".to_string(),
            "." | "PERIOD" => "period".to_string(),
            "/" | "SLASH" => "slash".to_string(),
            s if s.len() > 1 && s.starts_with('F') && s[1..].chars().all(|c| c.is_ascii_digit()) => s.to_string(),
            s if s.len() == 1 => s.to_ascii_lowercase(),
            _ => self.key.clone(),
        };
        acc.push_str(&k);
        acc
    }

    pub fn win32_modifiers(&self) -> u32 {
        let mut m = 0x4000; // MOD_NOREPEAT
        if self.mod_alt { m |= 0x0001; }
        if self.mod_ctrl { m |= 0x0002; }
        if self.mod_shift { m |= 0x0004; }
        if self.mod_win { m |= 0x0008; }
        m
    }

    pub fn win32_vk(&self) -> Option<u32> {
        let upper = self.key.trim().to_ascii_uppercase();
        match upper.as_str() {
            "UP" => Some(0x26),
            "DOWN" => Some(0x28),
            "LEFT" => Some(0x25),
            "RIGHT" => Some(0x27),
            "SPACE" => Some(0x20),
            "ENTER" | "RETURN" => Some(0x0D),
            "TAB" => Some(0x09),
            "ESC" | "ESCAPE" => Some(0x1B),
            "HOME" => Some(0x24),
            "END" => Some(0x23),
            "PGUP" | "PAGEUP" => Some(0x21),
            "PGDN" | "PAGEDOWN" => Some(0x22),
            "INSERT" | "INS" => Some(0x2D),
            "DELETE" | "DEL" => Some(0x2E),
            "-" | "MINUS" => Some(0xBD),
            "=" | "PLUS" | "EQUAL" => Some(0xBB),
            "," | "COMMA" => Some(0xBC),
            "." | "PERIOD" => Some(0xBE),
            "/" | "SLASH" => Some(0xBF),
            "F1" => Some(0x70),
            "F2" => Some(0x71),
            "F3" => Some(0x72),
            "F4" => Some(0x73),
            "F5" => Some(0x74),
            "F6" => Some(0x75),
            "F7" => Some(0x76),
            "F8" => Some(0x77),
            "F9" => Some(0x78),
            "F10" => Some(0x79),
            "F11" => Some(0x7A),
            "F12" => Some(0x7B),
            s if s.len() == 1 => {
                let b = s.as_bytes()[0];
                if b.is_ascii_uppercase() || b.is_ascii_digit() {
                    Some(u32::from(b))
                } else {
                    None
                }
            }
            _ => None,
        }
    }
}

#[cfg(target_os = "linux")]
fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

#[cfg(target_os = "linux")]
pub fn sync_gnome_shortcuts(config: &HotkeyConfig) {
    let is_gnome = std::env::var("XDG_CURRENT_DESKTOP")
        .map(|d| {
            let l = d.to_lowercase();
            l.contains("gnome") || l.contains("ubuntu")
        })
        .unwrap_or(false);
    if !is_gnome {
        return;
    }

    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.to_str().map(|s| s.to_string()))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/usr/local/bin/amctl".to_string());

    let entries: Vec<(String, String, String)> = if config.enabled {
        config
            .bindings
            .iter()
            .map(|b| {
                let name = format!("Acer Display Center: {}", b.name);
                let mut parts = Vec::with_capacity(b.command.len() + 1);
                parts.push(shell_quote(&exe));
                for arg in &b.command {
                    parts.push(shell_quote(arg));
                }
                let cmd = parts.join(" ");
                let accel = b.to_gnome_accel();
                (name, cmd, accel)
            })
            .collect()
    } else {
        Vec::new()
    };

    let entries_json = match serde_json::to_string(&entries) {
        Ok(j) => j,
        Err(_) => return,
    };

    let script = r#"
import json, sys
from gi.repository import Gio
entries = json.loads(sys.argv[1])
s = Gio.Settings.new("org.gnome.settings-daemon.plugins.media-keys")
prefix = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/amctl-"
paths = [p for p in s.get_strv("custom-keybindings") if not p.startswith(prefix)]
for i, (name, cmd, accel) in enumerate(entries):
    path = f"{prefix}{i}/"
    cs = Gio.Settings.new_with_path("org.gnome.settings-daemon.plugins.media-keys.custom-keybinding", path)
    cs.set_string("name", name)
    cs.set_string("command", cmd)
    cs.set_string("binding", accel)
    paths.append(path)
s.set_strv("custom-keybindings", paths)
Gio.Settings.sync()
"#;

    if let Ok(out) = std::process::Command::new("python3")
        .args(&["-c", script, &entries_json])
        .output()
    {
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            if !err.trim().is_empty() {
                eprintln!("Warning: GNOME shortcut sync failed: {}", err.trim());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(key: &str) -> HotkeyBinding {
        HotkeyBinding {
            name: "t".into(),
            description: "t".into(),
            mod_ctrl: true,
            mod_alt: true,
            mod_shift: false,
            mod_win: false,
            key: key.into(),
            command: vec!["gui".into()],
        }
    }

    #[test]
    fn gnome_accel_and_win32_vk_handle_edge_keys() {
        assert_eq!(mk("F").to_gnome_accel(), "<Primary><Alt>f");
        assert_eq!(mk("F12").to_gnome_accel(), "<Primary><Alt>F12");
        assert_eq!(mk("-").to_gnome_accel(), "<Primary><Alt>minus");
        assert_eq!(mk("F").win32_vk(), Some(b'F' as u32));
        assert_eq!(mk("-").win32_vk(), Some(0xBD));
        assert_eq!(mk("ESC").win32_vk(), Some(0x1B));
        assert_eq!(mk("UNKNOWN_KEY").win32_vk(), None);
        #[cfg(target_os = "linux")]
        assert_eq!(shell_quote("a'b c"), "'a'\\''b c'");
    }
}
