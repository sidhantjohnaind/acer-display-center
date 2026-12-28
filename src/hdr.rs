#![allow(dead_code)]
#![allow(unused_imports)]

#[cfg(windows)]
unsafe fn query_active_paths() -> Option<(
    Vec<windows::Win32::Devices::Display::DISPLAYCONFIG_PATH_INFO>,
    Vec<windows::Win32::Devices::Display::DISPLAYCONFIG_MODE_INFO>,
)> {
    use windows::Win32::Devices::Display::{
        GetDisplayConfigBufferSizes, QueryDisplayConfig, DISPLAYCONFIG_MODE_INFO,
        DISPLAYCONFIG_PATH_INFO, QDC_ONLY_ACTIVE_PATHS,
    };
    const ERROR_INSUFFICIENT_BUFFER: u32 = 122;

    for _ in 0..4 {
        let mut path_count: u32 = 0;
        let mut mode_count: u32 = 0;
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count).0 != 0 {
            return None;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
        let res = QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut path_count,
            paths.as_mut_ptr(),
            &mut mode_count,
            modes.as_mut_ptr(),
            None,
        );
        if res.0 == 0 {
            paths.truncate(path_count as usize);
            modes.truncate(mode_count as usize);
            return Some((paths, modes));
        }
        if res.0 != ERROR_INSUFFICIENT_BUFFER {
            return None;
        }
    }
    None
}

#[cfg(windows)]
pub fn set_os_hdr(enable: bool) -> Result<(), String> {
    use windows::Win32::Devices::Display::{
        DisplayConfigGetDeviceInfo, DisplayConfigSetDeviceInfo,
        DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_DEVICE_INFO_TYPE,
    };

    const DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO: i32 = 9;
    const DISPLAYCONFIG_DEVICE_INFO_SET_ADVANCED_COLOR_STATE: i32 = 10;
    const DISPLAYCONFIG_DEVICE_INFO_SET_HDR_STATE: i32 = 16;

    #[repr(C)]
    struct DisplayConfigSetState {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
        value: u32,
    }

    #[repr(C)]
    struct DisplayConfigGetAdvancedColorInfo {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
        value: u32,
        color_encoding: u32,
        bits_per_channel: u32,
    }

    let (paths, _modes) = unsafe { query_active_paths() }
        .ok_or_else(|| "Failed to query active display paths".to_string())?;

    let mut applied = 0usize;
    let mut last_err: Option<i32> = None;

    unsafe {
        for path in &paths {
            let mut info = DisplayConfigGetAdvancedColorInfo {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO),
                    size: std::mem::size_of::<DisplayConfigGetAdvancedColorInfo>() as u32,
                    adapterId: path.targetInfo.adapterId,
                    id: path.targetInfo.id,
                },
                value: 0,
                color_encoding: 0,
                bits_per_channel: 0,
            };

            if DisplayConfigGetDeviceInfo(&mut info.header) != 0 {
                continue;
            }
            let supported = (info.value & 0x1) != 0;
            let force_disabled = (info.value & 0x8) != 0;
            if !supported || force_disabled {
                continue;
            }

            let currently_hdr = (info.value & 0x2) != 0 && (info.value & 0x4) == 0;
            if currently_hdr == enable {
                applied += 1;
                continue;
            }

            let mut hdr = DisplayConfigSetState {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(DISPLAYCONFIG_DEVICE_INFO_SET_HDR_STATE),
                    size: std::mem::size_of::<DisplayConfigSetState>() as u32,
                    adapterId: path.targetInfo.adapterId,
                    id: path.targetInfo.id,
                },
                value: if enable { 1 } else { 0 },
            };

            let mut res = DisplayConfigSetDeviceInfo(&mut hdr.header);
            if res != 0 {
                // Fallback for Windows 10 / Windows 11 < 24H2
                hdr.header.r#type = DISPLAYCONFIG_DEVICE_INFO_TYPE(DISPLAYCONFIG_DEVICE_INFO_SET_ADVANCED_COLOR_STATE);
                res = DisplayConfigSetDeviceInfo(&mut hdr.header);
            }
            if res == 0 {
                applied += 1;
            } else {
                last_err = Some(res);
            }
        }
    }

    if applied > 0 {
        Ok(())
    } else if let Some(code) = last_err {
        Err(format!("DisplayConfigSetDeviceInfo failed with error code {code}"))
    } else {
        Err("No HDR-capable active display found".into())
    }
}

#[cfg(windows)]
pub fn get_os_hdr() -> bool {
    use windows::Win32::Devices::Display::{
        DisplayConfigGetDeviceInfo, DISPLAYCONFIG_DEVICE_INFO_HEADER,
        DISPLAYCONFIG_DEVICE_INFO_TYPE,
    };

    const DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO: i32 = 9;

    #[repr(C)]
    struct DisplayConfigGetAdvancedColorInfo {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
        value: u32,
        color_encoding: u32,
        bits_per_channel: u32,
    }

    let Some((paths, _modes)) = (unsafe { query_active_paths() }) else {
        return false;
    };

    unsafe {
        for path in &paths {
            let mut info = DisplayConfigGetAdvancedColorInfo {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO),
                    size: std::mem::size_of::<DisplayConfigGetAdvancedColorInfo>() as u32,
                    adapterId: path.targetInfo.adapterId,
                    id: path.targetInfo.id,
                },
                value: 0,
                color_encoding: 0,
                bits_per_channel: 0,
            };

            if DisplayConfigGetDeviceInfo(&mut info.header) == 0 {
                let advanced_color_enabled = (info.value & 0x2) != 0;
                let wide_color_enforced = (info.value & 0x4) != 0;
                if advanced_color_enabled && !wide_color_enforced {
                    return true;
                }
            }
        }
    }
    false
}

#[cfg(windows)]
pub fn get_sdr_white_level() -> Option<u32> {
    use windows::Win32::Devices::Display::{
        DisplayConfigGetDeviceInfo, DISPLAYCONFIG_DEVICE_INFO_HEADER,
        DISPLAYCONFIG_DEVICE_INFO_TYPE,
    };

    const DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO: i32 = 9;
    const DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL: i32 = 11;

    #[repr(C)]
    struct DisplayConfigGetAdvancedColorInfo {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
        value: u32,
        color_encoding: u32,
        bits_per_channel: u32,
    }

    #[repr(C)]
    struct DisplayConfigSdrWhiteLevel {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
        sdr_white_level: u32,
    }

    let (paths, _modes) = unsafe { query_active_paths() }?;

    unsafe {
        for path in &paths {
            let mut ac = DisplayConfigGetAdvancedColorInfo {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO),
                    size: std::mem::size_of::<DisplayConfigGetAdvancedColorInfo>() as u32,
                    adapterId: path.targetInfo.adapterId,
                    id: path.targetInfo.id,
                },
                value: 0,
                color_encoding: 0,
                bits_per_channel: 0,
            };
            if DisplayConfigGetDeviceInfo(&mut ac.header) != 0 {
                continue;
            }
            let is_hdr = (ac.value & 0x2) != 0 && (ac.value & 0x4) == 0;
            if !is_hdr {
                continue;
            }

            let mut info = DisplayConfigSdrWhiteLevel {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL),
                    size: std::mem::size_of::<DisplayConfigSdrWhiteLevel>() as u32,
                    adapterId: path.targetInfo.adapterId,
                    id: path.targetInfo.id,
                },
                sdr_white_level: 0,
            };

            if DisplayConfigGetDeviceInfo(&mut info.header) == 0 {
                let raw = info.sdr_white_level;
                let pct = if raw >= 1000 {
                    ((raw - 1000) as f32 / (6000 - 1000) as f32 * 100.0).round() as u32
                } else {
                    0
                };
                return Some(pct.min(100));
            }
        }
    }
    None
}

#[cfg(windows)]
pub fn set_sdr_white_level(percent: u32) -> Result<(), String> {
    use windows::Win32::Devices::Display::{
        DisplayConfigGetDeviceInfo, DisplayConfigSetDeviceInfo,
        DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_DEVICE_INFO_TYPE,
    };

    const DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO: i32 = 9;
    const DISPLAYCONFIG_DEVICE_INFO_SET_SDR_WHITE_LEVEL: i32 = 0xFFFFFFEE_u32 as i32; // -18

    #[repr(C)]
    struct DisplayConfigGetAdvancedColorInfo {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
        value: u32,
        color_encoding: u32,
        bits_per_channel: u32,
    }

    #[repr(C)]
    struct DisplayConfigSetSdrWhiteLevel {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
        sdr_white_level: u32,
        final_value: u8,
    }

    let pct = percent.min(100);
    // 0% = 1000 (80 nits), 100% = 6000 (480 nits)
    let raw = 1000 + (pct as f32 / 100.0 * 5000.0).round() as u32;

    let (paths, _modes) = unsafe { query_active_paths() }
        .ok_or_else(|| "Failed to query display config".to_string())?;

    let mut applied = 0usize;
    let mut last_err: Option<i32> = None;

    unsafe {
        for path in &paths {
            let mut ac = DisplayConfigGetAdvancedColorInfo {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO),
                    size: std::mem::size_of::<DisplayConfigGetAdvancedColorInfo>() as u32,
                    adapterId: path.targetInfo.adapterId,
                    id: path.targetInfo.id,
                },
                value: 0,
                color_encoding: 0,
                bits_per_channel: 0,
            };
            if DisplayConfigGetDeviceInfo(&mut ac.header) != 0 {
                continue;
            }
            let is_hdr = (ac.value & 0x2) != 0 && (ac.value & 0x4) == 0;
            if !is_hdr {
                continue;
            }

            let mut req = DisplayConfigSetSdrWhiteLevel {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(DISPLAYCONFIG_DEVICE_INFO_SET_SDR_WHITE_LEVEL),
                    size: std::mem::size_of::<DisplayConfigSetSdrWhiteLevel>() as u32,
                    adapterId: path.targetInfo.adapterId,
                    id: path.targetInfo.id,
                },
                sdr_white_level: raw,
                final_value: 1,
            };
            let res = DisplayConfigSetDeviceInfo(&mut req.header);
            if res == 0 {
                applied += 1;
            } else {
                last_err = Some(res);
            }
        }
    }

    if applied > 0 {
        Ok(())
    } else if let Some(code) = last_err {
        Err(format!("DisplayConfigSetDeviceInfo error code: {code}"))
    } else {
        Err("Windows 10/11 HDR is not active on any display.".into())
    }
}

#[cfg(target_os = "linux")]
fn gnome_get_hdr() -> Option<bool> {
    use std::process::Command;
    let script = r#"
from gi.repository import Gio
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
proxy = Gio.DBusProxy.new_sync(bus, Gio.DBusProxyFlags.NONE, None, "org.gnome.Mutter.DisplayConfig", "/org/gnome/Mutter/DisplayConfig", "org.gnome.Mutter.DisplayConfig", None)
state = proxy.call_sync("GetCurrentState", None, Gio.DBusCallFlags.NO_AUTO_START, -1, None)
_, monitors, _, _ = state.unpack()
for _, _, props in monitors:
    if props.get("color-mode", 0) == 1:
        print("1")
        raise SystemExit(0)
print("0")
"#;
    if let Ok(out) = Command::new("python3").args(&["-c", script]).output() {
        if out.status.success() {
            return Some(String::from_utf8_lossy(&out.stdout).trim() == "1");
        }
    }
    if let Ok(out) = Command::new("gdctl").args(&["show", "-p"]).output() {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                let trimmed = line.trim().to_ascii_lowercase();
                if trimmed.starts_with("color-mode") && !trimmed.contains("supported") && trimmed.contains("bt2100") {
                    return Some(true);
                }
            }
            return Some(false);
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn gnome_set_hdr(enable: bool) -> Result<(), String> {
    use std::process::Command;
    let target_mode = if enable { "1" } else { "0" };
    let script = format!(
        r#"
from gi.repository import Gio, GLib
target = {target_mode}
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
proxy = Gio.DBusProxy.new_sync(bus, Gio.DBusProxyFlags.NONE, None, "org.gnome.Mutter.DisplayConfig", "/org/gnome/Mutter/DisplayConfig", "org.gnome.Mutter.DisplayConfig", None)
state = proxy.call_sync("GetCurrentState", None, Gio.DBusCallFlags.NO_AUTO_START, -1, None)
serial, monitors, logical_monitors, props = state.unpack()

mon_info = {{}}
for spec, modes, mprops in monitors:
    connector = spec[0]
    cur_mode = None
    for m in modes:
        if m[6].get("is-current", False):
            cur_mode = m[0]
            break
    if not cur_mode and modes:
        cur_mode = modes[0][0]
    if cur_mode is not None:
        mon_info[connector] = (cur_mode, mprops)

lm_tuples = []
for x, y, scale, transform, is_primary, specs, _ in logical_monitors:
    m_tuples = []
    for spec in specs:
        conn = spec[0]
        if conn not in mon_info:
            continue
        mode_id, mprops = mon_info[conn]
        opts = {{}}
        supported = mprops.get("supported-color-modes", [])
        if 1 in supported:
            opts["color-mode"] = GLib.Variant("u", target)
        elif "color-mode" in mprops:
            opts["color-mode"] = GLib.Variant("u", mprops["color-mode"])
        if "rgb-range" in mprops:
            opts["rgb-range"] = GLib.Variant("u", mprops["rgb-range"])
        m_tuples.append((conn, mode_id, opts))
    if m_tuples:
        lm_tuples.append((x, y, scale, transform, is_primary, m_tuples))

apply_props = {{}}
if props.get("supports-changing-layout-mode", False) and "layout-mode" in props:
    apply_props["layout-mode"] = GLib.Variant("u", props["layout-mode"])

params = GLib.Variant("(uua(iiduba(ssa{{sv}}))a{{sv}})", (serial, 1, lm_tuples, apply_props))
proxy.call_sync("ApplyMonitorsConfig", params, Gio.DBusCallFlags.NO_AUTO_START, -1, None)
"#
    );
    let out = Command::new("python3")
        .args(&["-c", &script])
        .output()
        .map_err(|e| format!("Failed to invoke python3 for GNOME HDR: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("GNOME HDR switch failed: {}", String::from_utf8_lossy(&out.stderr).trim()))
    }
}

#[cfg(target_os = "linux")]
pub fn get_os_hdr() -> bool {
    use std::process::Command;
    if let Ok(desktop) = std::env::var("XDG_CURRENT_DESKTOP") {
        let d = desktop.to_lowercase();
        if d.contains("gnome") || d.contains("ubuntu") {
            if let Some(active) = gnome_get_hdr() {
                return active;
            }
        } else if d.contains("kde") {
            if let Ok(out) = Command::new("kscreen-doctor").arg("-j").output() {
                if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                    if let Some(outputs) = v["outputs"].as_array() {
                        return outputs.iter().any(|o| {
                            o["connected"].as_bool().unwrap_or(false)
                                && o["enabled"].as_bool().unwrap_or(false)
                                && o["hdr"].as_bool().unwrap_or(false)
                        });
                    }
                }
            }
        } else if d.contains("hyprland") {
            if let Ok(out) = Command::new("hyprctl").args(&["monitors", "-j"]).output() {
                if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                    if let Some(monitors) = v.as_array() {
                        if monitors.iter().any(|m| {
                            matches!(
                                m["colorManagementPreset"].as_str(),
                                Some("hdr") | Some("hdredid")
                            ) || m["hdr"].as_bool().unwrap_or(false)
                        }) {
                            return true;
                        }
                    }
                }
            }
            if let Ok(out) = Command::new("hyprctl").args(&["getoption", "experimental:hdr"]).output() {
                let text = String::from_utf8_lossy(&out.stdout);
                if text.contains("int: 1") {
                    return true;
                }
            }
        }
    }
    false
}

#[cfg(target_os = "macos")]
pub fn get_os_hdr() -> bool {
    false
}

#[cfg(not(windows))]
pub fn get_sdr_white_level() -> Option<u32> {
    None
}

#[cfg(not(windows))]
pub fn set_sdr_white_level(_percent: u32) -> Result<(), String> {
    Err("SDR White Level slider is a Windows 10/11 CCD feature.".into())
}

#[cfg(target_os = "linux")]
pub fn set_os_hdr(enable: bool) -> Result<(), String> {
    use std::process::Command;
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_lowercase();
    if desktop.contains("gnome") || desktop.contains("ubuntu") {
        if get_os_hdr() != enable {
            return gnome_set_hdr(enable);
        }
        Ok(())
    } else if desktop.contains("hyprland") {
        let cm = if enable { "hdr" } else { "srgb" };
        if let Ok(out) = Command::new("hyprctl").args(&["monitors", "-j"]).output() {
            if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                if let Some(monitors) = v.as_array() {
                    let mut ok_any = false;
                    for m in monitors {
                        if let Some(name) = m["name"].as_str() {
                            let w = m["width"].as_u64().unwrap_or(0);
                            let h = m["height"].as_u64().unwrap_or(0);
                            let hz = m["refreshRate"].as_f64().unwrap_or(60.0);
                            let x = m["x"].as_i64().unwrap_or(0);
                            let y = m["y"].as_i64().unwrap_or(0);
                            let scale = m["scale"].as_f64().unwrap_or(1.0);
                            if w > 0 && h > 0 {
                                let rule = format!("{name},{w}x{h}@{hz:.2},{x}x{y},{scale},cm,{cm}");
                                if Command::new("hyprctl")
                                    .args(&["keyword", "monitor", &rule])
                                    .status()
                                    .map(|s| s.success())
                                    .unwrap_or(false)
                                {
                                    ok_any = true;
                                }
                            }
                        }
                    }
                    if ok_any {
                        return Ok(());
                    }
                }
            }
        }
        let val = if enable { "1" } else { "0" };
        let status = Command::new("hyprctl")
            .args(&["keyword", "experimental:hdr", val])
            .status()
            .map_err(|e| format!("Failed to run hyprctl: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err("hyprctl failed to toggle HDR".into())
        }
    } else if desktop.contains("kde") {
        let status_word = if enable { "enable" } else { "disable" };
        let out = Command::new("kscreen-doctor")
            .arg("-j")
            .output()
            .map_err(|e| format!("Failed to run kscreen-doctor: {e}"))?;
        let v: serde_json::Value = serde_json::from_slice(&out.stdout)
            .map_err(|e| format!("Invalid kscreen-doctor JSON: {e}"))?;
        let outputs = v["outputs"]
            .as_array()
            .ok_or_else(|| "Missing outputs in kscreen-doctor output".to_string())?;
        let mut applied = 0usize;
        for o in outputs {
            if !o["connected"].as_bool().unwrap_or(false) || !o["enabled"].as_bool().unwrap_or(false) {
                continue;
            }
            if let Some(name) = o["name"].as_str() {
                if Command::new("kscreen-doctor")
                    .arg(format!("output.{name}.hdr.{status_word}"))
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false)
                {
                    applied += 1;
                }
            }
        }
        if applied > 0 {
            Ok(())
        } else {
            Err("No KDE outputs updated for HDR".into())
        }
    } else {
        Err(format!("OS HDR toggling is not supported on desktop '{desktop}'"))
    }
}

#[cfg(target_os = "macos")]
pub fn set_os_hdr(_enable: bool) -> Result<(), String> {
    Err("OS HDR toggling is not yet supported on macOS.".into())
}
