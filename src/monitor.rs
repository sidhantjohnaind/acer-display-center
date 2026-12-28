
use std::collections::BTreeSet;
use std::sync::Mutex;

static BANK_MUTEX: Mutex<()> = Mutex::new(());

/// Serializes multi-step banked DDC/CI transactions across threads in this process.
pub fn with_bank_lock<T>(f: impl FnOnce() -> T) -> T {
    let _guard = BANK_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    f()
}

#[derive(Debug, Default, Clone)]
pub struct AcerFeatures {
    pub power: bool,
    pub brightness: bool,
    pub contrast: bool,

    pub refresh_num: bool,
    pub overdrive: bool,
    pub aim_point: bool,

    pub blue_light: bool,
    pub gamma: bool,
    pub color_temp: bool,

    pub display_mode: bool,
    pub color_space: bool,
    pub black_boost: bool,

    pub key_lock: bool,
    pub power_key: bool,
    pub power_indicator: bool,
}

#[derive(Debug, Default, Clone)]
pub struct MonitorCapabilities {
    pub vcp_codes: BTreeSet<u8>,
    pub acer: AcerFeatures,
    pub raw_capabilities: String,
}

impl MonitorCapabilities {
    pub fn report(&self, description: &str) -> String {
        let mut out = String::new();
        use std::fmt::Write as _;

        let _ = writeln!(out, "Monitor: {description}");
        let _ = writeln!(out, "Raw MCCS capabilities:");
        if self.raw_capabilities.is_empty() {
            let _ = writeln!(out, "  <empty>");
        } else {
            let _ = writeln!(out, "  {}", self.raw_capabilities);
        }

        let _ = writeln!(out, "\nParsed VCP codes:");
        if self.vcp_codes.is_empty() {
            let _ = writeln!(out, "  <none>");
        } else {
            for code in &self.vcp_codes {
                let _ = writeln!(out, "  0x{code:02X}");
            }
        }

        let _ = writeln!(out, "\nFeature flags:");
        let mut push_flag = |name: &str, value: bool| {
            let _ = writeln!(out, "  {name:<16} {value}");
        };

        push_flag("Power", self.acer.power);
        push_flag("Brightness", self.acer.brightness);
        push_flag("Contrast", self.acer.contrast);
        push_flag("KeyLock", self.acer.key_lock);
        push_flag("PowerKey", self.acer.power_key);
        push_flag("PowerIndicator", self.acer.power_indicator);
        push_flag("RefreshNum", self.acer.refresh_num);
        push_flag("OverDrive", self.acer.overdrive);
        push_flag("AimPoint", self.acer.aim_point);
        push_flag("BlueLight", self.acer.blue_light);
        push_flag("Gamma", self.acer.gamma);
        push_flag("ColorTemp", self.acer.color_temp);
        push_flag("DisplayMode", self.acer.display_mode);
        push_flag("ColorSpace", self.acer.color_space);
        push_flag("BlackBoost", self.acer.black_boost);

        out
    }
}

fn parse_vcp_codes(caps: &str) -> BTreeSet<u8> {
    let mut codes = BTreeSet::new();
    let lower = caps.to_ascii_lowercase();
    let Some(vcp_start) = lower.find("vcp(") else {
        return codes;
    };

    let bytes = caps.as_bytes();
    let mut i = vcp_start + 4;
    let mut depth: usize = 1;
    let mut token = String::new();

    while i < bytes.len() && depth > 0 {
        let b = bytes[i];
        i += 1;
        match b {
            b'(' => {
                if depth == 1 && !token.is_empty() {
                    if let Ok(code) = u8::from_str_radix(&token, 16) {
                        codes.insert(code);
                    }
                    token.clear();
                }
                depth += 1;
            }
            b')' => {
                if depth == 1 && !token.is_empty() {
                    if let Ok(code) = u8::from_str_radix(&token, 16) {
                        codes.insert(code);
                    }
                    token.clear();
                }
                depth -= 1;
            }
            c if depth == 1 && c.is_ascii_hexdigit() => {
                token.push(c as char);
            }
            _ if depth == 1 => {
                if !token.is_empty() {
                    if let Ok(code) = u8::from_str_radix(&token, 16) {
                        codes.insert(code);
                    }
                    token.clear();
                }
            }
            _ => {}
        }
    }

    codes
}

fn apply_feature_flags(
    cap: &mut MonitorCapabilities,
    has_d6: bool,
    has_e0_keylock: bool,
    has_e0_powerkey: bool,
    has_e0_indicator: bool,
    has_e0_refresh: bool,
    has_e0_od: bool,
    has_e0_aim: bool,
    has_e7_bluelight: bool,
    has_e7_gamma: bool,
    has_e7_colortemp: bool,
    has_e2: bool,
    has_e9: bool,
    has_e5: bool,
) {
    let vcp = &cap.vcp_codes;

    cap.acer.power = has_d6;
    cap.acer.brightness = vcp.contains(&0x10);
    cap.acer.contrast = vcp.contains(&0x12);

    cap.acer.key_lock = has_e0_keylock;
    cap.acer.power_key = has_e0_powerkey;
    cap.acer.power_indicator = has_e0_indicator;
    cap.acer.refresh_num = has_e0_refresh;
    cap.acer.overdrive = has_e0_od;
    cap.acer.aim_point = has_e0_aim;

    cap.acer.blue_light = has_e7_bluelight;
    cap.acer.gamma = has_e7_gamma;
    cap.acer.color_temp = has_e7_colortemp;

    cap.acer.display_mode = has_e2;
    cap.acer.black_boost = has_e5;
    cap.acer.color_space = has_e9;
}


#[cfg(target_os = "linux")]
mod platform {
    use super::{apply_feature_flags, MonitorCapabilities};
    use ddc::Ddc;
    use std::{collections::BTreeSet, fs, path::Path};

    pub struct Monitor {
        pub description: String,
        pub capabilities: MonitorCapabilities,
        device_path: String,
    }

    pub struct MonitorSet {
        monitors: Vec<Monitor>,
    }

    fn connected_monitor_name() -> Option<String> {
        let entries = fs::read_dir("/sys/class/drm").ok()?;

        for entry in entries.flatten() {
            let path = entry.path();
            let status = path.join("status");
            let edid = path.join("edid");

            if !status.exists() || !edid.exists() {
                continue;
            }

            let status_text = match fs::read_to_string(&status) {
                Ok(s) => s,
                Err(_) => continue,
            };
            if status_text.trim() != "connected" {
                continue;
            }

            if let Some(name) = edid_display_name(&edid) {
                return Some(name);
            }
        }

        None
    }

    fn edid_display_name(edid_path: &Path) -> Option<String> {
        let data = fs::read(edid_path).ok()?;
        if data.len() < 128 {
            return None;
        }

        // Search for the monitor name descriptor (tag 0xFC).
        for block in data.chunks(128) {
            if block.len() < 128 {
                continue;
            }

            // Detailed descriptor blocks start at offset 54.
            for desc in block[54..126].chunks(18) {
                if desc.len() < 18 {
                    continue;
                }
                if desc[0] == 0x00 && desc[1] == 0x00 && desc[2] == 0x00 && desc[3] == 0xFC {
                    let text = String::from_utf8_lossy(&desc[5..18]);
                    let name = text.trim_matches(char::from(0)).trim().to_string();
                    if !name.is_empty() {
                        return Some(name);
                    }
                }
            }
        }

        None
    }

    impl Monitor {
        fn new(device_path: String) -> Result<Option<Self>, String> {
            let mut handle = match ddc_i2c::from_i2c_device(device_path.as_str()) {
                Ok(h) => h,
                Err(e) => {
                    let err_str = e.to_string();
                    if err_str.contains("Permission denied")
                        || err_str.contains("EACCES")
                        || err_str.contains("Operation not permitted")
                        || err_str.contains("EPERM")
                    {
                        return Err(err_str);
                    }
                    return Ok(None);
                }
            };

            let usable = handle.get_vcp_feature(0x10).is_ok()
                || handle.get_vcp_feature(0xDF).is_ok();

            if !usable {
                return Ok(None);
            }

            let monitor_name = connected_monitor_name().unwrap_or_else(|| device_path.clone());
            Ok(Some(Self {
                description: format!("{} ({})", monitor_name, device_path),
                capabilities: MonitorCapabilities::default(),
                device_path,
            }))
        }

        pub fn set_vcp(&mut self, code: u8, value: u32) -> Result<(), String> {
            let mut handle = ddc_i2c::from_i2c_device(self.device_path.as_str())
                .map_err(|e| e.to_string())?;
            let value: u16 = value
                .try_into()
                .map_err(|_| format!("Value {} exceeds u16 range", value))?;
            handle.set_vcp_feature(code, value).map_err(|e| e.to_string())
        }

        pub fn get_vcp(&mut self, code: u8) -> Result<(u32, u32), String> {
            let mut handle = ddc_i2c::from_i2c_device(self.device_path.as_str())
                .map_err(|e| e.to_string())?;
            let v = handle.get_vcp_feature(code).map_err(|e| e.to_string())?;
            Ok((u32::from(v.value()), u32::from(v.maximum())))
        }

        fn probe_e0(&mut self, selector: u32) -> bool {
            super::with_bank_lock(|| {
                if self.set_vcp(0xE0, selector).is_err() {
                    return false;
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
                self.get_vcp(0xE1).is_ok()
            })
        }

        fn probe_e7(&mut self, selector: u32) -> bool {
            super::with_bank_lock(|| {
                if self.set_vcp(0xE7, selector).is_err() {
                    return false;
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
                self.get_vcp(0xE8).is_ok()
            })
        }

        fn probe_e9(&mut self, selector: u32) -> bool {
            super::with_bank_lock(|| {
                if self.set_vcp(0xE9, selector).is_err() {
                    return false;
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
                self.get_vcp(0xEA).is_ok()
            })
        }

        pub fn update_capabilities(&mut self) -> Result<(), String> {
            let mut codes = BTreeSet::new();
            for code in [
                0x04u8, 0x06, 0x08, 0x0B, 0x10, 0x12, 0x14, 0x16, 0x18, 0x1A,
                0x60, 0x62, 0x8D, 0xD6, 0xE2, 0xE5, 0xE7, 0xE8, 0xE9, 0xEA,
            ] {
                if self.get_vcp(code).is_ok() {
                    codes.insert(code);
                }
            }

            self.capabilities.raw_capabilities = format!(
                "i2c-probed(vcp({}))",
                codes.iter().map(|c| format!("{c:02X}")).collect::<Vec<_>>().join(" ")
            );
            self.capabilities.vcp_codes = codes;

            let has_d6 = self.get_vcp(0xD6).is_ok();
            let has_e2 = self.get_vcp(0xE2).is_ok();
            let has_e5 = self.get_vcp(0xE5).is_ok();
            let has_e0_keylock = self.probe_e0(0x00);
            let has_e0_powerkey = self.probe_e0(0x01);
            let has_e0_indicator = self.probe_e0(0x02);
            let has_e0_refresh = self.probe_e0(0x05);
            let has_e0_od = self.probe_e0(0x04);
            let has_e0_aim = self.probe_e0(0x06);
            let has_e7_bluelight = self.probe_e7(0x00);
            let has_e7_gamma = self.probe_e7(0x01);
            let has_e7_colortemp = self.probe_e7(0x02);
            let has_e9_colorspace = self.probe_e9(0x00);

            apply_feature_flags(
                &mut self.capabilities,
                has_d6,
                has_e0_keylock,
                has_e0_powerkey,
                has_e0_indicator,
                has_e0_refresh,
                has_e0_od,
                has_e0_aim,
                has_e7_bluelight,
                has_e7_gamma,
                has_e7_colortemp,
                has_e2,
                has_e9_colorspace,
                has_e5,
            );

            Ok(())
        }
    }

    impl MonitorSet {
        pub fn enumerate() -> Result<Self, String> {
            let mut monitors = Vec::new();
            let mut perm_error = false;

            let entries = fs::read_dir("/dev").map_err(|e| e.to_string())?;
            for entry in entries {
                let entry = match entry {
                    Ok(e) => e,
                    Err(_) => continue,
                };
                let path = entry.path();
                let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                if !name.starts_with("i2c-") {
                    continue;
                }

                let device_path = path.to_string_lossy().to_string();
                match Monitor::new(device_path) {
                    Ok(Some(mon)) => monitors.push(mon),
                    Ok(None) => {}
                    Err(e) => {
                        if e.contains("Permission denied")
                            || e.contains("EACCES")
                            || e.contains("Operation not permitted")
                            || e.contains("EPERM")
                        {
                            perm_error = true;
                        }
                    }
                }
            }

            if monitors.is_empty() {
                if perm_error {
                    Err("Permission denied accessing /dev/i2c-* devices.\nTo fix this, add your user to the i2c group:\n  sudo usermod -aG i2c $USER\nthen log out and log back in, or run with sudo.".to_string())
                } else {
                    Err("No DDC/CI monitors found under /dev/i2c-*".to_string())
                }
            } else {
                Ok(Self { monitors })
            }
        }

        pub fn print_list(&self) {
            if self.monitors.is_empty() {
                println!("No DDC/CI monitors found.");
                return;
            }

            for (i, m) in self.monitors.iter().enumerate() {
                println!("[{i}] {}", m.description);
            }
        }

        pub fn print_list_json(&self) {
            let items: Vec<serde_json::Value> = self
                .monitors
                .iter()
                .enumerate()
                .map(|(i, m)| serde_json::json!({ "index": i, "description": m.description }))
                .collect();
            println!(
                "{}",
                serde_json::to_string_pretty(&items).unwrap_or_else(|_| "[]".to_string())
            );
        }

        pub fn pick_mut(&mut self, idx: Option<usize>) -> Result<&mut Monitor, String> {
            let idx = idx.unwrap_or(0);
            let len = self.monitors.len();
            self.monitors
                .get_mut(idx)
                .ok_or_else(|| format!("Monitor index {idx} out of range (0..{})", len.saturating_sub(1)))
        }

        pub fn monitors_mut(&mut self) -> &mut [Monitor] {
            &mut self.monitors
        }

        pub fn pick_mut_by_specifier(&mut self, spec: Option<&str>) -> Result<&mut Monitor, String> {
            let Some(spec) = spec else {
                return self.pick_mut(Some(0));
            };

            if let Ok(idx) = spec.parse::<usize>() {
                return self.pick_mut(Some(idx));
            }

            let spec_lower = spec.to_lowercase();
            let matches: Vec<usize> = self.monitors
                .iter()
                .enumerate()
                .filter(|(_, m)| m.description.to_lowercase().contains(&spec_lower))
                .map(|(i, _)| i)
                .collect();

            if matches.is_empty() {
                Err(format!("No monitor description matching '{spec}'. Use 'acer_monitor_cli list' to see available monitors."))
            } else {
                Ok(&mut self.monitors[matches[0]])
            }
        }
    }
}

#[cfg(windows)]
mod platform {
    use super::{apply_feature_flags, parse_vcp_codes, MonitorCapabilities};
    use crate::ddc::*;
    use std::ptr;
    use std::sync::Mutex;
    use std::time::Duration;

    static DDC_MUTEX: Mutex<()> = Mutex::new(());

    fn last_error() -> String {
        unsafe { format!("Win32 error {}", GetLastError()) }
    }

    fn wide_to_string(buf: &[u16]) -> String {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len])
    }

    unsafe extern "system" fn enum_proc(hmonitor: HMONITOR, _hdc: HDC, _rect: *mut RECT, lparam: LPARAM) -> BOOL {
        let vec = &mut *(lparam as *mut Vec<HMONITOR>);
        vec.push(hmonitor);
        1
    }

    pub struct Monitor {
        pub description: String,
        pub capabilities: MonitorCapabilities,
        hphysical: HANDLE,
    }

    pub struct MonitorSet {
        monitors: Vec<Monitor>,
        handle_groups: Vec<Vec<PHYSICAL_MONITOR>>,
    }

    impl Monitor {
        pub fn set_vcp(&mut self, code: u8, value: u32) -> Result<(), String> {
            let _guard = DDC_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            unsafe {
                if SetVCPFeature(self.hphysical, code, value) == 0 {
                    Err(format!("SetVCPFeature(0x{code:02X}, {value}) failed: {}", last_error()))
                } else {
                    // Small pacing delay to prevent monitor microcontroller buffer overflow
                    std::thread::sleep(Duration::from_millis(30));
                    Ok(())
                }
            }
        }

        pub fn get_vcp(&mut self, code: u8) -> Result<(u32, u32), String> {
            let _guard = DDC_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            unsafe {
                let mut vct = 0u32;
                let mut current = 0u32;
                let mut max = 0u32;
                if GetVCPFeatureAndVCPFeatureReply(self.hphysical, code, &mut vct, &mut current, &mut max) == 0 {
                    Err(format!("GetVCPFeatureAndVCPFeatureReply(0x{code:02X}) failed: {}", last_error()))
                } else {
                    Ok((current, max))
                }
            }
        }

        pub fn probe_e0(&mut self, selector: u32) -> bool {
            super::with_bank_lock(|| {
                if self.set_vcp(0xE0, selector).is_err() {
                    return false;
                }
                std::thread::sleep(Duration::from_millis(25));
                self.get_vcp(0xE1).is_ok()
            })
        }

        pub fn probe_e7(&mut self, selector: u32) -> bool {
            super::with_bank_lock(|| {
                if self.set_vcp(0xE7, selector).is_err() {
                    return false;
                }
                std::thread::sleep(Duration::from_millis(25));
                self.get_vcp(0xE8).is_ok()
            })
        }

        pub fn probe_e9(&mut self, selector: u32) -> bool {
            super::with_bank_lock(|| {
                if self.set_vcp(0xE9, selector).is_err() {
                    return false;
                }
                std::thread::sleep(Duration::from_millis(25));
                self.get_vcp(0xEA).is_ok()
            })
        }

        pub fn capabilities_string(&mut self) -> Result<String, String> {
            let _guard = DDC_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            unsafe {
                let mut len = 0u32;
                if GetCapabilitiesStringLength(self.hphysical, &mut len) == 0 {
                    return Err(format!("GetCapabilitiesStringLength failed: {}", last_error()));
                }
                if len == 0 {
                    return Ok(String::new());
                }
                // GetCapabilitiesStringLength already includes the null terminator
                let mut buf = vec![0i8; len as usize];
                if CapabilitiesRequestAndCapabilitiesReply(self.hphysical, buf.as_mut_ptr(), len) == 0 {
                    return Err(format!("CapabilitiesRequestAndCapabilitiesReply failed: {}", last_error()));
                }
                let bytes: Vec<u8> = buf.into_iter().take_while(|&c| c != 0).map(|c| c as u8).collect();
                Ok(String::from_utf8_lossy(&bytes).into_owned())
            }
        }

        pub fn update_capabilities(&mut self) -> Result<(), String> {
            let caps = self.capabilities_string().unwrap_or_default();
            self.capabilities.raw_capabilities = caps.clone();
            self.capabilities.vcp_codes = parse_vcp_codes(&caps);

            let has_d6 = self.get_vcp(0xD6).is_ok();

            let has_e0_keylock = self.probe_e0(0x00);
            let has_e0_powerkey = self.probe_e0(0x01);
            let has_e0_indicator = self.probe_e0(0x02);
            let has_e0_refresh = self.probe_e0(0x05);
            let has_e0_od = self.probe_e0(0x04);
            let has_e0_aim = self.probe_e0(0x06);

            let has_e7_bluelight = self.probe_e7(0x00);
            let has_e7_gamma = self.probe_e7(0x01);
            let has_e7_colortemp = self.probe_e7(0x02);

            let has_e9_colorspace = self.probe_e9(0x00);
            let has_e2 = self.get_vcp(0xE2).is_ok();
            let has_e5 = self.get_vcp(0xE5).is_ok();

            apply_feature_flags(
                &mut self.capabilities,
                has_d6,
                has_e0_keylock,
                has_e0_powerkey,
                has_e0_indicator,
                has_e0_refresh,
                has_e0_od,
                has_e0_aim,
                has_e7_bluelight,
                has_e7_gamma,
                has_e7_colortemp,
                has_e2,
                has_e9_colorspace,
                has_e5,
            );

            Ok(())
        }
    }

    #[repr(C)]
    #[allow(non_snake_case)]
    struct MONITORINFOEXW {
        cbSize: u32,
        rcMonitor: RECT,
        rcWork: RECT,
        dwFlags: u32,
        szDevice: [u16; 32],
    }

    #[repr(C)]
    #[allow(non_snake_case)]
    struct DISPLAY_DEVICEW {
        cb: u32,
        DeviceName: [u16; 32],
        DeviceString: [u16; 128],
        StateFlags: u32,
        DeviceID: [u16; 128],
        DeviceKey: [u16; 128],
    }

    #[link(name = "user32")]
    extern "system" {
        fn EnumDisplayDevicesW(
            lpDevice: *const u16,
            iDevNum: u32,
            lpDisplayDevice: *mut DISPLAY_DEVICEW,
            dwFlags: u32,
        ) -> i32;
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(
            hKey: isize,
            lpSubKey: *const u16,
            ulOptions: u32,
            samDesired: u32,
            phkResult: *mut isize,
        ) -> i32;

        fn RegQueryValueExW(
            hKey: isize,
            lpValueName: *const u16,
            lpReserved: *mut u32,
            lpType: *mut u32,
            lpData: *mut u8,
            lpcbData: *mut u32,
        ) -> i32;

        fn RegCloseKey(hKey: isize) -> i32;
    }

    fn parse_edid_model(edid: &[u8]) -> Option<String> {
        if edid.len() < 128 {
            return None;
        }
        for offset in [54, 72, 90, 108] {
            if edid.len() < offset + 18 {
                break;
            }
            let block = &edid[offset..offset + 18];
            if block[0] == 0 && block[1] == 0 && block[2] == 0 && block[3] == 0xFC {
                let mut name = Vec::new();
                for &byte in &block[5..18] {
                    if byte == 0x0A || byte == 0x00 {
                        break;
                    }
                    if byte >= 32 && byte <= 126 {
                        name.push(byte);
                    }
                }
                let s = String::from_utf8_lossy(&name).trim().to_string();
                if !s.is_empty() {
                    return Some(s);
                }
            }
        }
        None
    }

    fn get_real_monitor_name(hmon: HMONITOR, fallback: &str) -> String {
        use windows_sys::Win32::Graphics::Gdi::GetMonitorInfoW;
        const HKEY_LOCAL_MACHINE: isize = 0x80000002u32 as i32 as isize;
        const KEY_READ: u32 = 0x20019;

        unsafe {
            let mut mi: MONITORINFOEXW = std::mem::zeroed();
            mi.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(hmon, &mut mi as *mut _ as *mut _) != 0 {
                let mut dd: DISPLAY_DEVICEW = std::mem::zeroed();
                dd.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;

                if EnumDisplayDevicesW(mi.szDevice.as_ptr(), 0, &mut dd, 1) != 0 {
                    let id = wide_to_string(&dd.DeviceID);
                    let parts: Vec<&str> = id.split('#').collect();
                    if parts.len() >= 3 && parts[0].eq_ignore_ascii_case("MONITOR") {
                        let hw_id = parts[1];
                        let instance_id = parts[2];
                        let safe_seg = |s: &str| !s.is_empty() && !s.contains('\\') && !s.contains("..");
                        if !safe_seg(hw_id) || !safe_seg(instance_id) {
                            return fallback.to_string();
                        }
                        let subkey = format!(
                            "SYSTEM\\CurrentControlSet\\Enum\\DISPLAY\\{}\\{}\\Device Parameters",
                            hw_id, instance_id
                        );
                        let subkey_w: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
                        let mut hkey: isize = 0;
                        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey_w.as_ptr(), 0, KEY_READ, &mut hkey) == 0 {
                            let val_name: Vec<u16> = "EDID".encode_utf16().chain(std::iter::once(0)).collect();
                            let mut data = vec![0u8; 1024];
                            let mut size = data.len() as u32;
                            let mut val_type = 0u32;
                            let res = RegQueryValueExW(
                                hkey,
                                val_name.as_ptr(),
                                std::ptr::null_mut(),
                                &mut val_type,
                                data.as_mut_ptr(),
                                &mut size,
                            );
                            RegCloseKey(hkey);

                            // REG_BINARY == 3
                            if res == 0 && val_type == 3 && size >= 128 {
                                data.truncate(size as usize);
                                if let Some(model) = parse_edid_model(&data) {
                                    if hw_id.starts_with("ACR") && !model.to_lowercase().starts_with("acer") {
                                        return format!("Acer {}", model);
                                    } else {
                                        return model;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        fallback.to_string()
    }

    impl MonitorSet {
        pub fn enumerate() -> Result<Self, String> {
            let mut hmonitors: Vec<HMONITOR> = Vec::new();
            unsafe {
                if EnumDisplayMonitors(ptr::null_mut(), ptr::null(), Some(enum_proc), &mut hmonitors as *mut _ as isize) == 0 {
                    return Err(format!("EnumDisplayMonitors failed: {}", last_error()));
                }
            }

            // Construct MonitorSet early so Drop releases already-acquired handles on partial failure.
            let mut set = Self {
                monitors: Vec::new(),
                handle_groups: Vec::new(),
            };

            for hmonitor in hmonitors {
                unsafe {
                    let mut count = 0u32;
                    if GetNumberOfPhysicalMonitorsFromHMONITOR(hmonitor, &mut count) == 0 {
                        return Err(format!("GetNumberOfPhysicalMonitorsFromHMONITOR failed: {}", last_error()));
                    }
                    if count == 0 {
                        continue;
                    }
                    let mut phys = vec![PHYSICAL_MONITOR::default(); count as usize];
                    if GetPhysicalMonitorsFromHMONITOR(hmonitor, count, phys.as_mut_ptr()) == 0 {
                        return Err(format!("GetPhysicalMonitorsFromHMONITOR failed: {}", last_error()));
                    }
                    for p in &phys {
                        let mut mon = Monitor {
                            hphysical: p.hPhysicalMonitor,
                            description: String::new(),
                            capabilities: MonitorCapabilities::default(),
                        };
                        let usable = mon.get_vcp(0x10).is_ok() || mon.get_vcp(0xDF).is_ok();
                        if usable {
                            let generic_desc = wide_to_string(&p.szPhysicalMonitorDescription);
                            mon.description = get_real_monitor_name(hmonitor, &generic_desc);
                            set.monitors.push(mon);
                        }
                    }
                    set.handle_groups.push(phys);
                }
            }

            if set.monitors.is_empty() {
                Err("No DDC/CI monitors found".to_string())
            } else {
                Ok(set)
            }
        }

        pub fn print_list(&self) {
            if self.monitors.is_empty() {
                println!("No physical monitors found.");
                return;
            }
            for (i, m) in self.monitors.iter().enumerate() {
                println!("[{i}] {}", m.description);
            }
        }

        pub fn print_list_json(&self) {
            let items: Vec<serde_json::Value> = self
                .monitors
                .iter()
                .enumerate()
                .map(|(i, m)| serde_json::json!({ "index": i, "description": m.description }))
                .collect();
            println!(
                "{}",
                serde_json::to_string_pretty(&items).unwrap_or_else(|_| "[]".to_string())
            );
        }

        pub fn pick_mut(&mut self, idx: Option<usize>) -> Result<&mut Monitor, String> {
            let idx = idx.unwrap_or(0);
            let len = self.monitors.len();
            self.monitors
                .get_mut(idx)
                .ok_or_else(|| format!("Monitor index {idx} out of range (0..{})", len.saturating_sub(1)))
        }

        pub fn monitors_mut(&mut self) -> &mut [Monitor] {
            &mut self.monitors
        }

        pub fn pick_mut_by_specifier(&mut self, spec: Option<&str>) -> Result<&mut Monitor, String> {
            let Some(spec) = spec else {
                return self.pick_mut(Some(0));
            };

            if let Ok(idx) = spec.parse::<usize>() {
                return self.pick_mut(Some(idx));
            }

            let spec_lower = spec.to_lowercase();
            let matches: Vec<usize> = self.monitors
                .iter()
                .enumerate()
                .filter(|(_, m)| m.description.to_lowercase().contains(&spec_lower))
                .map(|(i, _)| i)
                .collect();

            if matches.is_empty() {
                Err(format!("No monitor description matching '{spec}'. Use 'acer_monitor_cli list' to see available monitors."))
            } else {
                Ok(&mut self.monitors[matches[0]])
            }
        }
    }

    impl Drop for MonitorSet {
        fn drop(&mut self) {
            let _guard = DDC_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
            unsafe {
                for mut group in self.handle_groups.drain(..) {
                    if !group.is_empty() {
                        let _ = DestroyPhysicalMonitors(group.len() as u32, group.as_mut_ptr());
                    }
                }
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::{apply_feature_flags, parse_vcp_codes, MonitorCapabilities};
    use std::process::Command;

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum MacBackend {
        M1ddc,
        Ddcctl,
    }

    pub struct Monitor {
        pub description: String,
        pub capabilities: MonitorCapabilities,
        display_idx: usize,
        backend: MacBackend,
    }

    pub struct MonitorSet {
        monitors: Vec<Monitor>,
    }

    fn has_cmd(name: &str) -> bool {
        Command::new("which")
            .arg(name)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    fn m1ddc_feature(code: u8) -> Option<&'static str> {
        match code {
            0x10 => Some("luminance"),
            0x12 => Some("contrast"),
            0x62 => Some("volume"),
            0x8D => Some("mute"),
            0x60 => Some("input"),
            0x16 => Some("red"),
            0x18 => Some("green"),
            0x1A => Some("blue"),
            0xD6 => Some("standby"),
            _ => None,
        }
    }

    fn ddcctl_flag(code: u8) -> Option<&'static str> {
        match code {
            0x10 => Some("-b"),
            0x12 => Some("-c"),
            0x62 => Some("-v"),
            0x8D => Some("-m"),
            0x60 => Some("-i"),
            0x16 => Some("-rg"),
            0x18 => Some("-gg"),
            0x1A => Some("-bg"),
            0xD6 => Some("-p"),
            _ => None,
        }
    }

    impl Monitor {
        pub fn set_vcp(&mut self, code: u8, value: u32) -> Result<(), String> {
            match self.backend {
                MacBackend::M1ddc => {
                    let feat = m1ddc_feature(code).ok_or_else(|| {
                        format!("VCP 0x{code:02X} is not supported by m1ddc on macOS")
                    })?;
                    let out = Command::new("m1ddc")
                        .args(["display", &self.display_idx.to_string(), "set", feat, &value.to_string()])
                        .output()
                        .map_err(|e| format!("Failed to run m1ddc: {e}"))?;
                    if out.status.success() {
                        Ok(())
                    } else {
                        Err(format!("m1ddc set {feat} failed: {}", String::from_utf8_lossy(&out.stderr).trim()))
                    }
                }
                MacBackend::Ddcctl => {
                    let flag = ddcctl_flag(code).ok_or_else(|| {
                        format!("VCP 0x{code:02X} is not supported by ddcctl on macOS")
                    })?;
                    let out = Command::new("ddcctl")
                        .args(["-d", &self.display_idx.to_string(), flag, &value.to_string()])
                        .output()
                        .map_err(|e| format!("Failed to run ddcctl: {e}"))?;
                    if out.status.success() {
                        Ok(())
                    } else {
                        Err(format!("ddcctl {flag} failed: {}", String::from_utf8_lossy(&out.stderr).trim()))
                    }
                }
            }
        }

        pub fn get_vcp(&mut self, code: u8) -> Result<(u32, u32), String> {
            match self.backend {
                MacBackend::M1ddc => {
                    let feat = m1ddc_feature(code).ok_or_else(|| {
                        format!("VCP 0x{code:02X} is not supported by m1ddc on macOS")
                    })?;
                    let out = Command::new("m1ddc")
                        .args(["display", &self.display_idx.to_string(), "get", feat])
                        .output()
                        .map_err(|e| format!("Failed to run m1ddc: {e}"))?;
                    if !out.status.success() {
                        return Err(format!("m1ddc get {feat} failed"));
                    }
                    let txt = String::from_utf8_lossy(&out.stdout);
                    let cur = txt
                        .split_whitespace()
                        .filter_map(|w| w.parse::<u32>().ok())
                        .next()
                        .ok_or_else(|| format!("Unexpected m1ddc output: {}", txt.trim()))?;
                    Ok((cur, 100))
                }
                MacBackend::Ddcctl => {
                    let flag = ddcctl_flag(code).ok_or_else(|| {
                        format!("VCP 0x{code:02X} is not supported by ddcctl on macOS")
                    })?;
                    let out = Command::new("ddcctl")
                        .args(["-d", &self.display_idx.to_string(), flag, "?"])
                        .output()
                        .map_err(|e| format!("Failed to run ddcctl: {e}"))?;
                    if !out.status.success() {
                        return Err(format!("ddcctl get {flag} failed"));
                    }
                    let txt = String::from_utf8_lossy(&out.stdout);
                    // ddcctl typically prints "current: X, max: Y"
                    let mut cur = None;
                    let mut max = 100u32;
                    for line in txt.lines() {
                        if let Some(rest) = line.split("current:").nth(1) {
                            cur = rest.split(|c: char| !c.is_ascii_digit()).find(|s| !s.is_empty()).and_then(|s| s.parse::<u32>().ok());
                        }
                        if let Some(rest) = line.split("max:").nth(1) {
                            if let Some(m) = rest.split(|c: char| !c.is_ascii_digit()).find(|s| !s.is_empty()).and_then(|s| s.parse::<u32>().ok()) {
                                max = m;
                            }
                        }
                    }
                    let cur = cur.ok_or_else(|| format!("Unexpected ddcctl output: {}", txt.trim()))?;
                    Ok((cur, max))
                }
            }
        }

        pub fn supports_banked(&mut self, bank: u8, selector: u32) -> bool {
            let data = match bank {
                0xE0 => 0xE1,
                0xE7 => 0xE8,
                0xE9 => 0xEA,
                _ => return false,
            };
            super::with_bank_lock(|| {
                if self.set_vcp(bank, selector).is_err() {
                    return false;
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
                self.get_vcp(data).is_ok()
            })
        }

        pub fn update_capabilities(&mut self) -> Result<(), String> {
            let mut codes = std::collections::BTreeSet::new();
            for code in [0x10u8, 0x12, 0x60, 0x62, 0x8D, 0xD6, 0xE2, 0xE5, 0xEA] {
                if self.get_vcp(code).is_ok() {
                    codes.insert(code);
                }
            }
            self.capabilities.raw_capabilities = format!(
                "vcp({})",
                codes.iter().map(|c| format!("{c:02X}")).collect::<Vec<_>>().join(" ")
            );
            self.capabilities.vcp_codes = codes;
            let has_d6 = self.get_vcp(0xD6).is_ok();
            let has_e0_keylock = self.supports_banked(0xE0, 0x00);
            let has_e0_powerkey = self.supports_banked(0xE0, 0x01);
            let has_e0_indicator = self.supports_banked(0xE0, 0x02);
            let has_e0_refresh = self.supports_banked(0xE0, 0x05);
            let has_e0_od = self.supports_banked(0xE0, 0x04);
            let has_e0_aim = self.supports_banked(0xE0, 0x06);
            let has_e7_bluelight = self.supports_banked(0xE7, 0x00);
            let has_e7_gamma = self.supports_banked(0xE7, 0x01);
            let has_e7_colortemp = self.supports_banked(0xE7, 0x02);
            let has_e2 = self.get_vcp(0xE2).is_ok();
            let has_e9 = self.supports_banked(0xE9, 0x00);
            let has_e5 = self.get_vcp(0xE5).is_ok();
            let _ = parse_vcp_codes("");
            apply_feature_flags(
                &mut self.capabilities,
                has_d6,
                has_e0_keylock,
                has_e0_powerkey,
                has_e0_indicator,
                has_e0_refresh,
                has_e0_od,
                has_e0_aim,
                has_e7_bluelight,
                has_e7_gamma,
                has_e7_colortemp,
                has_e2,
                has_e9,
                has_e5,
            );
            Ok(())
        }
    }

    impl MonitorSet {
        pub fn enumerate() -> Result<Self, String> {
            let backend = if has_cmd("m1ddc") {
                MacBackend::M1ddc
            } else if has_cmd("ddcctl") {
                MacBackend::Ddcctl
            } else {
                return Err("macOS DDC/CI requires 'm1ddc' (Apple Silicon: brew install m1ddc) or 'ddcctl' (Intel: brew install ddcctl)".to_string());
            };

            let mut monitors = Vec::new();
            if backend == MacBackend::M1ddc {
                if let Ok(out) = Command::new("m1ddc").args(["display", "list"]).output() {
                    let txt = String::from_utf8_lossy(&out.stdout);
                    for (fallback_idx, line) in txt.lines().enumerate() {
                        let trimmed = line.trim();
                        if trimmed.is_empty() {
                            continue;
                        }
                        // Expected format: "[1] Dell U2723QE (UUID)" or "1 - Name"
                        let explicit_id = trimmed
                            .trim_start_matches('[')
                            .split(|c: char| !c.is_ascii_digit())
                            .next()
                            .and_then(|s| s.parse::<usize>().ok());
                        let Some(display_idx) = explicit_id.or(Some(fallback_idx + 1)) else {
                            continue;
                        };
                        let mut mon = Monitor {
                            description: trimmed.to_string(),
                            capabilities: MonitorCapabilities::default(),
                            display_idx,
                            backend,
                        };
                        if mon.get_vcp(0x10).is_ok() {
                            monitors.push(mon);
                        }
                    }
                }
            } else {
                for display_idx in 1..=8 {
                    let mut mon = Monitor {
                        description: format!("External Display {display_idx}"),
                        capabilities: MonitorCapabilities::default(),
                        display_idx,
                        backend,
                    };
                    if mon.get_vcp(0x10).is_ok() {
                        monitors.push(mon);
                    }
                }
            }

            if monitors.is_empty() {
                Err("No DDC/CI monitors found on macOS".to_string())
            } else {
                Ok(Self { monitors })
            }
        }

        pub fn print_list(&self) {
            for (i, m) in self.monitors.iter().enumerate() {
                println!("[{i}] {}", m.description);
            }
        }

        pub fn print_list_json(&self) {
            let items: Vec<String> = self
                .monitors
                .iter()
                .enumerate()
                .map(|(i, m)| {
                    let desc_escaped = m.description.replace('"', "\\\"");
                    format!("  {{\"index\": {i}, \"description\": \"{desc_escaped}\"}}")
                })
                .collect();
            println!("[\n{}\n]", items.join(",\n"));
        }

        pub fn pick_mut(&mut self, idx: Option<usize>) -> Result<&mut Monitor, String> {
            let idx = idx.unwrap_or(0);
            let len = self.monitors.len();
            self.monitors
                .get_mut(idx)
                .ok_or_else(|| format!("Monitor index {idx} out of range (0..{})", len.saturating_sub(1)))
        }

        pub fn monitors_mut(&mut self) -> &mut [Monitor] {
            &mut self.monitors
        }

        pub fn pick_mut_by_specifier(&mut self, spec: Option<&str>) -> Result<&mut Monitor, String> {
            let Some(spec) = spec else {
                return self.pick_mut(Some(0));
            };

            if let Ok(idx) = spec.parse::<usize>() {
                return self.pick_mut(Some(idx));
            }

            let spec_lower = spec.to_lowercase();
            let matches: Vec<usize> = self.monitors
                .iter()
                .enumerate()
                .filter(|(_, m)| m.description.to_lowercase().contains(&spec_lower))
                .map(|(i, _)| i)
                .collect();

            if matches.is_empty() {
                Err(format!("No monitor description matching '{spec}'. Use 'acer_monitor_cli list' to see available monitors."))
            } else {
                Ok(&mut self.monitors[matches[0]])
            }
        }
    }
}

#[cfg(target_os = "linux")]
pub use platform::{Monitor, MonitorSet};
#[cfg(target_os = "macos")]
pub use platform::{Monitor, MonitorSet};
#[cfg(windows)]
pub use platform::{Monitor, MonitorSet};

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
compile_error!("This project currently supports only Linux, macOS, and Windows");

#[cfg(test)]
mod tests {
    use super::parse_vcp_codes;

    #[test]
    fn parse_vcp_codes_handles_nested_parens_and_case() {
        let caps = "(prot(monitor)type(lcd)VCP(02 04 10 14(01 05 06 08 0B) 60(0F 11) D6(01 05) E2))";
        let codes = parse_vcp_codes(caps);
        for expected in [0x02u8, 0x04, 0x10, 0x14, 0x60, 0xD6, 0xE2] {
            assert!(codes.contains(&expected), "missing 0x{expected:02X}");
        }
        // Nested option values must not be added as VCP codes
        for bogus in [0x01u8, 0x05, 0x06, 0x08, 0x0B, 0x0F, 0x11] {
            assert!(!codes.contains(&bogus), "unexpected nested value 0x{bogus:02X}");
        }
    }
}

