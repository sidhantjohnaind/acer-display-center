use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::SystemTime;

pub const APP_MODE_OPTIONS: &[&str] = &[
    "Action",
    "Racing",
    "Sports",
    "Standard",
    "ECO",
    "Graphics",
    "HDR",
    "User",
];

pub const APP_EXIT_OPTIONS: &[&str] = &[
    "Keep",
    "Previous",
    "Action",
    "Racing",
    "Sports",
    "Standard",
    "ECO",
    "Graphics",
    "HDR",
    "User",
];

pub fn mode_to_preset_cmd(mode: &str) -> &'static str {
    match mode.trim().to_ascii_lowercase().as_str() {
        "action" | "gaming" => "action",
        "racing" => "racing",
        "sports" => "sports",
        "standard" | "normal" => "standard",
        "eco" => "eco",
        "graphics" | "srgb" => "graphics",
        "hdr" | "hdr400" | "hdr game" => "hdr",
        "user" => "user",
        _ => "standard",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppModeRule {
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub exe_name: String,
    #[serde(default)]
    pub exe_path: Option<String>,
    pub mode: String,
    #[serde(default = "default_on_exit")]
    pub on_exit: String,
    #[serde(default)]
    pub brightness: Option<u32>,
    #[serde(default)]
    pub bluelight: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActiveAppRuleStatus {
    pub exe_name: String,
    pub mode: String,
}

impl ActiveAppRuleStatus {
    pub fn status_path() -> PathBuf {
        AppRulesConfig::config_path()
            .parent()
            .map(|p| p.join("active_app_rule.json"))
            .unwrap_or_else(|| PathBuf::from("active_app_rule.json"))
    }

    pub fn load() -> Option<Self> {
        let data = std::fs::read_to_string(Self::status_path()).ok()?;
        serde_json::from_str(&data).ok()
    }

    pub fn save(&self) {
        if let Ok(json) = serde_json::to_string(self) {
            let p = Self::status_path();
            let tmp = p.with_extension(format!("json.tmp.{}", std::process::id()));
            if std::fs::write(&tmp, json).is_ok() {
                if std::fs::rename(&tmp, &p).is_err() {
                    let _ = std::fs::remove_file(&tmp);
                }
            }
        }
    }

    pub fn clear() {
        let _ = std::fs::remove_file(Self::status_path());
    }
}

fn default_true() -> bool {
    true
}

fn default_on_exit() -> String {
    "Keep".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppRulesConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub rules: Vec<AppModeRule>,
}

impl Default for AppRulesConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            rules: Vec::new(),
        }
    }
}

impl AppRulesConfig {
    pub fn config_path() -> PathBuf {
        #[cfg(windows)]
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let p = PathBuf::from(local)
                .join("Programs")
                .join("acer_monitor_cli")
                .join("app_rules.json");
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
                let p = cfg_dir.join("acer_monitor_cli").join("app_rules.json");
                if let Some(parent) = p.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                return p;
            }
        }
        PathBuf::from("app_rules.json")
    }

    pub fn config_mtime() -> Option<SystemTime> {
        std::fs::metadata(Self::config_path())
            .ok()
            .and_then(|m| m.modified().ok())
    }

    pub fn load_checked() -> Result<Self, String> {
        let p = Self::config_path();
        match std::fs::read_to_string(&p) {
            Ok(data) => serde_json::from_str::<Self>(&data)
                .map_err(|e| format!("Failed to parse '{}': {e}", p.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("Failed to read '{}': {e}", p.display())),
        }
    }

    pub fn load() -> Self {
        Self::load_checked().unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let p = Self::config_path();
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize app rules: {e}"))?;
        let tmp = p.with_extension(format!("json.tmp.{}", std::process::id()));
        std::fs::write(&tmp, json)
            .map_err(|e| format!("Failed to write {}: {e}", tmp.display()))?;
        if let Err(e) = std::fs::rename(&tmp, &p) {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("Failed to replace {}: {e}", p.display()));
        }
        Ok(())
    }
}

/// Normalizes a user-provided executable path or name into `(exe_name, Option<full_path>)`.
pub fn normalize_exe_input(raw: &str) -> Option<(String, Option<String>)> {
    let trimmed = raw.trim().trim_matches('"');
    if trimmed.is_empty() {
        return None;
    }
    let has_sep = trimmed.contains('\\') || trimmed.contains('/');
    let file_name = trimmed
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    if file_name.is_empty() || file_name.ends_with(':') {
        return None;
    }
    #[cfg(windows)]
    let exe_name = if !file_name.contains('.') {
        format!("{file_name}.exe")
    } else {
        file_name
    };
    #[cfg(target_os = "macos")]
    let exe_name = file_name
        .strip_suffix(".app")
        .unwrap_or(&file_name)
        .to_string();
    #[cfg(not(any(windows, target_os = "macos")))]
    let exe_name = file_name;

    let exe_path = if has_sep {
        Some(trimmed.to_string())
    } else {
        None
    };
    Some((exe_name, exe_path))
}

#[derive(Debug, Clone)]
pub struct RunningAppInfo {
    pub exe_name: String,
    pub exe_path: Option<String>,
    pub window_title: String,
}

/// Fast snapshot of all running process executable names (lowercased).
pub fn snapshot_running_exes() -> HashSet<String> {
    let mut set = HashSet::new();
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        };

        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap == 0 as _ {
            return set;
        }

        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                if len > 0 {
                    let name = String::from_utf16_lossy(&entry.szExeFile[..len]).to_ascii_lowercase();
                    set.insert(name);
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(out) = std::process::Command::new("ps")
            .args(["-Ao", "comm="])
            .output()
        {
            let txt = String::from_utf8_lossy(&out.stdout);
            for line in txt.lines() {
                let raw = line.trim();
                if raw.is_empty() {
                    continue;
                }
                let base = std::path::Path::new(raw)
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| raw.to_string())
                    .to_ascii_lowercase();
                if !base.is_empty() {
                    set.insert(base);
                }
            }
        }
    }

    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        if let Ok(entries) = std::fs::read_dir("/proc") {
            for ent in entries.flatten() {
                let name = ent.file_name();
                if name.to_string_lossy().chars().all(|c| c.is_ascii_digit()) {
                    let p = ent.path();
                    // Prefer /proc/<pid>/exe to avoid the 15-byte /proc/<pid>/comm truncation
                    if let Ok(target) = std::fs::read_link(p.join("exe")) {
                        let s = target.to_string_lossy();
                        let cleaned = s.strip_suffix(" (deleted)").unwrap_or(&s);
                        if let Some(base) = std::path::Path::new(cleaned).file_name() {
                            let b = base.to_string_lossy().to_ascii_lowercase();
                            if !b.is_empty() {
                                set.insert(b);
                                set.insert(cleaned.to_ascii_lowercase());
                                continue;
                            }
                        }
                    }
                    if let Ok(cmdline) = std::fs::read(p.join("cmdline")) {
                        if let Some(first) = cmdline.split(|&b| b == 0).next().filter(|s| !s.is_empty()) {
                            let arg0 = String::from_utf8_lossy(first);
                            if let Some(base) = arg0.rsplit('/').next().filter(|s| !s.is_empty()) {
                                set.insert(base.to_ascii_lowercase());
                                if arg0.contains('/') {
                                    set.insert(arg0.to_ascii_lowercase());
                                }
                                continue;
                            }
                        }
                    }
                    if let Ok(comm) = std::fs::read_to_string(p.join("comm")) {
                        let c = comm.trim().to_ascii_lowercase();
                        if !c.is_empty() {
                            set.insert(c);
                        }
                    }
                }
            }
        }
    }

    set
}

/// Lists user-facing visible windows with their executable name & path for quick selection.
pub fn list_visible_running_apps() -> Vec<RunningAppInfo> {
    let mut results = Vec::new();
    #[cfg(windows)]
    unsafe {
        use std::collections::HashMap;
        use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM};
        use windows_sys::Win32::System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
            IsWindowVisible,
        };

        struct EnumCtx {
            seen_exes: HashMap<String, RunningAppInfo>,
        }

        unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> i32 {
            if IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            let title_len = GetWindowTextLengthW(hwnd);
            if title_len <= 0 {
                return 1;
            }
            let mut title_buf = vec![0u16; (title_len as usize) + 1];
            let actual_len = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
            if actual_len <= 0 {
                return 1;
            }
            let title_slice_len = (actual_len as usize).min(title_buf.len());
            let title = String::from_utf16_lossy(&title_buf[..title_slice_len]).trim().to_string();
            if title.is_empty() {
                return 1;
            }

            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == 0 {
                return 1;
            }

            let hproc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if hproc == 0 as _ {
                return 1;
            }

            let mut path_buf = vec![0u16; 1024];
            let mut path_len = path_buf.len() as u32;
            let ok = QueryFullProcessImageNameW(hproc, 0, path_buf.as_mut_ptr(), &mut path_len);
            CloseHandle(hproc);

            if ok == 0 || path_len == 0 {
                return 1;
            }
            let path_slice_len = (path_len as usize).min(path_buf.len());
            let full_path = String::from_utf16_lossy(&path_buf[..path_slice_len]);
            let exe_name = std::path::Path::new(&full_path)
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            if exe_name.is_empty() {
                return 1;
            }
            let lower = exe_name.to_ascii_lowercase();
            if matches!(
                lower.as_str(),
                "acer_display_center.exe"
                    | "amctl.exe"
                    | "acer_monitor_cli.exe"
                    | "applicationframehost.exe"
                    | "textinputhost.exe"
                    | "shellexperiencehost.exe"
                    | "searchhost.exe"
                    | "systemsettings.exe"
                    | "explorer.exe"
            ) {
                return 1;
            }

            let ctx = &mut *(lparam as *mut EnumCtx);
            ctx.seen_exes.entry(lower).or_insert(RunningAppInfo {
                exe_name,
                exe_path: Some(full_path),
                window_title: title,
            });
            1
        }

        let mut ctx = EnumCtx {
            seen_exes: HashMap::new(),
        };
        EnumWindows(Some(enum_proc), &mut ctx as *mut EnumCtx as LPARAM);
        results.extend(ctx.seen_exes.into_values());
        results.sort_by(|a, b| a.exe_name.to_ascii_lowercase().cmp(&b.exe_name.to_ascii_lowercase()));
    }

    #[cfg(target_os = "macos")]
    {
        let script = r#"
tell application "System Events"
    set names to name of every process whose background only is false
end tell
set AppleScript's text item delimiters to linefeed
return names as text
"#;
        if let Ok(out) = std::process::Command::new("osascript")
            .args(["-e", script])
            .output()
        {
            if out.status.success() {
                let txt = String::from_utf8_lossy(&out.stdout);
                let mut seen = HashSet::new();
                for item in txt.lines() {
                    let name = item.trim();
                    if !name.is_empty() && seen.insert(name.to_ascii_lowercase()) {
                        results.push(RunningAppInfo {
                            exe_name: name.to_string(),
                            exe_path: None,
                            window_title: name.to_string(),
                        });
                    }
                }
                results.sort_by(|a, b| a.exe_name.to_ascii_lowercase().cmp(&b.exe_name.to_ascii_lowercase()));
            }
        }
    }

    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let mut seen = HashSet::new();
        if let Ok(entries) = std::fs::read_dir("/proc") {
            for ent in entries.flatten() {
                if !ent.file_name().to_string_lossy().chars().all(|c| c.is_ascii_digit()) {
                    continue;
                }
                let Ok(target) = std::fs::read_link(ent.path().join("exe")) else {
                    continue; // Skip kernel threads and unreadable system daemons
                };
                let raw_path = target.to_string_lossy();
                let cleaned_path = raw_path.strip_suffix(" (deleted)").unwrap_or(&raw_path);
                let Some(base) = std::path::Path::new(cleaned_path).file_name() else {
                    continue;
                };
                let exe_name = base.to_string_lossy().to_string();
                let lower = exe_name.to_ascii_lowercase();
                if lower.is_empty()
                    || matches!(
                        lower.as_str(),
                        "acer_monitor_cli"
                            | "acer_display_center"
                            | "amctl"
                            | "amc"
                            | "systemd"
                            | "dbus-daemon"
                            | "dbus-broker"
                            | "pipewire"
                            | "wireplumber"
                            | "pulseaudio"
                            | "xdg-desktop-portal"
                            | "sh"
                            | "bash"
                            | "zsh"
                            | "fish"
                    )
                {
                    continue;
                }
                if seen.insert(lower) {
                    results.push(RunningAppInfo {
                        exe_name,
                        exe_path: Some(cleaned_path.to_string()),
                        window_title: cleaned_path.to_string(),
                    });
                }
            }
        }
        results.sort_by(|a, b| a.exe_name.to_ascii_lowercase().cmp(&b.exe_name.to_ascii_lowercase()));
    }

    results
}

/// Opens a native OS file picker to select an executable.
pub fn browse_exe_dialog() -> Option<String> {
    #[cfg(windows)]
    unsafe {
        #[repr(C)]
        struct OPENFILENAMEW {
            l_struct_size: u32,
            hwnd_owner: isize,
            h_instance: isize,
            lpstr_filter: *const u16,
            lpstr_custom_filter: *mut u16,
            n_max_custom_filter: u32,
            n_filter_index: u32,
            lpstr_file: *mut u16,
            n_max_file: u32,
            lpstr_file_title: *mut u16,
            n_max_file_title: u32,
            lpstr_initial_dir: *const u16,
            lpstr_title: *const u16,
            flags: u32,
            n_file_offset: u16,
            n_file_extension: u16,
            lpstr_def_ext: *const u16,
            l_cust_data: isize,
            lpfn_hook: isize,
            lp_template_name: *const u16,
            pv_reserved: *mut std::ffi::c_void,
            dw_reserved: u32,
            flags_ex: u32,
        }

        #[link(name = "comdlg32")]
        extern "system" {
            fn GetOpenFileNameW(lpofn: *mut OPENFILENAMEW) -> i32;
        }

        let filter: Vec<u16> = "Executables (*.exe)\0*.exe\0All Files (*.*)\0*.*\0\0"
            .encode_utf16()
            .collect();
        let title: Vec<u16> = "Select Executable for Auto-Mode Rule\0"
            .encode_utf16()
            .collect();
        let mut file_buf = vec![0u16; 1024];

        const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
        const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
        const OFN_NOCHANGEDIR: u32 = 0x0000_0008;

        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.l_struct_size = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.lpstr_filter = filter.as_ptr();
        ofn.n_filter_index = 1;
        ofn.lpstr_file = file_buf.as_mut_ptr();
        ofn.n_max_file = file_buf.len() as u32;
        ofn.lpstr_title = title.as_ptr();
        ofn.flags = OFN_PATHMUSTEXIST | OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR;

        if GetOpenFileNameW(&mut ofn) != 0 {
            let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
            if len > 0 {
                return Some(String::from_utf16_lossy(&file_buf[..len]));
            }
        }
        None
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(out) = std::process::Command::new("osascript")
            .args(["-e", "POSIX path of (choose file with prompt \"Select Application\")"])
            .output()
        {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().trim_end_matches('/').to_string();
                if !s.is_empty() {
                    return Some(s);
                }
            }
        }
        None
    }

    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        if let Ok(out) = std::process::Command::new("zenity")
            .args(["--file-selection", "--title=Select Executable"])
            .output()
        {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !s.is_empty() {
                    return Some(s);
                }
            }
        }
        None
    }
}

fn resolve_target_monitor_idx() -> Option<usize> {
    let mut set = crate::monitor::MonitorSet::enumerate().ok()?;
    let list = set.monitors_mut();
    if list.is_empty() {
        return None;
    }
    Some(
        list.iter()
            .position(|m| {
                let desc = m.description.to_ascii_lowercase();
                desc.contains("acer") || desc.contains("vg271") || desc.contains("nitro")
            })
            .unwrap_or(0),
    )
}

fn detect_current_mode_name(target_idx: Option<usize>) -> Option<String> {
    if crate::hdr::get_os_hdr() {
        return Some("HDR".to_string());
    }
    if let Ok(mut set) = crate::monitor::MonitorSet::enumerate() {
        let idx = target_idx.unwrap_or(0);
        if let Some(mon) = set.monitors_mut().get_mut(idx) {
            if let Ok((dm, _)) = mon.get_vcp(0xE2) {
                let name = match dm {
                    0 => "User",
                    1 => "Standard",
                    2 => "ECO",
                    3 => "Graphics",
                    5 => "Action",
                    6 => "Racing",
                    7 => "Sports",
                    11 => "HDR",
                    _ => "Standard",
                };
                return Some(name.to_string());
            }
        }
    }
    None
}

pub fn apply_mode_name(mode: &str, target_idx: Option<usize>) {
    let cmd = mode_to_preset_cmd(mode);
    let mut args = vec!["preset".to_string(), cmd.to_string()];
    if let Some(idx) = target_idx {
        args.push(idx.to_string());
    }
    let _ = crate::cli::dispatch_command(args);
}

pub fn apply_rule_overrides(brightness: Option<u32>, bluelight: Option<u32>, target_idx: Option<usize>, is_hdr: bool) {
    if brightness.is_none() && bluelight.is_none() {
        return;
    }
    std::thread::sleep(std::time::Duration::from_millis(250));
    if !is_hdr {
        if let Some(b) = brightness {
            let mut args = vec!["brightness".to_string(), b.min(100).to_string()];
            if let Some(idx) = target_idx {
                args.push(idx.to_string());
            }
            let _ = crate::cli::dispatch_command(args);
        }
    }
    if let Some(bl) = bluelight {
        let mut args = vec!["bluelight".to_string(), bl.min(4).to_string()];
        if let Some(idx) = target_idx {
            args.push(idx.to_string());
        }
        let _ = crate::cli::dispatch_command(args);
    }
}

fn rule_matches_snapshot(rule: &AppModeRule, snapshot: &HashSet<String>) -> bool {
    if let Some(path) = &rule.exe_path {
        let pl = path.trim().to_ascii_lowercase();
        if !pl.is_empty() && snapshot.contains(&pl) {
            return true;
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            if !pl.is_empty() {
                return false;
            }
        }
    }
    let key = rule.exe_name.trim().to_ascii_lowercase();
    !key.is_empty() && snapshot.contains(&key)
}

static WATCHER_STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn spawn_watcher_thread(exit_flag: Option<&'static std::sync::atomic::AtomicBool>) {
    use std::sync::atomic::Ordering;
    if WATCHER_STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        ActiveAppRuleStatus::clear();
        let mut cached_mtime = AppRulesConfig::config_mtime();
        let mut config = AppRulesConfig::load();
        let mut prev_running = snapshot_running_exes();
        let mut active_rules: Vec<(String, String)> = Vec::new();
        let mut pre_rule_mode: Option<String> = None;

        loop {
            std::thread::sleep(std::time::Duration::from_millis(1500));
            if let Some(flag) = exit_flag {
                if flag.load(Ordering::SeqCst) {
                    ActiveAppRuleStatus::clear();
                    WATCHER_STARTED.store(false, Ordering::SeqCst);
                    break;
                }
            }

            let mtime = AppRulesConfig::config_mtime();
            if mtime != cached_mtime {
                cached_mtime = mtime;
                // Keep previous config in memory on transient read/parse failure
                if let Ok(fresh) = AppRulesConfig::load_checked() {
                    config = fresh;
                }
            }

            if !config.enabled || config.rules.is_empty() {
                if !active_rules.is_empty() {
                    ActiveAppRuleStatus::clear();
                }
                active_rules.clear();
                pre_rule_mode = None;
                prev_running.clear();
                continue;
            }

            let current_running = snapshot_running_exes();
            if prev_running.is_empty() {
                prev_running = current_running;
                continue;
            }

            let target_idx = resolve_target_monitor_idx();

            // 1. Detect newly launched executables matching enabled rules
            for rule in &config.rules {
                if !rule.enabled {
                    continue;
                }
                let key = rule.exe_name.trim().to_ascii_lowercase();
                if key.is_empty() {
                    continue;
                }
                if rule_matches_snapshot(rule, &current_running) && !rule_matches_snapshot(rule, &prev_running) {
                    if active_rules.is_empty() {
                        pre_rule_mode = detect_current_mode_name(target_idx);
                    }
                    if !active_rules.iter().any(|(k, _)| k == &key) {
                        active_rules.push((key, rule.exe_name.clone()));
                    }
                    let is_hdr = mode_to_preset_cmd(&rule.mode) == "hdr";
                    apply_mode_name(&rule.mode, target_idx);
                    apply_rule_overrides(rule.brightness, rule.bluelight, target_idx, is_hdr);
                    ActiveAppRuleStatus {
                        exe_name: rule.exe_name.clone(),
                        mode: rule.mode.clone(),
                    }
                    .save();
                }
            }

            // 2. Detect exited executables that have an on_exit restore action
            let mut still_active = Vec::with_capacity(active_rules.len());
            let mut exited_rules = Vec::new();
            for (exe_key, exe_display) in active_rules.drain(..) {
                let matching_rule = config
                    .rules
                    .iter()
                    .find(|r| r.enabled && r.exe_name.trim().to_ascii_lowercase() == exe_key);
                let still_running = matching_rule
                    .map(|r| rule_matches_snapshot(r, &current_running))
                    .unwrap_or_else(|| current_running.contains(&exe_key));
                if still_running {
                    still_active.push((exe_key, exe_display));
                } else {
                    exited_rules.push(exe_key);
                }
            }
            active_rules = still_active;

            if !exited_rules.is_empty() {
                if let Some((last_key, _)) = active_rules.last() {
                    if let Some(rule) = config
                        .rules
                        .iter()
                        .find(|r| r.enabled && r.exe_name.trim().to_ascii_lowercase() == *last_key)
                    {
                        let is_hdr = mode_to_preset_cmd(&rule.mode) == "hdr";
                        apply_mode_name(&rule.mode, target_idx);
                        apply_rule_overrides(rule.brightness, rule.bluelight, target_idx, is_hdr);
                        ActiveAppRuleStatus {
                            exe_name: rule.exe_name.clone(),
                            mode: rule.mode.clone(),
                        }
                        .save();
                    }
                } else {
                    if let Some(last_exited_key) = exited_rules.last() {
                        if let Some(rule) = config
                            .rules
                            .iter()
                            .find(|r| r.enabled && r.exe_name.trim().to_ascii_lowercase() == *last_exited_key)
                        {
                            if rule.on_exit.eq_ignore_ascii_case("Previous") {
                                if let Some(prev) = pre_rule_mode.take() {
                                    apply_mode_name(&prev, target_idx);
                                }
                            } else if !rule.on_exit.eq_ignore_ascii_case("Keep") {
                                apply_mode_name(&rule.on_exit, target_idx);
                            }
                        }
                    }
                    pre_rule_mode = None;
                    ActiveAppRuleStatus::clear();
                }
            }
            prev_running = current_running;
        }
    });
}
