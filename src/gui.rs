use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};
use eframe::egui::{self, Color32, Margin, Pos2, Rect, Rounding, Stroke, Vec2};
use serde::{Deserialize, Serialize};

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Tab {
    Display,
    Gaming,
    Color,
    Auto,
    Tools,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccentTheme {
    CyberCyan,      // #38BDF8
    NitroCrimson,   // #F43F5E
    EmeraldMatrix,  // #10B981
    AmethystPurple, // #A855F7
    AmberSunset,    // #F59E0B
    StealthGray,    // #94A3B8
    SolarGold,      // #FACC15
    NeonPink,       // #EC4899
    MonochromeIce,  // #E2E8F0
}

fn default_gain() -> u32 { 50 }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedMonitorState {
    pub brightness: u32,
    pub contrast: u32,
    pub volume: u32,
    pub is_muted: bool,
    pub black_boost: u32,
    pub selected_preset: String,
    pub overdrive: u32,
    pub blue_light: u32,
    pub aimpoint: u32,
    pub hz_counter: bool,
    pub color_temp: String,
    pub gamma: String,
    pub color_space: String,
    pub selected_input: String,
    pub monitor_name: String,
    #[serde(default = "default_gain")]
    pub red_gain: u32,
    #[serde(default = "default_gain")]
    pub green_gain: u32,
    #[serde(default = "default_gain")]
    pub blue_gain: u32,
}

impl Default for CachedMonitorState {
    fn default() -> Self {
        Self {
            brightness: 80,
            contrast: 50,
            volume: 75,
            is_muted: false,
            black_boost: 5,
            selected_preset: "User".into(),
            overdrive: 1,
            blue_light: 0,
            aimpoint: 0,
            hz_counter: false,
            color_temp: "normal".into(),
            gamma: "22".into(),
            color_space: "sRGB".into(),
            selected_input: "DP".into(),
            monitor_name: "Acer VG271U M3".into(),
            red_gain: 50,
            green_gain: 50,
            blue_gain: 50,
        }
    }
}

#[cfg(windows)]
fn detect_monitor_refresh_rate() -> u32 {
    #[link(name = "user32")]
    extern "system" {
        fn EnumDisplaySettingsW(
            lpszDeviceName: *const u16,
            iModeNum: u32,
            lpDevMode: *mut std::ffi::c_void,
        ) -> i32;
    }
    #[repr(C)]
    #[allow(non_snake_case)]
    struct DevModeW {
        dmDeviceName: [u16; 32],
        dmSpecVersion: u16,
        dmDriverVersion: u16,
        dmSize: u16,
        dmDriverExtra: u16,
        dmFields: u32,
        dmPositionX: i32,
        dmPositionY: i32,
        dmDisplayOrientation: u32,
        dmDisplayFixedOutput: u32,
        dmColor: i16,
        dmDuplex: i16,
        dmYResolution: i16,
        dmTTOption: i16,
        dmCollate: i16,
        dmFormName: [u16; 32],
        dmLogPixels: u16,
        dmBitsPerPel: u32,
        dmPelsWidth: u32,
        dmPelsHeight: u32,
        dmDisplayFlags: u32,
        dmDisplayFrequency: u32,
        dmICMMethod: u32,
        dmICMIntent: u32,
        dmMediaType: u32,
        dmDitherType: u32,
        dmReserved1: u32,
        dmReserved2: u32,
        dmPanningWidth: u32,
        dmPanningHeight: u32,
    }

    unsafe {
        let mut dm: DevModeW = std::mem::zeroed();
        dm.dmSize = std::mem::size_of::<DevModeW>() as u16;
        const ENUM_CURRENT_SETTINGS: u32 = 0xFFFFFFFF;
        if EnumDisplaySettingsW(std::ptr::null(), ENUM_CURRENT_SETTINGS, &mut dm as *mut _ as *mut _) != 0 {
            if dm.dmDisplayFrequency >= 30 {
                return dm.dmDisplayFrequency;
            }
        }
    }
    144
}

#[cfg(not(windows))]
fn detect_monitor_refresh_rate() -> u32 {
    144
}

fn default_hdr_exit_preset() -> String {
    "standard".to_string()
}

fn default_ui_scale() -> f32 {
    1.0
}

pub const SDR_EXIT_PRESETS: &[(&str, &str)] = &[
    ("standard", "⚡ Standard"),
    ("eco", "🌱 ECO"),
    ("graphics", "🎨 Graphics"),
    ("action", "⚔ Action"),
    ("racing", "🏁 Racing"),
    ("sports", "⚽ Sports"),
    ("user", "👤 User"),
];

pub fn sdr_preset_label(cmd: &str) -> &'static str {
    SDR_EXIT_PRESETS
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(cmd))
        .map(|(_, label)| *label)
        .unwrap_or("⚡ Standard")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuiSettings {
    pub theme: AccentTheme,
    pub unified_hdr_bridge: bool,
    #[serde(default)]
    pub low_gpu_mode: bool,
    #[serde(default)]
    pub is_pinned: bool,
    #[serde(default = "default_hdr_exit_preset")]
    pub hdr_exit_preset: String,
    #[serde(default = "default_ui_scale")]
    pub ui_scale: f32,
    #[serde(default)]
    pub last_state: CachedMonitorState,
}

impl Default for GuiSettings {
    fn default() -> Self {
        Self {
            theme: AccentTheme::CyberCyan,
            unified_hdr_bridge: true,
            low_gpu_mode: false,
            is_pinned: false,
            hdr_exit_preset: default_hdr_exit_preset(),
            ui_scale: 1.0,
            last_state: CachedMonitorState::default(),
        }
    }
}

impl GuiSettings {
    pub fn config_path() -> PathBuf {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let p = PathBuf::from(local)
                .join("Programs")
                .join("acer_monitor_cli")
                .join("gui_settings.json");
            if let Some(parent) = p.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            p
        } else if let Ok(home) = std::env::var("HOME") {
            let config_dir = std::env::var("XDG_CONFIG_HOME")
                .ok()
                .map(PathBuf::from)
                .filter(|p| !p.as_os_str().is_empty() && p.is_absolute())
                .unwrap_or_else(|| PathBuf::from(home).join(".config"));
            let p = config_dir.join("acer_monitor_cli").join("gui_settings.json");
            if let Some(parent) = p.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            p
        } else {
            PathBuf::from("gui_settings.json")
        }
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        match std::fs::read_to_string(&path) {
            Ok(data) => match serde_json::from_str::<Self>(&data) {
                Ok(cfg) => cfg,
                Err(_) => Self::default(),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let def = Self::default();
                let _ = def.save();
                def
            }
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&path, json).map_err(|e| e.to_string())
    }
}

impl AccentTheme {
    pub const ALL: [AccentTheme; 9] = [
        AccentTheme::CyberCyan,
        AccentTheme::NitroCrimson,
        AccentTheme::EmeraldMatrix,
        AccentTheme::AmethystPurple,
        AccentTheme::AmberSunset,
        AccentTheme::StealthGray,
        AccentTheme::SolarGold,
        AccentTheme::NeonPink,
        AccentTheme::MonochromeIce,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Self::CyberCyan => "Cyber Cyan",
            Self::NitroCrimson => "Nitro Crimson",
            Self::EmeraldMatrix => "Emerald Green",
            Self::AmethystPurple => "Amethyst Violet",
            Self::AmberSunset => "Amber Sunset",
            Self::StealthGray => "Stealth Gray",
            Self::SolarGold => "Solar Gold",
            Self::NeonPink => "Neon Pink",
            Self::MonochromeIce => "Monochrome Ice",
        }
    }

    pub fn primary(&self) -> Color32 {
        match self {
            Self::CyberCyan => Color32::from_rgb(56, 189, 248),
            Self::NitroCrimson => Color32::from_rgb(244, 63, 94),
            Self::EmeraldMatrix => Color32::from_rgb(16, 185, 129),
            Self::AmethystPurple => Color32::from_rgb(168, 85, 247),
            Self::AmberSunset => Color32::from_rgb(245, 158, 11),
            Self::StealthGray => Color32::from_rgb(148, 163, 184),
            Self::SolarGold => Color32::from_rgb(250, 204, 21),
            Self::NeonPink => Color32::from_rgb(236, 72, 153),
            Self::MonochromeIce => Color32::from_rgb(226, 232, 240),
        }
    }

    /// Harmonious complementary / split-complementary accent for secondary controls
    pub fn secondary(&self) -> Color32 {
        match self {
            Self::CyberCyan => Color32::from_rgb(251, 146, 60),     // Warm Coral-Amber
            Self::NitroCrimson => Color32::from_rgb(34, 211, 238),  // Ice Cyan
            Self::EmeraldMatrix => Color32::from_rgb(167, 139, 250),// Lavender Violet
            Self::AmethystPurple => Color32::from_rgb(251, 191, 36),// Warm Gold
            Self::AmberSunset => Color32::from_rgb(56, 189, 248),   // Twilight Sky
            Self::StealthGray => Color32::from_rgb(56, 189, 248),   // Ice Blue
            Self::SolarGold => Color32::from_rgb(129, 140, 248),    // Royal Indigo
            Self::NeonPink => Color32::from_rgb(45, 212, 191),      // Electric Aqua
            Self::MonochromeIce => Color32::from_rgb(96, 165, 250), // Glacier Blue
        }
    }

    /// Harmonious tertiary accent for audio, badges & third-tier indicators
    pub fn tertiary(&self) -> Color32 {
        match self {
            Self::CyberCyan => Color32::from_rgb(129, 140, 248),    // Indigo
            Self::NitroCrimson => Color32::from_rgb(251, 191, 36),  // Racing Gold
            Self::EmeraldMatrix => Color32::from_rgb(56, 189, 248), // Sky Teal
            Self::AmethystPurple => Color32::from_rgb(45, 212, 191),// Mint Teal
            Self::AmberSunset => Color32::from_rgb(251, 113, 133),  // Sunset Rose
            Self::StealthGray => Color32::from_rgb(52, 211, 153),   // Muted Mint
            Self::SolarGold => Color32::from_rgb(251, 146, 60),     // Copper
            Self::NeonPink => Color32::from_rgb(129, 140, 248),     // Periwinkle
            Self::MonochromeIce => Color32::from_rgb(165, 180, 252),// Soft Periwinkle
        }
    }

    /// Deep theme-tinted canvas background
    pub fn canvas_bg(&self) -> Color32 {
        match self {
            Self::CyberCyan => Color32::from_rgb(9, 14, 22),
            Self::NitroCrimson => Color32::from_rgb(17, 10, 14),
            Self::EmeraldMatrix => Color32::from_rgb(8, 16, 13),
            Self::AmethystPurple => Color32::from_rgb(13, 10, 21),
            Self::AmberSunset => Color32::from_rgb(17, 13, 9),
            Self::StealthGray => Color32::from_rgb(12, 13, 16),
            Self::SolarGold => Color32::from_rgb(16, 14, 8),
            Self::NeonPink => Color32::from_rgb(17, 9, 17),
            Self::MonochromeIce => Color32::from_rgb(11, 14, 20),
        }
    }

    /// Elevated surface / card / rail background harmonized to the theme
    pub fn surface_bg(&self) -> Color32 {
        match self {
            Self::CyberCyan => Color32::from_rgb(15, 22, 34),
            Self::NitroCrimson => Color32::from_rgb(26, 15, 21),
            Self::EmeraldMatrix => Color32::from_rgb(13, 25, 20),
            Self::AmethystPurple => Color32::from_rgb(21, 16, 33),
            Self::AmberSunset => Color32::from_rgb(26, 20, 14),
            Self::StealthGray => Color32::from_rgb(20, 22, 27),
            Self::SolarGold => Color32::from_rgb(25, 22, 13),
            Self::NeonPink => Color32::from_rgb(26, 14, 26),
            Self::MonochromeIce => Color32::from_rgb(18, 23, 33),
        }
    }

    /// Subtle theme-tinted border color
    pub fn surface_border(&self) -> Color32 {
        match self {
            Self::CyberCyan => Color32::from_rgb(29, 43, 64),
            Self::NitroCrimson => Color32::from_rgb(52, 28, 39),
            Self::EmeraldMatrix => Color32::from_rgb(25, 50, 40),
            Self::AmethystPurple => Color32::from_rgb(42, 30, 66),
            Self::AmberSunset => Color32::from_rgb(52, 39, 25),
            Self::StealthGray => Color32::from_rgb(38, 42, 52),
            Self::SolarGold => Color32::from_rgb(50, 43, 24),
            Self::NeonPink => Color32::from_rgb(52, 27, 52),
            Self::MonochromeIce => Color32::from_rgb(36, 46, 65),
        }
    }

    pub fn badge_bg(&self) -> Color32 {
        match self {
            Self::CyberCyan => Color32::from_rgb(14, 40, 58),
            Self::NitroCrimson => Color32::from_rgb(56, 16, 26),
            Self::EmeraldMatrix => Color32::from_rgb(12, 46, 32),
            Self::AmethystPurple => Color32::from_rgb(44, 18, 62),
            Self::AmberSunset => Color32::from_rgb(54, 36, 12),
            Self::StealthGray => Color32::from_rgb(36, 42, 54),
            Self::SolarGold => Color32::from_rgb(52, 42, 12),
            Self::NeonPink => Color32::from_rgb(56, 16, 38),
            Self::MonochromeIce => Color32::from_rgb(34, 40, 52),
        }
    }

    /// Theme-harmonized high-contrast primary text color
    pub fn text_primary(&self) -> Color32 {
        match self {
            Self::CyberCyan => Color32::from_rgb(236, 248, 255),
            Self::NitroCrimson => Color32::from_rgb(255, 240, 244),
            Self::EmeraldMatrix => Color32::from_rgb(236, 253, 245),
            Self::AmethystPurple => Color32::from_rgb(245, 238, 255),
            Self::AmberSunset => Color32::from_rgb(255, 247, 235),
            Self::StealthGray => Color32::from_rgb(241, 245, 249),
            Self::SolarGold => Color32::from_rgb(254, 252, 232),
            Self::NeonPink => Color32::from_rgb(253, 242, 248),
            Self::MonochromeIce => Color32::from_rgb(248, 250, 252),
        }
    }

    /// Theme-harmonized secondary / section-header text color
    pub fn text_muted(&self) -> Color32 {
        match self {
            Self::CyberCyan => Color32::from_rgb(138, 178, 206),
            Self::NitroCrimson => Color32::from_rgb(198, 146, 162),
            Self::EmeraldMatrix => Color32::from_rgb(132, 188, 166),
            Self::AmethystPurple => Color32::from_rgb(174, 152, 208),
            Self::AmberSunset => Color32::from_rgb(204, 168, 126),
            Self::StealthGray => Color32::from_rgb(156, 163, 175),
            Self::SolarGold => Color32::from_rgb(202, 186, 124),
            Self::NeonPink => Color32::from_rgb(198, 146, 182),
            Self::MonochromeIce => Color32::from_rgb(156, 172, 196),
        }
    }

    pub fn next(&self) -> Self {
        match self {
            Self::CyberCyan => Self::NitroCrimson,
            Self::NitroCrimson => Self::EmeraldMatrix,
            Self::EmeraldMatrix => Self::AmethystPurple,
            Self::AmethystPurple => Self::AmberSunset,
            Self::AmberSunset => Self::StealthGray,
            Self::StealthGray => Self::SolarGold,
            Self::SolarGold => Self::NeonPink,
            Self::NeonPink => Self::MonochromeIce,
            Self::MonochromeIce => Self::CyberCyan,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum VectorIcon {
    Sun,
    Crosshair,
    Palette,
    Bolt,
    Sliders,
    Speaker,
    Contrast,
}

fn draw_vector_icon(painter: &egui::Painter, kind: VectorIcon, center: Pos2, radius: f32, color: Color32) {
    let stroke = Stroke::new(1.5_f32, color);
    match kind {
        VectorIcon::Sun => {
            let r_core = radius * 0.42;
            painter.circle_stroke(center, r_core, stroke);
            for i in 0..8 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_4;
                let p1 = center + Vec2::new(a.cos() * (r_core + 2.0), a.sin() * (r_core + 2.0));
                let p2 = center + Vec2::new(a.cos() * radius, a.sin() * radius);
                painter.line_segment([p1, p2], stroke);
            }
        }
        VectorIcon::Crosshair => {
            let r = radius * 0.72;
            painter.circle_stroke(center, r, stroke);
            painter.circle_filled(center, 1.5, color);
            let gap = r * 0.45;
            let ext = radius;
            painter.line_segment([center + Vec2::new(-ext, 0.0), center + Vec2::new(-gap, 0.0)], stroke);
            painter.line_segment([center + Vec2::new(gap, 0.0), center + Vec2::new(ext, 0.0)], stroke);
            painter.line_segment([center + Vec2::new(0.0, -ext), center + Vec2::new(0.0, -gap)], stroke);
            painter.line_segment([center + Vec2::new(0.0, gap), center + Vec2::new(0.0, ext)], stroke);
        }
        VectorIcon::Palette => {
            let r = radius * 0.78;
            painter.circle_stroke(center, r, stroke);
            painter.circle_filled(center + Vec2::new(-r * 0.36, -r * 0.2), 1.8, Color32::from_rgb(244, 63, 94));
            painter.circle_filled(center + Vec2::new(r * 0.36, -r * 0.2), 1.8, Color32::from_rgb(34, 197, 94));
            painter.circle_filled(center + Vec2::new(0.0, r * 0.38), 1.8, Color32::from_rgb(56, 189, 248));
        }
        VectorIcon::Bolt => {
            let s = radius * 0.95;
            let pts = vec![
                center + Vec2::new(s * 0.15, -s),
                center + Vec2::new(-s * 0.48, s * 0.08),
                center + Vec2::new(s * 0.05, s * 0.08),
                center + Vec2::new(-s * 0.15, s),
                center + Vec2::new(s * 0.48, -s * 0.08),
                center + Vec2::new(-s * 0.05, -s * 0.08),
                center + Vec2::new(s * 0.15, -s),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }
        VectorIcon::Sliders => {
            let w = radius * 0.85;
            for (row, knob_x) in [(-0.55_f32, -0.35_f32), (0.0_f32, 0.35_f32), (0.55_f32, -0.1_f32)] {
                let y = center.y + row * radius;
                painter.line_segment([Pos2::new(center.x - w, y), Pos2::new(center.x + w, y)], stroke);
                painter.circle_filled(Pos2::new(center.x + knob_x * w, y), 2.1, color);
            }
        }
        VectorIcon::Speaker => {
            let s = radius * 0.78;
            let box_pts = vec![
                center + Vec2::new(-s, -s * 0.35),
                center + Vec2::new(-s * 0.4, -s * 0.35),
                center + Vec2::new(s * 0.15, -s * 0.8),
                center + Vec2::new(s * 0.15, s * 0.8),
                center + Vec2::new(-s * 0.4, s * 0.35),
                center + Vec2::new(-s, s * 0.35),
                center + Vec2::new(-s, -s * 0.35),
            ];
            painter.add(egui::Shape::line(box_pts, stroke));
            painter.line_segment([center + Vec2::new(s * 0.5, -s * 0.4), center + Vec2::new(s * 0.72, 0.0)], stroke);
            painter.line_segment([center + Vec2::new(s * 0.72, 0.0), center + Vec2::new(s * 0.5, s * 0.4)], stroke);
        }
        VectorIcon::Contrast => {
            let r = radius * 0.78;
            painter.circle_stroke(center, r, stroke);
            painter.line_segment([center + Vec2::new(0.0, -r), center + Vec2::new(0.0, r)], stroke);
            painter.circle_filled(center + Vec2::new(-r * 0.36, 0.0), r * 0.36, color);
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct MonitorStateUpdate {
    pub sync_id: Option<u64>,
    pub brightness: Option<u32>,
    pub contrast: Option<u32>,
    pub volume: Option<u32>,
    pub is_muted: Option<bool>,
    pub black_boost: Option<u32>,
    pub is_hdr_active: Option<bool>,
    pub selected_preset: Option<String>,
    pub overdrive: Option<u32>,
    pub blue_light: Option<u32>,
    pub aimpoint: Option<u32>,
    pub hz_counter: Option<bool>,
    pub color_temp: Option<String>,
    pub gamma: Option<String>,
    pub color_space: Option<String>,
    pub input: Option<String>,
    pub monitor_name: Option<String>,
    pub red_gain: Option<u32>,
    pub green_gain: Option<u32>,
    pub blue_gain: Option<u32>,
    pub available_monitors: Option<Vec<String>>,
    pub status: Option<String>,
}

fn map_display_mode(dm: u32) -> &'static str {
    match dm {
        0 => "User",
        1 => "Standard",
        2 => "ECO Saver",
        3 => "Graphics",
        5 => "Action",
        6 => "Racing",
        7 => "Sports",
        11 => "HDR",
        _ => "Standard",
    }
}

fn map_input(input_val: u32) -> &'static str {
    match input_val {
        0x0F => "DP",
        0x11 => "HDMI 1",
        0x12 => "HDMI 2",
        _ => "AUTO",
    }
}

fn probe_hardware_state(target_idx: Option<usize>) -> MonitorStateUpdate {
    let mut update = MonitorStateUpdate::default();

    // 1. Windows OS Native HDR state
    let is_hdr = crate::hdr::get_os_hdr();
    update.is_hdr_active = Some(is_hdr);

    // 2. Direct DDC/CI Hardware registers
    if let Ok(mut set) = crate::monitor::MonitorSet::enumerate() {
        let names: Vec<String> = set.monitors_mut().iter().map(|m| m.description.clone()).collect();
        let acer_idx = target_idx
            .filter(|&i| i < names.len())
            .unwrap_or_else(|| {
                names
                    .iter()
                    .position(|d| {
                        let desc = d.to_lowercase();
                        desc.contains("acer") || desc.contains("vg271") || desc.contains("nitro")
                    })
                    .unwrap_or(0)
            });
        update.available_monitors = Some(names);

        if let Some(mon) = set.monitors_mut().get_mut(acer_idx) {
            update.monitor_name = Some(mon.description.clone());

            let mut is_hardware_hdr = false;
            if let Ok((dm, _)) = mon.get_vcp(0xE2) {
                let preset_name = map_display_mode(dm);
                let mon_is_hdr = dm == 11 || preset_name.eq_ignore_ascii_case("HDR") || preset_name.eq_ignore_ascii_case("HDR Game");
                is_hardware_hdr = mon_is_hdr;
                let active_hdr = mon_is_hdr || is_hdr;
                update.selected_preset = Some(if active_hdr { "HDR".to_string() } else { preset_name.to_string() });
                update.is_hdr_active = Some(active_hdr);
            }

            let mut b_val: Option<u32> = None;
            for _ in 0..3 {
                if let Ok((b, _)) = mon.get_vcp(0x10) {
                    b_val = Some(b);
                    break;
                }
                std::thread::sleep(Duration::from_millis(80));
            }

            if is_hardware_hdr || is_hdr {
                if let Some(sdr_b) = crate::hdr::get_sdr_white_level() {
                    update.brightness = Some(sdr_b);
                }
            } else if let Some(b) = b_val {
                update.brightness = Some(b);
            }

            if let Ok((c, _)) = mon.get_vcp(0x12) {
                update.contrast = Some(c);
            }
            if let Ok((v, _)) = mon.get_vcp(0x62) {
                update.volume = Some(v);
            }
            if let Ok((m, _)) = mon.get_vcp(0x8D) {
                update.is_muted = Some(m == 1);
            }
            if let Ok((bb, _)) = mon.get_vcp(0xE5) {
                update.black_boost = Some(bb);
            }
            if let Ok((od, _)) = crate::acer::get_overdrive(mon) {
                update.overdrive = Some(od);
            }
            if let Ok((aim, _)) = crate::acer::get_aim_type(mon) {
                update.aimpoint = Some(aim);
            }
            if let Ok((bl, _)) = crate::acer::get_blue_light(mon) {
                update.blue_light = Some(bl);
            }
            if let Ok((ct, _)) = crate::acer::get_color_temp(mon) {
                update.color_temp = Some(match ct {
                    0 => "warm",
                    1 => "normal",
                    2 => "cool",
                    3 => "bluelight",
                    4 => "user",
                    _ => "normal",
                }.to_string());
            }
            if let Ok((gm, _)) = crate::acer::get_gamma(mon) {
                update.gamma = Some(match gm {
                    0 => "18",
                    1 => "20",
                    2 => "22",
                    3 => "24",
                    4 => "26",
                    _ => "22",
                }.to_string());
            }
            if let Ok((inp, _)) = mon.get_vcp(0x60) {
                update.input = Some(map_input(inp).to_string());
            }
            if let Ok((r, _)) = mon.get_vcp(0x16) {
                update.red_gain = Some(r);
            }
            if let Ok((g, _)) = mon.get_vcp(0x18) {
                update.green_gain = Some(g);
            }
            if let Ok((b, _)) = mon.get_vcp(0x1A) {
                update.blue_gain = Some(b);
            }
            update.status = Some(format!("Synced with {}", mon.description));
        }
    }

    update
}

pub struct AcerQuickSettingsApp {
    pub selected_tab: Tab,
    pub theme: AccentTheme,
    pub brightness: u32,
    pub contrast: u32,
    pub volume: u32,
    pub is_muted: bool,
    pub black_boost: u32,
    pub selected_preset: String,
    pub is_hdr_active: bool,
    pub unified_hdr_bridge: bool,
    pub hdr_exit_preset: String,
    pub hotkeys_enabled: bool,
    pub hotkey_config: crate::hotkeys::HotkeyConfig,
    pub editing_hotkeys: bool,
    pub overdrive: u32,
    pub blue_light: u32,
    pub aimpoint: u32,
    pub hz_counter: bool,
    pub color_temp: String,
    pub gamma: String,
    pub color_space: String,
    pub selected_input: String,
    pub monitor_name: String,
    pub red_gain: u32,
    pub green_gain: u32,
    pub blue_gain: u32,
    pub status_text: String,

    // Async worker channels
    tx_cmd: Sender<(Vec<String>, Option<u64>, Option<usize>)>,
    rx_status: Receiver<String>,
    rx_state: Receiver<MonitorStateUpdate>,

    // Debouncing
    last_b_change: Option<(Instant, u32)>,
    last_c_change: Option<(Instant, u32)>,
    last_v_change: Option<(Instant, u32)>,
    last_bb_change: Option<(Instant, u32)>,
    last_rg_change: Option<(Instant, u32)>,
    last_gg_change: Option<(Instant, u32)>,
    last_bg_change: Option<(Instant, u32)>,
    pub is_syncing: bool,
    sync_started_at: Option<Instant>,
    sync_counter: u64,
    pending_sync_id: Option<u64>,
    toast_message: Option<(String, Instant)>,

    // Oscillation Prevention Timestamps
    last_user_b_edit: Instant,
    last_user_c_edit: Instant,
    last_user_v_edit: Instant,
    last_user_bb_edit: Instant,
    last_user_preset_edit: Instant,
    last_user_rg_edit: Instant,
    last_user_gg_edit: Instant,
    last_user_bg_edit: Instant,
    last_user_misc_edit: Instant,
    created_at: Instant,
    last_frame_instant: Instant,
    has_been_focused: bool,
    pub is_pinned: bool,
    pub low_gpu_mode: bool,
    pub detected_refresh_rate: u32,
    pub report_modal: Option<(String, String)>,
    rx_report: Receiver<(String, String)>,
    pub update_state: UpdateCheckState,
    pub show_update_modal: bool,
    tx_update: Sender<UpdateCheckState>,
    rx_update: Receiver<UpdateCheckState>,

    // App Auto-Mode Rules Popup
    pub app_rules_config: crate::app_rules::AppRulesConfig,
    pub show_app_rules_window: bool,
    pub app_rule_exe_input: String,
    pub app_rule_mode_input: String,
    pub app_rule_exit_input: String,
    pub app_rule_brightness_input: Option<u32>,
    pub app_rule_bluelight_input: Option<u32>,
    pub app_rule_running_apps: Vec<crate::app_rules::RunningAppInfo>,
    pub app_rule_running_filter: String,
    pub loading_running_apps: bool,
    pub show_running_apps_picker: bool,
    pub browsing_exe: bool,
    tx_browse_exe: Sender<Option<String>>,
    rx_browse_exe: Receiver<Option<String>>,
    tx_running_apps: Sender<Vec<crate::app_rules::RunningAppInfo>>,
    rx_running_apps: Receiver<Vec<crate::app_rules::RunningAppInfo>>,

    // UI Scale, Multi-Monitor & Active App Rule
    pub ui_scale: f32,
    pub base_pixels_per_point: f32,
    pub available_monitors: Vec<String>,
    pub selected_monitor_idx: usize,
    selected_monitor_idx_shared: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    pub active_app_rule: Option<crate::app_rules::ActiveAppRuleStatus>,
    pub last_active_rule_check: Instant,
}

const REPO_RELEASES_API: &str =
    "https://api.github.com/repos/sidhantjohnaind/acer-display-center/releases/latest";
const REPO_RELEASES_PAGE: &str =
    "https://github.com/sidhantjohnaind/acer-display-center/releases/latest";
const REPO_RELEASE_DOWNLOAD_PREFIX: &str =
    "https://github.com/sidhantjohnaind/acer-display-center/releases/download/";
const REPO_LATEST_DOWNLOAD_PREFIX: &str =
    "https://github.com/sidhantjohnaind/acer-display-center/releases/latest/download/";

#[derive(Debug, Clone)]
pub enum UpdateCheckState {
    Idle,
    Checking { started_at: Instant },
    UpToDate(String),
    Available {
        version: String,
        url: String,
        asset_url: Option<String>,
        notes: String,
    },
    Installing {
        version: String,
        url: String,
        asset_url: Option<String>,
        status: String,
    },
    Installed {
        version: String,
        installed_path: PathBuf,
    },
    Error {
        message: String,
        version: Option<String>,
        url: Option<String>,
        asset_url: Option<String>,
    },
}

fn parse_semver(s: &str) -> Option<(u32, u32, u32)> {
    let clean = s.trim().trim_start_matches(['v', 'V']);
    if clean.is_empty() {
        return None;
    }
    // Reject prerelease tags like 1.5.0-rc.1
    let core = match clean.split_once('-') {
        Some((_, pre)) if !pre.is_empty() => return None,
        Some((c, _)) => c,
        None => clean.split('+').next().unwrap_or(clean),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    Some((major, minor, patch))
}

fn is_safe_url_chars(url: &str) -> bool {
    !url.is_empty()
        && !url.chars().any(|c| {
            c.is_control()
                || c.is_whitespace()
                || matches!(c, '"' | '\'' | '`' | '$' | '&' | '|' | '^' | '<' | '>' | ';')
        })
}

fn is_valid_release_url(url: &str) -> bool {
    url.starts_with("https://github.com/sidhantjohnaind/acer-display-center/")
        && is_safe_url_chars(url)
}

fn is_valid_download_url(url: &str) -> bool {
    (url.starts_with(REPO_RELEASE_DOWNLOAD_PREFIX) || url.starts_with(REPO_LATEST_DOWNLOAD_PREFIX))
        && is_safe_url_chars(url)
}

fn expected_release_asset_names() -> Vec<&'static str> {
    #[cfg(all(target_os = "linux", target_arch = "x86_64", target_env = "musl"))]
    {
        vec!["amctl-x86_64-unknown-linux-musl", "amctl-linux-x86_64-musl", "amctl-x86_64-unknown-linux-gnu"]
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64", not(target_env = "musl")))]
    {
        vec!["amctl-x86_64-unknown-linux-gnu", "amctl-linux-x86_64"]
    }
    #[cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "musl"))]
    {
        vec!["amctl-aarch64-unknown-linux-musl", "amctl-linux-arm64-musl", "amctl-aarch64-unknown-linux-gnu"]
    }
    #[cfg(all(target_os = "linux", target_arch = "aarch64", not(target_env = "musl")))]
    {
        vec!["amctl-aarch64-unknown-linux-gnu", "amctl-linux-arm64"]
    }
    #[cfg(all(target_os = "linux", target_arch = "arm"))]
    {
        vec!["amctl-armv7-unknown-linux-gnueabihf", "amctl-linux-armv7"]
    }
    #[cfg(all(target_os = "linux", target_arch = "x86"))]
    {
        vec!["amctl-i686-unknown-linux-gnu", "amctl-linux-i686"]
    }
    #[cfg(all(target_os = "linux", target_arch = "riscv64"))]
    {
        vec!["amctl-riscv64gc-unknown-linux-gnu", "amctl-linux-riscv64"]
    }
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        let is_gui_bin = std::env::current_exe()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()))
            .map(|n| n.contains("acer_display_center"))
            .unwrap_or(false);
        if is_gui_bin {
            vec!["acer_display_center-macos-arm64", "amctl-aarch64-apple-darwin", "amctl-macos-arm64"]
        } else {
            vec!["amctl-aarch64-apple-darwin", "amctl-macos-arm64"]
        }
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        let is_gui_bin = std::env::current_exe()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()))
            .map(|n| n.contains("acer_display_center"))
            .unwrap_or(false);
        if is_gui_bin {
            vec!["acer_display_center-macos-x86_64", "amctl-x86_64-apple-darwin", "amctl-macos-x86_64"]
        } else {
            vec!["amctl-x86_64-apple-darwin", "amctl-macos-x86_64"]
        }
    }
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        let is_gui_bin = std::env::current_exe()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()))
            .map(|n| n.contains("acer_display_center"))
            .unwrap_or(false);
        if is_gui_bin {
            vec!["acer_display_center-x86_64-pc-windows-msvc.exe", "amctl-x86_64-pc-windows-msvc.exe"]
        } else {
            vec!["amctl-x86_64-pc-windows-msvc.exe"]
        }
    }
    #[cfg(all(windows, target_arch = "aarch64"))]
    {
        let is_gui_bin = std::env::current_exe()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()))
            .map(|n| n.contains("acer_display_center"))
            .unwrap_or(false);
        if is_gui_bin {
            vec![
                "acer_display_center-aarch64-pc-windows-msvc.exe",
                "amctl-aarch64-pc-windows-msvc.exe",
                "acer_display_center-x86_64-pc-windows-msvc.exe",
                "amctl-x86_64-pc-windows-msvc.exe",
            ]
        } else {
            vec!["amctl-aarch64-pc-windows-msvc.exe", "amctl-x86_64-pc-windows-msvc.exe"]
        }
    }
    #[cfg(all(windows, target_arch = "x86"))]
    {
        let is_gui_bin = std::env::current_exe()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()))
            .map(|n| n.contains("acer_display_center"))
            .unwrap_or(false);
        if is_gui_bin {
            vec!["acer_display_center-i686-pc-windows-msvc.exe", "amctl-i686-pc-windows-msvc.exe"]
        } else {
            vec!["amctl-i686-pc-windows-msvc.exe"]
        }
    }
    #[cfg(not(any(
        all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64", target_arch = "arm", target_arch = "x86", target_arch = "riscv64")),
        all(target_os = "macos", any(target_arch = "aarch64", target_arch = "x86_64")),
        all(windows, any(target_arch = "x86_64", target_arch = "aarch64", target_arch = "x86")),
    )))]
    {
        Vec::new()
    }
}

fn fetch_latest_release() -> Result<(String, String, Option<String>, String), String> {
    #[cfg(windows)]
    let raw = {
        use std::os::windows::process::CommandExt;
        let out = std::process::Command::new("curl.exe")
            .args([
                "-fsSL",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--max-time",
                "10",
                "--max-filesize",
                "1048576",
                "-H",
                "User-Agent: acer-display-center",
                REPO_RELEASES_API,
            ])
            .creation_flags(0x08000000)
            .output();
        match out {
            Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).to_string(),
            _ => {
                let ps_out = std::process::Command::new("powershell")
                    .args([
                        "-NoProfile",
                        "-Command",
                        "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; (Invoke-WebRequest -UseBasicParsing -TimeoutSec 10 -Uri $env:AMCTL_API_URL -Headers @{'User-Agent'='acer-display-center'}).Content",
                    ])
                    .env("AMCTL_API_URL", REPO_RELEASES_API)
                    .creation_flags(0x08000000)
                    .output()
                    .map_err(|e| format!("Network error: {e}"))?;
                if !ps_out.status.success() {
                    return Err("Failed to reach GitHub Releases".into());
                }
                String::from_utf8_lossy(&ps_out.stdout).to_string()
            }
        }
    };

    #[cfg(not(windows))]
    let raw = {
        let out = std::process::Command::new("curl")
            .args([
                "-fsSL",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--max-time",
                "10",
                "--max-filesize",
                "1048576",
                "-H",
                "User-Agent: acer-display-center",
                REPO_RELEASES_API,
            ])
            .output()
            .map_err(|e| format!("Failed to run curl: {e}"))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            let msg = stderr.trim();
            return Err(if msg.is_empty() {
                "Failed to reach GitHub Releases".into()
            } else {
                msg.to_string()
            });
        }
        String::from_utf8_lossy(&out.stdout).to_string()
    };

    let v: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| format!("Invalid JSON: {e}"))?;
    let tag = v["tag_name"]
        .as_str()
        .ok_or_else(|| "Missing tag_name in release".to_string())?
        .to_string();
    let html_url = v["html_url"]
        .as_str()
        .filter(|u| is_valid_release_url(u))
        .unwrap_or(REPO_RELEASES_PAGE)
        .to_string();

    let candidates = expected_release_asset_names();
    let mut asset_url: Option<String> = None;
    if let Some(assets) = v["assets"].as_array() {
        'outer: for wanted in &candidates {
            for asset in assets {
                if asset["name"].as_str() == Some(*wanted) {
                    if let Some(dl) = asset["browser_download_url"].as_str() {
                        if is_valid_download_url(dl) {
                            asset_url = Some(dl.to_string());
                            break 'outer;
                        }
                    }
                }
            }
        }
    }
    if asset_url.is_none() {
        if let Some(first_name) = candidates.first() {
            let fallback = format!("{REPO_RELEASE_DOWNLOAD_PREFIX}{tag}/{first_name}");
            if is_valid_download_url(&fallback) {
                asset_url = Some(fallback);
            }
        }
    }

    let raw_notes = v["body"].as_str().unwrap_or("").trim();
    let notes = if raw_notes.chars().count() > 600 {
        let mut s: String = raw_notes.chars().take(600).collect();
        s.push('…');
        s
    } else {
        raw_notes.to_string()
    };

    Ok((tag, html_url, asset_url, notes))
}

fn verify_downloaded_binary(path: &std::path::Path) -> Result<(), String> {
    use std::io::Read;
    let meta = std::fs::metadata(path).map_err(|e| format!("Failed to stat download: {e}"))?;
    if meta.len() < 64 * 1024 {
        return Err(format!(
            "Downloaded file is unexpectedly small ({} bytes); aborting install.",
            meta.len()
        ));
    }
    let mut f = std::fs::File::open(path).map_err(|e| format!("Failed to open download: {e}"))?;
    let mut magic = [0u8; 4];
    f.read_exact(&mut magic)
        .map_err(|e| format!("Failed to read download header: {e}"))?;

    #[cfg(target_os = "linux")]
    if magic != [0x7F, b'E', b'L', b'F'] {
        return Err("Downloaded file is not a valid Linux ELF binary.".into());
    }
    #[cfg(windows)]
    if magic[0] != b'M' || magic[1] != b'Z' {
        return Err("Downloaded file is not a valid Windows executable.".into());
    }
    #[cfg(target_os = "macos")]
    {
        let valid_macho = matches!(
            magic,
            [0xFE, 0xED, 0xFA, 0xCF]
                | [0xCF, 0xFA, 0xED, 0xFE]
                | [0xCA, 0xFE, 0xBA, 0xBE]
                | [0xBE, 0xBA, 0xFE, 0xCA]
        );
        if !valid_macho {
            return Err("Downloaded file is not a valid macOS binary.".into());
        }
    }
    Ok(())
}

fn download_url_to_file(url: &str, dest: &std::path::Path) -> Result<(), String> {
    if !is_valid_download_url(url) {
        return Err("Refusing to download from unverified URL.".into());
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let out = std::process::Command::new("curl.exe")
            .args([
                "-fsSL",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--tlsv1.2",
                "--retry",
                "3",
                "--retry-delay",
                "2",
                "--max-time",
                "120",
                "-H",
                "User-Agent: acer-display-center",
                url,
                "-o",
            ])
            .arg(dest)
            .creation_flags(0x08000000)
            .output();
        if let Ok(o) = out {
            if o.status.success() {
                return Ok(());
            }
        }
        let ps_out = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; Invoke-WebRequest -UseBasicParsing -TimeoutSec 120 -Uri $env:AMCTL_DL_URL -OutFile $env:AMCTL_DL_DEST -Headers @{'User-Agent'='acer-display-center'}",
            ])
            .env("AMCTL_DL_URL", url)
            .env("AMCTL_DL_DEST", dest)
            .creation_flags(0x08000000)
            .output()
            .map_err(|e| format!("Download failed: {e}"))?;
        if ps_out.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&ps_out.stderr);
            Err(format!("Download failed: {}", stderr.trim()))
        }
    }

    #[cfg(not(windows))]
    {
        let out = std::process::Command::new("curl")
            .args([
                "-fsSL",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--tlsv1.2",
                "--retry",
                "3",
                "--retry-delay",
                "2",
                "--max-time",
                "120",
                "-H",
                "User-Agent: acer-display-center",
                url,
                "-o",
            ])
            .arg(dest)
            .output()
            .map_err(|e| format!("Failed to run curl: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&out.stderr);
            Err(format!("Download failed: {}", stderr.trim()))
        }
    }
}

#[cfg(unix)]
fn install_binary_unix(src: &std::path::Path, target: &std::path::Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let parent = target
        .parent()
        .ok_or_else(|| "Cannot determine installation directory.".to_string())?;
    let staged = parent.join(format!(".acer_monitor_cli.update.{}", std::process::id()));

    match std::fs::copy(src, &staged) {
        Ok(_) => {
            if let Err(e) = std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755)) {
                let _ = std::fs::remove_file(&staged);
                return Err(format!("Failed to chmod staged binary: {e}"));
            }
            if let Err(e) = std::fs::rename(&staged, target) {
                let _ = std::fs::remove_file(&staged);
                return Err(format!("Failed to replace '{}': {e}", target.display()));
            }
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            #[cfg(target_os = "linux")]
            {
                let has_pkexec = std::process::Command::new("which")
                    .arg("pkexec")
                    .output()
                    .map(|o| o.status.success())
                    .unwrap_or(false);
                if has_pkexec {
                    let status = std::process::Command::new("pkexec")
                        .args([
                            "sh",
                            "-c",
                            "install -m 755 \"$1\" \"$2\" && mv -fT \"$2\" \"$3\"",
                            "_",
                        ])
                        .arg(src)
                        .arg(&staged)
                        .arg(target)
                        .status()
                        .map_err(|err| format!("Failed to invoke pkexec: {err}"))?;
                    if status.success() {
                        return Ok(());
                    }
                    return Err("Elevation cancelled or failed. Run install.sh in a terminal to update.".into());
                }
            }
            Err(format!(
                "No write permission for '{}' and pkexec is unavailable. Update via terminal.",
                parent.display()
            ))
        }
        Err(e) => Err(format!("Failed to stage update in '{}': {e}", parent.display())),
    }
}

#[cfg(windows)]
fn replace_running_exe_windows(src: &std::path::Path, target: &std::path::Path) -> Result<(), String> {
    let parent = target
        .parent()
        .ok_or_else(|| "Cannot determine installation directory.".to_string())?;
    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("amctl.exe");
    let staged = parent.join(format!("{file_name}.new"));
    let backup = parent.join(format!("{file_name}.old"));

    std::fs::copy(src, &staged).map_err(|e| format!("Failed to stage update: {e}"))?;
    let _ = std::fs::remove_file(&backup);

    if target.exists() {
        if let Err(e) = std::fs::rename(target, &backup) {
            let _ = std::fs::remove_file(&staged);
            return Err(format!("Failed to rotate existing executable: {e}"));
        }
    }

    if let Err(e) = std::fs::rename(&staged, target) {
        if backup.exists() {
            let _ = std::fs::rename(&backup, target);
        }
        let _ = std::fs::remove_file(&staged);
        return Err(format!("Failed to install updated executable: {e}"));
    }

    Ok(())
}

fn download_and_install_update(
    version: &str,
    url: &str,
    asset_url: Option<&str>,
    tx: &Sender<UpdateCheckState>,
) -> Result<PathBuf, String> {
    let dl_url = asset_url
        .filter(|u| is_valid_download_url(u))
        .ok_or_else(|| "No compatible release binary found for this OS/architecture.".to_string())?;

    let _ = tx.send(UpdateCheckState::Installing {
        version: version.to_string(),
        url: url.to_string(),
        asset_url: Some(dl_url.to_string()),
        status: format!("Downloading {version}..."),
    });

    let tmp_dl = std::env::temp_dir().join(format!(
        "amctl_update_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    ));

    let dl_res = download_url_to_file(dl_url, &tmp_dl);
    if let Err(e) = dl_res {
        let _ = std::fs::remove_file(&tmp_dl);
        return Err(e);
    }
    if let Err(e) = verify_downloaded_binary(&tmp_dl) {
        let _ = std::fs::remove_file(&tmp_dl);
        return Err(e);
    }

    let _ = tx.send(UpdateCheckState::Installing {
        version: version.to_string(),
        url: url.to_string(),
        asset_url: Some(dl_url.to_string()),
        status: "Installing update...".to_string(),
    });

    let target = std::env::current_exe()
        .map_err(|e| format!("Failed to locate current executable: {e}"))?;

    #[cfg(unix)]
    let install_res = install_binary_unix(&tmp_dl, &target);

    #[cfg(windows)]
    let install_res = {
        let res = replace_running_exe_windows(&tmp_dl, &target);
        if res.is_ok() {
            if let Some(dir) = target.parent() {
                for sibling in ["amctl.exe", "acer_monitor_cli.exe", "acer_display_center.exe"] {
                    let sib_path = dir.join(sibling);
                    if sib_path != target && sib_path.exists() {
                        let sib_name = sibling;
                        let same_kind = (sib_name.contains("display_center"))
                            == target
                                .file_name()
                                .and_then(|n| n.to_str())
                                .map(|n| n.contains("display_center"))
                                .unwrap_or(false);
                        if same_kind {
                            let _ = replace_running_exe_windows(&tmp_dl, &sib_path);
                        }
                    }
                }
            }
        }
        res
    };

    let _ = std::fs::remove_file(&tmp_dl);
    install_res?;
    Ok(target)
}

fn restart_into_updated(installed_path: &std::path::Path) {
    #[cfg(target_os = "linux")]
    {
        let service_active = std::process::Command::new("systemctl")
            .args(["--user", "is-active", "--quiet", "acer-display-center.service"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if service_active {
            let _ = std::process::Command::new("systemctl")
                .args(["--user", "restart", "acer-display-center.service"])
                .status();
        }
    }

    let mut cmd = std::process::Command::new(installed_path);
    cmd.arg("gui");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    if let Ok(mut child) = cmd.spawn() {
        #[cfg(unix)]
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        #[cfg(windows)]
        let _ = child;
    }
}

fn open_release_url(url: &str) {
    let safe_url = if is_valid_release_url(url) {
        url
    } else {
        REPO_RELEASES_PAGE
    };

    #[cfg(windows)]
    unsafe {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "shell32")]
        extern "system" {
            fn ShellExecuteW(
                hwnd: isize,
                lp_operation: *const u16,
                lp_file: *const u16,
                lp_parameters: *const u16,
                lp_directory: *const u16,
                n_show_cmd: i32,
            ) -> isize;
        }
        let op: Vec<u16> = std::ffi::OsStr::new("open").encode_wide().chain(Some(0)).collect();
        let target: Vec<u16> = std::ffi::OsStr::new(safe_url).encode_wide().chain(Some(0)).collect();
        ShellExecuteW(0, op.as_ptr(), target.as_ptr(), std::ptr::null(), std::ptr::null(), 1 /* SW_SHOWNORMAL */);
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(safe_url).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").args(["--", safe_url]).spawn();
    }
}

impl AcerQuickSettingsApp {
    fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast_message = Some((msg.into(), Instant::now()));
    }

    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let mut fonts = egui::FontDefinitions::default();
        #[cfg(windows)]
        {
            let win_dir = std::env::var("WINDIR")
                .or_else(|_| std::env::var("SystemRoot"))
                .unwrap_or_else(|_| "C:\\Windows".to_string());
            let fonts_dir = std::path::Path::new(&win_dir).join("Fonts");
            if let Ok(segui_bytes) = std::fs::read(fonts_dir.join("seguiemj.ttf")) {
                fonts.font_data.insert(
                    "seguiemj".to_owned(),
                    egui::FontData::from_owned(segui_bytes),
                );
                if let Some(vec) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                    vec.push("seguiemj".to_owned());
                }
            }
            if let Ok(sym_bytes) = std::fs::read(fonts_dir.join("seguisym.ttf")) {
                fonts.font_data.insert(
                    "seguisym".to_owned(),
                    egui::FontData::from_owned(sym_bytes),
                );
                if let Some(vec) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                    vec.push("seguisym".to_owned());
                }
            }
        }
        _cc.egui_ctx.set_fonts(fonts);

        #[cfg(target_os = "linux")]
        {
            // Activate window immediately, enforce top-right position, and set UTILITY window type
            std::thread::spawn(|| {
                let target_pos = get_tray_popup_pos(480.0, 700.0);
                for _ in 0..25 {
                    std::thread::sleep(Duration::from_millis(40));
                    if let Ok(output) = std::process::Command::new("xdotool")
                        .args(&["search", "--name", "Acer Display Center"])
                        .output()
                    {
                        if output.status.success() {
                            let win_ids = String::from_utf8_lossy(&output.stdout);
                            for id_str in win_ids.lines() {
                                let id = id_str.trim();
                                if !id.is_empty() {
                                    let _ = std::process::Command::new("xprop")
                                        .args(&["-id", id, "-f", "_NET_WM_WINDOW_TYPE", "4a", "-set", "_NET_WM_WINDOW_TYPE", "_NET_WM_WINDOW_TYPE_UTILITY"])
                                        .output();
                                    if let Some(pos) = target_pos {
                                        let _ = std::process::Command::new("xdotool")
                                            .args(&["windowmove", id, &(pos.x as i32).to_string(), &(pos.y as i32).to_string()])
                                            .status();
                                    }
                                    let _ = std::process::Command::new("xdotool")
                                        .args(&["windowactivate", "--sync", id])
                                        .status();
                                    let _ = std::process::Command::new("xdotool")
                                        .args(&["windowraise", id])
                                        .status();
                                    return;
                                }
                            }
                        }
                    }
                }
            });
        }

        let (tx_cmd, rx_cmd) = channel::<(Vec<String>, Option<u64>, Option<usize>)>();
        let (tx_status, rx_status) = channel::<String>();
        let (tx_state, rx_state) = channel::<MonitorStateUpdate>();
        let (tx_report, rx_report) = channel::<(String, String)>();
        let (tx_update, rx_update) = channel::<UpdateCheckState>();
        let (tx_browse_exe, rx_browse_exe) = channel::<Option<String>>();
        let (tx_running_apps, rx_running_apps) = channel::<Vec<crate::app_rules::RunningAppInfo>>();

        let is_hdr = crate::hdr::get_os_hdr();
        let base_pixels_per_point = _cc.egui_ctx.pixels_per_point();

        let (available_monitors, selected_monitor_idx) = if let Ok(mut set) = crate::monitor::MonitorSet::enumerate() {
            let names: Vec<String> = set.monitors_mut().iter().map(|m| m.description.clone()).collect();
            let idx = names
                .iter()
                .position(|d| {
                    let desc = d.to_lowercase();
                    desc.contains("acer") || desc.contains("vg271") || desc.contains("nitro")
                })
                .unwrap_or(0);
            (names, idx)
        } else {
            (Vec::new(), 0)
        };

        let tx_status_worker = tx_status.clone();
        let tx_state_worker = tx_state.clone();
        let tx_report_worker = tx_report.clone();
        std::thread::spawn(move || {
            while let Ok((args, maybe_id, target_mon)) = rx_cmd.recv() {
                if args.first().map(|s| s.as_str()) == Some("refresh_state") {
                    let mut update = probe_hardware_state(target_mon);
                    update.sync_id = maybe_id;
                    let _ = tx_state_worker.send(update);
                    let _ = tx_status_worker.send("Hardware state refreshed".into());
                    continue;
                }

                let first_arg = args.first().cloned().unwrap_or_default();
                let is_report_cmd = matches!(first_arg.as_str(), "diag" | "energy" | "edid" | "caps" | "info" | "scan");
                let is_mode_change_cmd = matches!(first_arg.as_str(), "preset" | "hdr" | "reset" | "od" | "bluelight" | "colortemp" | "gamma" | "colorspace" | "input" | "sdr" | "brightness" | "contrast" | "gain" | "rgb" | "red" | "green" | "blue" | "sync" | "bb" | "blackboost" | "aim" | "refreshnum" | "mute");

                match crate::cli::dispatch_command(args) {
                    Ok(output) => {
                        if is_report_cmd && !output.is_empty() {
                            let title = match first_arg.as_str() {
                                "diag" => "Hardware Diagnostic Report",
                                "energy" => "Energy Consumption Calculation",
                                "edid" => "Connected Display EDID Dump",
                                "caps" => "Display Capabilities (VCP MCCS)",
                                "info" => "Monitor Hardware Info",
                                "scan" => "VCP Register Range Scan",
                                _ => "Output Report",
                            };
                            let _ = tx_report_worker.send((title.into(), output));
                        }
                        let _ = tx_status_worker.send("OK".into());

                        // Automatically re-probe and sync hardware state after mode changes!
                        if is_mode_change_cmd {
                            let delay_ms = if matches!(first_arg.as_str(), "preset" | "hdr" | "reset") { 1500 } else { 150 };
                            std::thread::sleep(Duration::from_millis(delay_ms));
                            let mut update = probe_hardware_state(target_mon);
                            update.sync_id = maybe_id;
                            let _ = tx_state_worker.send(update);
                        } else if let Some(id) = maybe_id {
                            let mut update = MonitorStateUpdate::default();
                            update.sync_id = Some(id);
                            let _ = tx_state_worker.send(update);
                        }
                    }
                    Err(e) => {
                        let _ = tx_status_worker.send(format!("Error: {e}"));
                        if matches!(first_arg.as_str(), "aim" | "aimpoint") {
                            let mut update = probe_hardware_state(target_mon);
                            update.sync_id = maybe_id;
                            let _ = tx_state_worker.send(update);
                        } else if let Some(id) = maybe_id {
                            let mut update = MonitorStateUpdate::default();
                            update.sync_id = Some(id);
                            let _ = tx_state_worker.send(update);
                        }
                    }
                }
            }
        });

        // Fast background hardware probe (uses shared atomic monitor index)
        let selected_monitor_idx_shared = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(selected_monitor_idx));
        let tx_state_periodic = tx_state.clone();
        let mon_idx_periodic = std::sync::Arc::clone(&selected_monitor_idx_shared);
        let has_mons = !available_monitors.is_empty();
        std::thread::spawn(move || {
            let cur_idx = mon_idx_periodic.load(std::sync::atomic::Ordering::SeqCst);
            let first_update = probe_hardware_state(if has_mons { Some(cur_idx) } else { None });
            let _ = tx_state_periodic.send(first_update);

            loop {
                std::thread::sleep(Duration::from_secs(10));
                let idx = mon_idx_periodic.load(std::sync::atomic::Ordering::SeqCst);
                let update = probe_hardware_state(if has_mons { Some(idx) } else { None });
                if tx_state_periodic.send(update).is_err() {
                    break;
                }
            }
        });

        let past = Instant::now() - Duration::from_secs(10);
        let settings = GuiSettings::load();
        let detected_refresh_rate = detect_monitor_refresh_rate();
        let low_gpu_mode = settings.low_gpu_mode;
        let initial_brightness = if is_hdr {
            crate::hdr::get_sdr_white_level().unwrap_or(settings.last_state.brightness)
        } else {
            settings.last_state.brightness
        };
        let initial_preset = if is_hdr {
            "✨ HDR".to_string()
        } else if settings.last_state.selected_preset.contains("HDR") {
            "⚡ Standard".to_string()
        } else {
            settings.last_state.selected_preset
        };
        let hotkey_config = crate::hotkeys::HotkeyConfig::load();
        let hotkeys_enabled = hotkey_config.enabled;

        Self {
            selected_tab: Tab::Display,
            theme: settings.theme,
            brightness: initial_brightness,
            contrast: settings.last_state.contrast,
            volume: settings.last_state.volume,
            is_muted: settings.last_state.is_muted,
            black_boost: settings.last_state.black_boost,
            selected_preset: initial_preset,
            is_hdr_active: is_hdr,
            unified_hdr_bridge: settings.unified_hdr_bridge,
            hdr_exit_preset: settings.hdr_exit_preset,
            hotkeys_enabled,
            hotkey_config,
            editing_hotkeys: false,
            overdrive: settings.last_state.overdrive,
            blue_light: settings.last_state.blue_light,
            aimpoint: settings.last_state.aimpoint,
            hz_counter: settings.last_state.hz_counter,
            color_temp: settings.last_state.color_temp,
            gamma: settings.last_state.gamma,
            color_space: settings.last_state.color_space,
            selected_input: settings.last_state.selected_input,
            monitor_name: settings.last_state.monitor_name,
            red_gain: settings.last_state.red_gain,
            green_gain: settings.last_state.green_gain,
            blue_gain: settings.last_state.blue_gain,
            status_text: "Connected via DDC/CI".into(),
            tx_cmd,
            rx_status,
            rx_state,
            last_b_change: None,
            last_c_change: None,
            last_v_change: None,
            last_bb_change: None,
            last_rg_change: None,
            last_gg_change: None,
            last_bg_change: None,
            is_syncing: false,
            sync_started_at: None,
            sync_counter: 0,
            pending_sync_id: None,
            toast_message: None,
            last_user_b_edit: past,
            last_user_c_edit: past,
            last_user_v_edit: past,
            last_user_bb_edit: past,
            last_user_preset_edit: past,
            last_user_rg_edit: past,
            last_user_gg_edit: past,
            last_user_bg_edit: past,
            last_user_misc_edit: past,
            created_at: Instant::now(),
            last_frame_instant: Instant::now(),
            has_been_focused: false,
            is_pinned: settings.is_pinned,
            low_gpu_mode,
            detected_refresh_rate,
            report_modal: None,
            rx_report,
            update_state: UpdateCheckState::Idle,
            show_update_modal: false,
            tx_update,
            rx_update,
            app_rules_config: crate::app_rules::AppRulesConfig::load(),
            show_app_rules_window: false,
            app_rule_exe_input: String::new(),
            app_rule_mode_input: "Action".to_string(),
            app_rule_exit_input: "Keep".to_string(),
            app_rule_brightness_input: None,
            app_rule_bluelight_input: None,
            app_rule_running_apps: Vec::new(),
            app_rule_running_filter: String::new(),
            loading_running_apps: false,
            show_running_apps_picker: false,
            browsing_exe: false,
            tx_browse_exe,
            rx_browse_exe,
            tx_running_apps,
            rx_running_apps,
            ui_scale: settings.ui_scale.clamp(0.9, 1.4),
            base_pixels_per_point,
            available_monitors,
            selected_monitor_idx,
            selected_monitor_idx_shared,
            active_app_rule: crate::app_rules::ActiveAppRuleStatus::load(),
            last_active_rule_check: Instant::now(),
        }
    }

    fn save_settings(&self) {
        let settings = GuiSettings {
            theme: self.theme,
            unified_hdr_bridge: self.unified_hdr_bridge,
            low_gpu_mode: self.low_gpu_mode,
            is_pinned: self.is_pinned,
            hdr_exit_preset: self.hdr_exit_preset.clone(),
            ui_scale: self.ui_scale,
            last_state: CachedMonitorState {
                brightness: self.brightness,
                contrast: self.contrast,
                volume: self.volume,
                is_muted: self.is_muted,
                black_boost: self.black_boost,
                selected_preset: self.selected_preset.clone(),
                overdrive: self.overdrive,
                blue_light: self.blue_light,
                aimpoint: self.aimpoint,
                hz_counter: self.hz_counter,
                color_temp: self.color_temp.clone(),
                gamma: self.gamma.clone(),
                color_space: self.color_space.clone(),
                selected_input: self.selected_input.clone(),
                monitor_name: self.monitor_name.clone(),
                red_gain: self.red_gain,
                green_gain: self.green_gain,
                blue_gain: self.blue_gain,
            },
        };
        let _ = settings.save();
    }

    fn send_cmd(&mut self, args: &[&str]) {
        let first_arg = args.first().copied().unwrap_or_default();
        let is_blocking_sync = matches!(first_arg, "preset" | "hdr" | "reset" | "sync");
        let is_sync_trigger = is_blocking_sync
            || matches!(
                first_arg,
                "od" | "bluelight" | "colortemp" | "gamma" | "colorspace" | "input"
                    | "brightness" | "contrast" | "sdr" | "gain" | "rgb" | "red"
                    | "green" | "blue" | "bb" | "blackboost" | "aim" | "refreshnum" | "mute"
            );
        let id = if is_sync_trigger {
            self.sync_counter += 1;
            let cur_id = self.sync_counter;
            self.pending_sync_id = Some(cur_id);
            if is_blocking_sync {
                self.is_syncing = true;
                self.sync_started_at = Some(Instant::now());
            }
            Some(cur_id)
        } else {
            None
        };
        let mut vec: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        let supports_spec = matches!(
            first_arg,
            "brightness" | "contrast" | "volume" | "mute" | "preset" | "input"
                | "od" | "blackboost" | "bb" | "aim" | "refreshnum" | "bluelight"
                | "colortemp" | "gamma" | "colorspace" | "unlock" | "keylock"
                | "power" | "diag" | "energy" | "reset" | "gain" | "rgb" | "red"
                | "green" | "blue" | "sync"
        );
        if supports_spec && self.available_monitors.len() > 1 {
            vec.push(self.selected_monitor_idx.to_string());
        }
        let target_mon = if self.available_monitors.is_empty() {
            None
        } else {
            Some(self.selected_monitor_idx)
        };
        let _ = self.tx_cmd.send((vec, id, target_mon));
    }

    fn refresh_hardware(&mut self) {
        self.sync_counter += 1;
        let id = self.sync_counter;
        self.pending_sync_id = Some(id);
        self.is_syncing = true;
        self.sync_started_at = Some(Instant::now());
        let past = Instant::now() - Duration::from_secs(10);
        self.last_user_b_edit = past;
        self.last_user_c_edit = past;
        self.last_user_v_edit = past;
        self.last_user_bb_edit = past;
        self.last_user_preset_edit = past;
        self.last_user_rg_edit = past;
        self.last_user_gg_edit = past;
        self.last_user_bg_edit = past;
        self.last_user_misc_edit = past;
        let target_mon = if self.available_monitors.is_empty() {
            None
        } else {
            Some(self.selected_monitor_idx)
        };
        let _ = self.tx_cmd.send((vec!["refresh_state".into()], Some(id), target_mon));
    }

    fn refresh_running_apps_async(&mut self) {
        if self.loading_running_apps {
            return;
        }
        self.loading_running_apps = true;
        let tx = self.tx_running_apps.clone();
        std::thread::spawn(move || {
            let apps = crate::app_rules::list_visible_running_apps();
            let _ = tx.send(apps);
        });
    }

    fn start_update_check(&mut self) {
        self.update_state = UpdateCheckState::Checking {
            started_at: Instant::now(),
        };
        self.show_toast("Checking for updates...");
        let tx = self.tx_update.clone();
        std::thread::spawn(move || {
            let cur = env!("CARGO_PKG_VERSION");
            match fetch_latest_release() {
                Ok((tag, url, asset_url, notes)) => match (parse_semver(&tag), parse_semver(cur)) {
                    (Some(remote_v), Some(local_v)) if remote_v > local_v => {
                        let _ = tx.send(UpdateCheckState::Available {
                            version: tag,
                            url,
                            asset_url,
                            notes,
                        });
                    }
                    (Some(_), _) => {
                        let _ = tx.send(UpdateCheckState::UpToDate(cur.to_string()));
                    }
                    _ => {
                        let _ = tx.send(UpdateCheckState::Error {
                            message: format!("Unrecognized release tag '{tag}'"),
                            version: None,
                            url: Some(url),
                            asset_url: None,
                        });
                    }
                },
                Err(e) => {
                    let _ = tx.send(UpdateCheckState::Error {
                        message: e,
                        version: None,
                        url: Some(REPO_RELEASES_PAGE.to_string()),
                        asset_url: None,
                    });
                }
            }
        });
    }

    fn start_update_install(&mut self, version: String, url: String, asset_url: Option<String>) {
        self.update_state = UpdateCheckState::Installing {
            version: version.clone(),
            url: url.clone(),
            asset_url: asset_url.clone(),
            status: format!("Starting download of {version}..."),
        };
        self.show_update_modal = true;
        let tx = self.tx_update.clone();
        std::thread::spawn(move || {
            match download_and_install_update(&version, &url, asset_url.as_deref(), &tx) {
                Ok(installed_path) => {
                    let _ = tx.send(UpdateCheckState::Installed {
                        version,
                        installed_path,
                    });
                }
                Err(e) => {
                    let _ = tx.send(UpdateCheckState::Error {
                        message: e,
                        version: Some(version),
                        url: Some(url),
                        asset_url,
                    });
                }
            }
        });
    }
}

impl eframe::App for AcerQuickSettingsApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Non-blocking repaint cadence (never sleep on the UI thread)
        if self.low_gpu_mode {
            ctx.request_repaint_after(Duration::from_millis(33));
        } else {
            let frame_ms = (1000 / self.detected_refresh_rate.max(60)).max(1) as u64;
            ctx.request_repaint_after(Duration::from_millis(frame_ms));
        }
        self.last_frame_instant = Instant::now();

        // Track when window actually gains focus
        if ctx.input(|i| i.viewport().focused == Some(true)) {
            self.has_been_focused = true;
        }

        // Apply UI Scale cleanly
        let target_ppp = self.base_pixels_per_point * self.ui_scale;
        if (ctx.pixels_per_point() - target_ppp).abs() > 0.01 {
            ctx.set_pixels_per_point(target_ppp);
        }

        // 1. Dismiss on Escape Key
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.show_update_modal {
                if !matches!(self.update_state, UpdateCheckState::Installing { .. }) {
                    self.show_update_modal = false;
                }
            } else if self.show_app_rules_window {
                self.show_app_rules_window = false;
                self.browsing_exe = false;
            } else if self.editing_hotkeys {
                self.editing_hotkeys = false;
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
        }

        // 2. Auto-dismiss on outside click / focus loss ONLY if not pinned, no popup/dialog open, has been focused, and after 1500ms grace period
        if !self.is_pinned && !self.show_update_modal && !self.show_app_rules_window && !self.editing_hotkeys && !self.browsing_exe && self.has_been_focused && self.created_at.elapsed() > Duration::from_millis(1500) {
            let lost_focus = ctx.input(|i| i.viewport().focused == Some(false));
            if lost_focus {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }

            #[cfg(windows)]
            {
                use std::os::windows::ffi::OsStrExt;
                use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
                use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, GetCursorPos, GetWindowRect};
                use windows_sys::Win32::Foundation::{POINT, RECT};

                let l_down = (unsafe { GetAsyncKeyState(VK_LBUTTON as i32) } as u16 & 0x8000) != 0;
                let r_down = (unsafe { GetAsyncKeyState(VK_RBUTTON as i32) } as u16 & 0x8000) != 0;

                if l_down || r_down {
                    unsafe {
                        let mut pt: POINT = std::mem::zeroed();
                        if GetCursorPos(&mut pt) != 0 {
                            let title: Vec<u16> = std::ffi::OsStr::new("Acer Display Center")
                                .encode_wide()
                                .chain(Some(0))
                                .collect();
                            let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
                            if hwnd != 0 as _ {
                                let mut rect: RECT = std::mem::zeroed();
                                if GetWindowRect(hwnd, &mut rect) != 0 {
                                    let inside_gui = pt.x >= rect.left && pt.x <= rect.right && pt.y >= rect.top && pt.y <= rect.bottom;
                                    if !inside_gui {
                                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                        return;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        let now = Instant::now();

        while let Ok(msg) = self.rx_status.try_recv() {
            self.status_text = msg;
        }

        while let Ok((title, body)) = self.rx_report.try_recv() {
            self.report_modal = Some((title, body));
        }

        while let Ok(st) = self.rx_update.try_recv() {
            match &st {
                UpdateCheckState::UpToDate(v) => self.show_toast(format!("Up to date (v{v})")),
                UpdateCheckState::Available { version, .. } => {
                    self.show_toast(format!("Update available: {version}!"));
                    self.show_update_modal = true;
                }
                UpdateCheckState::Installed { version, .. } => {
                    self.show_toast(format!("Installed {version}! Restart to apply."));
                    self.show_update_modal = true;
                }
                UpdateCheckState::Error { message, .. } => {
                    self.show_toast(format!("Update failed: {message}"));
                }
                _ => {}
            }
            self.update_state = st;
        }

        // Timeout stuck update checks after 20s so spinner never hangs forever
        if let UpdateCheckState::Checking { started_at } = &self.update_state {
            if started_at.elapsed() > Duration::from_secs(20) {
                self.update_state = UpdateCheckState::Error {
                    message: "Update check timed out".to_string(),
                    version: None,
                    url: Some(REPO_RELEASES_PAGE.to_string()),
                    asset_url: None,
                };
                self.show_toast("Update check timed out");
            }
        }

        while let Ok(maybe_path) = self.rx_browse_exe.try_recv() {
            self.browsing_exe = false;
            if self.show_app_rules_window {
                if let Some(path) = maybe_path {
                    self.app_rule_exe_input = path;
                }
            }
        }

        while let Ok(apps) = self.rx_running_apps.try_recv() {
            self.loading_running_apps = false;
            self.app_rule_running_apps = apps;
        }

        if now.duration_since(self.last_active_rule_check) >= Duration::from_millis(1500) {
            self.last_active_rule_check = now;
            self.active_app_rule = crate::app_rules::ActiveAppRuleStatus::load();
        }

        // Safety timeout for sync spinner (max 6s)
        if let Some(t) = self.sync_started_at {
            if t.elapsed() > Duration::from_secs(6) {
                self.is_syncing = false;
                self.sync_started_at = None;
                self.pending_sync_id = None;
            }
        }

        let mut had_state_change = false;
        while let Ok(st) = self.rx_state.try_recv() {
            let is_current_sync_reply = match (st.sync_id, self.pending_sync_id) {
                (Some(sid), Some(pid)) => sid == pid,
                _ => false,
            };
            // Ignore stale sync replies from superseded commands
            if st.sync_id.is_some() && !is_current_sync_reply {
                continue;
            }
            let has_fields = st.brightness.is_some()
                || st.contrast.is_some()
                || st.volume.is_some()
                || st.is_muted.is_some()
                || st.black_boost.is_some()
                || st.is_hdr_active.is_some()
                || st.selected_preset.is_some()
                || st.overdrive.is_some()
                || st.blue_light.is_some()
                || st.color_temp.is_some()
                || st.gamma.is_some()
                || st.color_space.is_some()
                || st.input.is_some()
                || st.monitor_name.is_some()
                || st.red_gain.is_some()
                || st.green_gain.is_some()
                || st.blue_gain.is_some();
            if has_fields {
                had_state_change = true;
            }
            let misc_ok = is_current_sync_reply || now.duration_since(self.last_user_misc_edit) > Duration::from_millis(600);
            if let Some(b) = st.brightness {
                if (is_current_sync_reply || now.duration_since(self.last_user_b_edit) > Duration::from_millis(600)) && self.last_b_change.is_none() {
                    self.brightness = b;
                }
            }
            if let Some(c) = st.contrast {
                if (is_current_sync_reply || now.duration_since(self.last_user_c_edit) > Duration::from_millis(600)) && self.last_c_change.is_none() {
                    self.contrast = c;
                }
            }
            if let Some(v) = st.volume {
                if (is_current_sync_reply || now.duration_since(self.last_user_v_edit) > Duration::from_millis(600)) && self.last_v_change.is_none() {
                    self.volume = v;
                }
            }
            if let Some(m) = st.is_muted {
                if misc_ok { self.is_muted = m; }
            }
            if let Some(bb) = st.black_boost {
                if (is_current_sync_reply || now.duration_since(self.last_user_bb_edit) > Duration::from_millis(600)) && self.last_bb_change.is_none() {
                    self.black_boost = bb;
                }
            }
            if let Some(hdr) = st.is_hdr_active {
                if is_current_sync_reply || now.duration_since(self.last_user_preset_edit) > Duration::from_millis(600) {
                    self.is_hdr_active = hdr;
                }
            }
            if let Some(p) = st.selected_preset {
                if is_current_sync_reply || now.duration_since(self.last_user_preset_edit) > Duration::from_millis(600) {
                    self.selected_preset = p;
                }
            }
            if let Some(od) = st.overdrive {
                if misc_ok { self.overdrive = od; }
            }
            if let Some(ap) = st.aimpoint {
                if misc_ok { self.aimpoint = ap; }
            }
            if let Some(bl) = st.blue_light {
                if misc_ok { self.blue_light = bl; }
            }
            if let Some(ct) = st.color_temp {
                if misc_ok { self.color_temp = ct; }
            }
            if let Some(gm) = st.gamma {
                if misc_ok { self.gamma = gm; }
            }
            if let Some(cs) = st.color_space {
                if misc_ok { self.color_space = cs; }
            }
            if let Some(inp) = st.input {
                if misc_ok { self.selected_input = inp; }
            }
            if let Some(name) = st.monitor_name { self.monitor_name = name; }
            if let Some(r) = st.red_gain {
                if (is_current_sync_reply || now.duration_since(self.last_user_rg_edit) > Duration::from_millis(600)) && self.last_rg_change.is_none() {
                    self.red_gain = r;
                }
            }
            if let Some(g) = st.green_gain {
                if (is_current_sync_reply || now.duration_since(self.last_user_gg_edit) > Duration::from_millis(600)) && self.last_gg_change.is_none() {
                    self.green_gain = g;
                }
            }
            if let Some(b) = st.blue_gain {
                if (is_current_sync_reply || now.duration_since(self.last_user_bg_edit) > Duration::from_millis(600)) && self.last_bg_change.is_none() {
                    self.blue_gain = b;
                }
            }
            if let Some(mons) = st.available_monitors {
                self.available_monitors = mons;
                if self.selected_monitor_idx >= self.available_monitors.len() && !self.available_monitors.is_empty() {
                    self.selected_monitor_idx = 0;
                    self.selected_monitor_idx_shared.store(0, std::sync::atomic::Ordering::SeqCst);
                }
            }
            if let Some(stat) = st.status { self.status_text = stat; }

            // Clear is_syncing only AFTER applying the matching reply
            if is_current_sync_reply {
                self.is_syncing = false;
                self.pending_sync_id = None;
            }
        }

        if had_state_change {
            self.save_settings();
        }

        // Debounced Sliders
        if let Some((time, val)) = self.last_b_change {
            if now.duration_since(time) >= Duration::from_millis(80) {
                if self.is_hdr_active {
                    self.send_cmd(&["sdr", &val.to_string()]);
                } else {
                    self.send_cmd(&["brightness", &val.to_string()]);
                }
                self.last_b_change = None;
                self.save_settings();
            }
        }
        if let Some((time, val)) = self.last_c_change {
            if now.duration_since(time) >= Duration::from_millis(80) {
                self.send_cmd(&["contrast", &val.to_string()]);
                self.last_c_change = None;
                self.save_settings();
            }
        }
        if let Some((time, val)) = self.last_v_change {
            if now.duration_since(time) >= Duration::from_millis(80) {
                self.send_cmd(&["volume", &val.to_string()]);
                self.last_v_change = None;
                self.save_settings();
            }
        }
        if let Some((time, val)) = self.last_rg_change {
            if now.duration_since(time) >= Duration::from_millis(80) {
                self.send_cmd(&["gain", "red", &val.to_string()]);
                self.last_rg_change = None;
                self.save_settings();
            }
        }
        if let Some((time, val)) = self.last_gg_change {
            if now.duration_since(time) >= Duration::from_millis(80) {
                self.send_cmd(&["gain", "green", &val.to_string()]);
                self.last_gg_change = None;
                self.save_settings();
            }
        }
        if let Some((time, val)) = self.last_bg_change {
            if now.duration_since(time) >= Duration::from_millis(80) {
                self.send_cmd(&["gain", "blue", &val.to_string()]);
                self.last_bg_change = None;
                self.save_settings();
            }
        }
        if let Some((time, val)) = self.last_bb_change {
            if now.duration_since(time) >= Duration::from_millis(80) {
                self.send_cmd(&["bb", &val.to_string()]);
                self.last_bb_change = None;
                self.save_settings();
            }
        }

        let theme = self.theme;
        let accent = theme.primary();

        // Dark Studio Aesthetic Visuals
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(11, 13, 18);
        visuals.window_fill = Color32::from_rgb(11, 13, 18);
        visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(18, 21, 28);
        visuals.widgets.noninteractive.rounding = Rounding::same(6.0);
        visuals.widgets.inactive.rounding = Rounding::same(6.0);
        visuals.widgets.hovered.rounding = Rounding::same(6.0);
        visuals.widgets.active.rounding = Rounding::same(6.0);
        visuals.selection.bg_fill = accent;
        visuals.override_text_color = Some(theme.text_primary());
        ctx.set_visuals(visuals);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(theme.canvas_bg())
                    .stroke(Stroke::new(1.0_f32, theme.surface_border()))
                    .rounding(Rounding::same(10.0))
                    .inner_margin(Margin::symmetric(14.0, 12.0)),
            )
            .show(ctx, |ui| {
                let min_sync_dur = Duration::from_millis(2200);
                let is_animating_sync = self.is_syncing || self.sync_started_at.map(|t| t.elapsed() < min_sync_dur).unwrap_or(false);
                if is_animating_sync {
                    if self.low_gpu_mode {
                        ctx.request_repaint_after(Duration::from_millis(33));
                    } else {
                        ctx.request_repaint();
                    }
                } else {
                    self.sync_started_at = None;
                }

                // Header Bar with Drag handle, Sync, Theme Cycler, and Pin
                let header_rect = ui.horizontal(|ui| {
                    // Tight horizontal spacing for header bar so titles and actions never collide
                    ui.spacing_mut().item_spacing.x = 4.0;

                    // Left: Logo Dot & Title
                    let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), egui::Sense::hover());
                    ui.painter().circle_filled(dot_rect.center(), 3.5, accent);
                    ui.add_space(1.0);
                    ui.label(egui::RichText::new("ACER DISPLAY CENTER").strong().size(11.0).color(Color32::WHITE));
                    ui.label(egui::RichText::new("·").size(10.5).color(Color32::from_rgb(70, 75, 90)));
                    let model_str = if self.monitor_name.contains("VG271U") || self.monitor_name.is_empty() || self.monitor_name.starts_with("Connected") {
                        "VG271U M3".to_string()
                    } else {
                        self.monitor_name.clone()
                    };
                    if self.available_monitors.len() > 1 {
                        let mon_badge = format!("{model_str} [{}/{}] ⇄", self.selected_monitor_idx + 1, self.available_monitors.len());
                        if ui.add(
                            egui::Button::new(egui::RichText::new(mon_badge).strong().size(10.0).color(accent))
                                .fill(Color32::from_rgb(18, 24, 34))
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 46, 64)))
                                .rounding(Rounding::same(4.0))
                                .min_size(Vec2::new(60.0, 20.0)),
                        ).on_hover_text("Click to switch controlled monitor").clicked() && !is_animating_sync {
                            self.selected_monitor_idx = (self.selected_monitor_idx + 1) % self.available_monitors.len();
                            self.selected_monitor_idx_shared.store(self.selected_monitor_idx, std::sync::atomic::Ordering::SeqCst);
                            let name = self.available_monitors[self.selected_monitor_idx].clone();
                            self.monitor_name = name.clone();
                            self.show_toast(format!("Switched to {name}"));
                            self.refresh_hardware();
                        }
                    } else {
                        ui.label(egui::RichText::new(model_str).strong().size(10.5).color(Color32::from_rgb(148, 163, 184)));
                    }

                    // Right: Actions Cluster (Right-to-Left)
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;

                        // 0. Close [ ✕ ] Button
                        let (close_rect, close_resp) = ui.allocate_exact_size(Vec2::new(22.0, 22.0), egui::Sense::click());
                        let is_close_hov = close_resp.hovered();
                        let close_bg = if is_close_hov { Color32::from_rgb(220, 38, 38) } else { Color32::from_rgb(22, 25, 34) };
                        let close_stroke = if is_close_hov { Stroke::new(1.0, Color32::from_rgb(239, 68, 68)) } else { Stroke::new(1.0, Color32::from_rgb(38, 44, 58)) };
                        let close_color = if is_close_hov { Color32::WHITE } else { Color32::from_rgb(148, 163, 184) };

                        ui.painter().rect_filled(close_rect, Rounding::same(4.0), close_bg);
                        ui.painter().rect_stroke(close_rect, Rounding::same(4.0), close_stroke);
                        let pad = 6.5;
                        ui.painter().line_segment(
                            [
                                Pos2::new(close_rect.left() + pad, close_rect.top() + pad),
                                Pos2::new(close_rect.right() - pad, close_rect.bottom() - pad),
                            ],
                            Stroke::new(1.4, close_color),
                        );
                        ui.painter().line_segment(
                            [
                                Pos2::new(close_rect.left() + pad, close_rect.bottom() - pad),
                                Pos2::new(close_rect.right() - pad, close_rect.top() + pad),
                            ],
                            Stroke::new(1.4, close_color),
                        );
                        if close_resp.clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }

                        // 1. Pin [ 📌 ] Button (Prevents auto-dismiss)
                        let (pin_rect, pin_resp) = ui.allocate_exact_size(Vec2::new(22.0, 22.0), egui::Sense::click());
                        let is_pin_hov = pin_resp.hovered();
                        let pin_bg = if self.is_pinned { theme.badge_bg() } else if is_pin_hov { Color32::from_rgb(34, 40, 56) } else { Color32::from_rgb(22, 25, 34) };
                        let pin_stroke = if self.is_pinned { Stroke::new(1.0, accent) } else { Stroke::new(1.0, Color32::from_rgb(38, 44, 58)) };
                        ui.painter().rect_filled(pin_rect, Rounding::same(4.0), pin_bg);
                        ui.painter().rect_stroke(pin_rect, Rounding::same(4.0), pin_stroke);
                        ui.painter().text(
                            pin_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "📌",
                            egui::FontId::proportional(10.5),
                            if self.is_pinned { Color32::WHITE } else { Color32::from_rgb(148, 163, 184) },
                        );
                        if pin_resp.clicked() {
                            self.is_pinned = !self.is_pinned;
                            self.save_settings();
                            if self.is_pinned {
                                self.show_toast("Window Pinned (Stays Open)");
                            } else {
                                self.show_toast("Window Unpinned (Auto-Dismiss Enabled)");
                            }
                        }

                        // 1b. Check / Install Updates Icon Button [ ⬇ ] / [ ⬆ ]
                        let (upd_rect, upd_resp) = ui.allocate_exact_size(Vec2::new(22.0, 22.0), egui::Sense::click());
                        let is_upd_hov = upd_resp.hovered();
                        let cur_ver = env!("CARGO_PKG_VERSION");
                        let (upd_bg, upd_stroke, upd_col, upd_tip) = match &self.update_state {
                            UpdateCheckState::Available { version, .. } => (
                                if is_upd_hov { Color32::from_rgb(20, 60, 44) } else { Color32::from_rgb(16, 44, 34) },
                                Stroke::new(1.0, Color32::from_rgb(16, 185, 129)),
                                Color32::from_rgb(52, 211, 153),
                                format!("Update available: {version} — Click to install (right-click to recheck)"),
                            ),
                            UpdateCheckState::Checking { .. } => (
                                Color32::from_rgb(22, 25, 34),
                                Stroke::new(1.0, accent),
                                accent,
                                "Checking GitHub Releases...".to_string(),
                            ),
                            UpdateCheckState::Installing { status, .. } => (
                                Color32::from_rgb(16, 44, 34),
                                Stroke::new(1.0, Color32::from_rgb(16, 185, 129)),
                                Color32::from_rgb(52, 211, 153),
                                format!("{status} — Click to view progress"),
                            ),
                            UpdateCheckState::Installed { version, .. } => (
                                if is_upd_hov { Color32::from_rgb(20, 60, 44) } else { Color32::from_rgb(16, 44, 34) },
                                Stroke::new(1.0, Color32::from_rgb(74, 222, 128)),
                                Color32::from_rgb(74, 222, 128),
                                format!("Installed {version} — Click to restart"),
                            ),
                            UpdateCheckState::UpToDate(v) => (
                                if is_upd_hov { Color32::from_rgb(28, 34, 48) } else { Color32::from_rgb(22, 25, 34) },
                                Stroke::new(1.0, if is_upd_hov { accent } else { Color32::from_rgb(38, 44, 58) }),
                                Color32::from_rgb(74, 222, 128),
                                format!("Up to date (v{v}) — Click to recheck"),
                            ),
                            UpdateCheckState::Error { message, version, .. } => (
                                if is_upd_hov { Color32::from_rgb(28, 34, 48) } else { Color32::from_rgb(22, 25, 34) },
                                Stroke::new(1.0, if is_upd_hov { accent } else { Color32::from_rgb(38, 44, 58) }),
                                Color32::from_rgb(248, 113, 113),
                                if version.is_some() {
                                    format!("Update failed ({message}) — Click to retry")
                                } else {
                                    format!("Update check failed ({message}) — Click to retry")
                                },
                            ),
                            UpdateCheckState::Idle => (
                                if is_upd_hov { Color32::from_rgb(28, 34, 48) } else { Color32::from_rgb(22, 25, 34) },
                                Stroke::new(1.0, if is_upd_hov { accent } else { Color32::from_rgb(38, 44, 58) }),
                                if is_upd_hov { Color32::WHITE } else { Color32::from_rgb(148, 163, 184) },
                                format!("Check for Updates (v{cur_ver})"),
                            ),
                        };
                        ui.painter().rect_filled(upd_rect, Rounding::same(4.0), upd_bg);
                        ui.painter().rect_stroke(upd_rect, Rounding::same(4.0), upd_stroke);
                        let c = upd_rect.center();
                        let stroke_ico = Stroke::new(1.6, upd_col);
                        match &self.update_state {
                            UpdateCheckState::UpToDate(_) | UpdateCheckState::Installed { .. } => {
                                let p1 = c + Vec2::new(-4.0, 0.2);
                                let p2 = c + Vec2::new(-1.0, 3.2);
                                let p3 = c + Vec2::new(4.5, -3.2);
                                ui.painter().line_segment([p1, p2], stroke_ico);
                                ui.painter().line_segment([p2, p3], stroke_ico);
                            }
                            UpdateCheckState::Checking { .. } | UpdateCheckState::Installing { .. } => {
                                let angle = (ui.input(|i| i.time) * 10.0) as f32;
                                let r = 4.5;
                                ui.painter().circle_stroke(
                                    c,
                                    r,
                                    Stroke::new(1.2, Color32::from_rgba_unmultiplied(upd_col.r(), upd_col.g(), upd_col.b(), 80)),
                                );
                                let p1 = c + Vec2::new(angle.cos() * r, angle.sin() * r);
                                ui.painter().circle_filled(p1, 1.8, upd_col);
                            }
                            UpdateCheckState::Available { .. } => {
                                ui.painter().line_segment([c + Vec2::new(0.0, 4.5), c + Vec2::new(0.0, -4.0)], stroke_ico);
                                ui.painter().line_segment([c + Vec2::new(-3.5, -0.5), c + Vec2::new(0.0, -4.0)], stroke_ico);
                                ui.painter().line_segment([c + Vec2::new(3.5, -0.5), c + Vec2::new(0.0, -4.0)], stroke_ico);
                            }
                            _ => {
                                ui.painter().line_segment([c + Vec2::new(0.0, -4.5), c + Vec2::new(0.0, 2.0)], stroke_ico);
                                ui.painter().line_segment([c + Vec2::new(-3.2, -1.2), c + Vec2::new(0.0, 2.0)], stroke_ico);
                                ui.painter().line_segment([c + Vec2::new(3.2, -1.2), c + Vec2::new(0.0, 2.0)], stroke_ico);
                                ui.painter().line_segment([c + Vec2::new(-4.0, 4.5), c + Vec2::new(4.0, 4.5)], stroke_ico);
                            }
                        }
                        if upd_resp.secondary_clicked()
                            && !matches!(
                                self.update_state,
                                UpdateCheckState::Checking { .. } | UpdateCheckState::Installing { .. }
                            )
                        {
                            self.start_update_check();
                        } else if upd_resp.clicked() {
                            match &self.update_state {
                                UpdateCheckState::Available { .. }
                                | UpdateCheckState::Installing { .. }
                                | UpdateCheckState::Installed { .. } => {
                                    self.show_update_modal = true;
                                }
                                UpdateCheckState::Error { version: Some(_), .. } => {
                                    self.show_update_modal = true;
                                }
                                UpdateCheckState::Checking { .. } => {}
                                _ => {
                                    self.start_update_check();
                                }
                            }
                        }
                        upd_resp.on_hover_text(upd_tip);

                        // 2. Sync Button with Live Dynamic Spinner (Runs for >= 2.2s so user sees smooth feedback)
                        let (sync_rect, sync_resp) = ui.allocate_exact_size(
                            Vec2::new(if is_animating_sync { 54.0 } else { 40.0 }, 22.0),
                            egui::Sense::click(),
                        );
                        let is_sync_hov = sync_resp.hovered();
                        let sync_bg = if is_animating_sync {
                            Color32::from_rgba_unmultiplied(accent.r() / 6, accent.g() / 6, accent.b() / 6, 255)
                        } else if is_sync_hov {
                            Color32::from_rgb(22, 32, 48)
                        } else {
                            Color32::from_rgb(16, 24, 36)
                        };
                        let sync_stroke = if is_animating_sync {
                            Stroke::new(1.2, accent)
                        } else if is_sync_hov {
                            Stroke::new(1.0, accent)
                        } else {
                            Stroke::new(1.0, Color32::from_rgb(40, 52, 72))
                        };

                        ui.painter().rect_filled(sync_rect, Rounding::same(4.0), sync_bg);
                        ui.painter().rect_stroke(sync_rect, Rounding::same(4.0), sync_stroke);

                        if is_animating_sync {
                            let angle = (ui.input(|i| i.time) * 10.0) as f32;
                            let center = sync_rect.left_center() + Vec2::new(10.0, 0.0);
                            let r = 4.0;
                            ui.painter().circle_stroke(center, r, Stroke::new(1.2, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 100)));
                            let p1 = center + Vec2::new(angle.cos() * r, angle.sin() * r);
                            let p2 = center + Vec2::new((angle + 1.8).cos() * r, (angle + 1.8).sin() * r);
                            ui.painter().line_segment([p1, p2], Stroke::new(1.8, accent));
                            ui.painter().circle_filled(p1, 1.8, Color32::WHITE);

                            ui.painter().text(
                                Pos2::new(sync_rect.left() + 20.0, sync_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                "Syncing",
                                egui::FontId::proportional(9.5),
                                accent,
                            );
                        } else {
                            ui.painter().text(
                                sync_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                "Sync",
                                egui::FontId::proportional(10.0),
                                if is_sync_hov { accent } else { Color32::from_rgb(200, 215, 235) },
                            );
                        }

                        if sync_resp.clicked() && !is_animating_sync {
                            self.refresh_hardware();
                            self.show_toast("Syncing hardware registers (inputs locked)...");
                        }
                    });
                }).response.rect;

                // Drag window only when dragging empty header area (not stealing clicks on header buttons)
                if ui.rect_contains_pointer(header_rect)
                    && !ctx.is_using_pointer()
                    && ui.input(|i| i.pointer.primary_down() && i.pointer.delta().length_sq() > 2.0)
                {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }

                ui.add_space(8.0);

                // Keep report modal interactive even while a sync is running
                if self.report_modal.is_some() {
                    let mut close_report = false;
                    let mut copied_report = false;
                    if let Some((title, report_body)) = &self.report_modal {
                        ui.horizontal(|ui| {
                            let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), egui::Sense::hover());
                            ui.painter().circle_filled(dot_rect.center(), 3.0, accent);
                            ui.add_space(2.0);
                            ui.label(egui::RichText::new(title).strong().size(12.0).color(Color32::WHITE));

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.add(
                                    egui::Button::new(egui::RichText::new("✕ Back").size(10.5).color(Color32::WHITE))
                                        .fill(Color32::from_rgb(34, 40, 56))
                                        .rounding(Rounding::same(4.0))
                                        .min_size(Vec2::new(54.0, 22.0)),
                                ).clicked() {
                                    close_report = true;
                                }

                                if ui.add(
                                    egui::Button::new(egui::RichText::new("Copy").size(10.5).color(accent))
                                        .fill(Color32::from_rgb(18, 26, 38))
                                        .stroke(Stroke::new(1.0, accent))
                                        .rounding(Rounding::same(4.0))
                                        .min_size(Vec2::new(48.0, 22.0)),
                                ).clicked() {
                                    ui.output_mut(|o| o.copied_text = report_body.clone());
                                    copied_report = true;
                                }
                            });
                        });

                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(4.0);

                        egui::Frame::none()
                            .fill(Color32::from_rgb(14, 16, 22))
                            .stroke(Stroke::new(1.0, Color32::from_rgb(28, 34, 46)))
                            .rounding(Rounding::same(6.0))
                            .inner_margin(Margin::symmetric(10.0, 8.0))
                            .show(ui, |ui| {
                                egui::ScrollArea::vertical()
                                    .max_height(ui.available_height() - 40.0)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        ui.label(
                                            egui::RichText::new(report_body)
                                                .monospace()
                                                .size(10.0)
                                                .color(Color32::from_rgb(215, 225, 240)),
                                        );
                                    });
                            });
                    }
                    if close_report {
                        self.report_modal = None;
                    }
                    if copied_report {
                        self.show_toast("Report copied to clipboard");
                    }
                } else {
                    // Interactive dashboard controls disabled only during blocking mode-switch syncs
                    ui.add_enabled_ui(!is_animating_sync, |ui| {
                        // Pro Studio Left Icon Rail + Main Dashboard Canvas
                        let body_h = (ui.available_height() - 42.0).max(200.0);
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;

                            // Left Vertical Icon Rail
                            let rail_w = 54.0;
                            egui::Frame::none()
                                .fill(theme.surface_bg())
                                .stroke(Stroke::new(1.0_f32, theme.surface_border()))
                                .rounding(Rounding::same(8.0))
                                .inner_margin(Margin::symmetric(4.0, 6.0))
                                .show(ui, |ui| {
                                    ui.set_width(rail_w - 8.0);
                                    ui.set_height(body_h - 12.0);
                                    ui.vertical_centered(|ui| {
                                        let rail_items = [
                                            (Tab::Display, VectorIcon::Sun, "Display", theme.primary()),
                                            (Tab::Gaming, VectorIcon::Crosshair, "Gaming", theme.secondary()),
                                            (Tab::Color, VectorIcon::Palette, "Color", theme.tertiary()),
                                            (Tab::Auto, VectorIcon::Bolt, "Auto", theme.secondary()),
                                            (Tab::Tools, VectorIcon::Sliders, "Tools", theme.primary()),
                                        ];

                                        for (idx, (tab, icon, label, tab_col)) in rail_items.into_iter().enumerate() {
                                            let (btn_rect, resp) = ui.allocate_exact_size(Vec2::new(46.0, 50.0), egui::Sense::click());
                                            let is_sel = self.selected_tab == tab;
                                            let is_hov = resp.hovered();

                                            let bg = if is_sel {
                                                Color32::from_rgba_unmultiplied(tab_col.r() / 5, tab_col.g() / 5, tab_col.b() / 5, 255)
                                            } else if is_hov {
                                                Color32::from_rgb(22, 27, 38)
                                            } else {
                                                Color32::TRANSPARENT
                                            };
                                            let stroke = if is_sel {
                                                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(tab_col.r(), tab_col.g(), tab_col.b(), 170))
                                            } else {
                                                Stroke::NONE
                                            };
                                            ui.painter().rect(btn_rect, Rounding::same(6.0), bg, stroke);

                                            if is_sel {
                                                let bar = Rect::from_min_size(
                                                    Pos2::new(btn_rect.left() + 1.5, btn_rect.top() + 11.0),
                                                    Vec2::new(3.0, 28.0),
                                                );
                                                ui.painter().rect_filled(bar, Rounding::same(1.5), tab_col);
                                            }

                                            let icon_col = if is_sel || is_hov {
                                                tab_col
                                            } else {
                                                Color32::from_rgba_unmultiplied(tab_col.r(), tab_col.g(), tab_col.b(), 175)
                                            };
                                            draw_vector_icon(
                                                ui.painter(),
                                                icon,
                                                Pos2::new(btn_rect.center().x, btn_rect.top() + 19.0),
                                                8.0,
                                                icon_col,
                                            );

                                            ui.painter().text(
                                                Pos2::new(btn_rect.center().x, btn_rect.bottom() - 10.0),
                                                egui::Align2::CENTER_CENTER,
                                                label,
                                                egui::FontId::proportional(9.0),
                                                if is_sel { Color32::WHITE } else { icon_col },
                                            );

                                            if resp.clicked() {
                                                self.selected_tab = tab;
                                            }
                                            if idx < 4 {
                                                ui.add_space(4.0);
                                            }
                                        }

                                        // Bottom Utility Dock inside Left Rail (fills empty space cleanly)
                                        ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                                            ui.add_space(2.0);
                                            // 1. Display Off quick button (vector power icon — avoids missing U+23FB glyph on Linux)
                                            let (pwr_rect, pwr_resp) = ui.allocate_exact_size(Vec2::new(44.0, 34.0), egui::Sense::click());
                                            let pwr_col = Color32::from_rgb(248, 113, 113);
                                            let pwr_bg = if pwr_resp.hovered() { Color32::from_rgb(44, 20, 24) } else { Color32::from_rgb(22, 16, 20) };
                                            let pwr_stroke = if pwr_resp.hovered() { Color32::from_rgb(239, 68, 68) } else { Color32::from_rgb(68, 30, 36) };
                                            ui.painter().rect(pwr_rect, Rounding::same(6.0), pwr_bg, Stroke::new(1.0_f32, pwr_stroke));
                                            let pc = Pos2::new(pwr_rect.center().x, pwr_rect.top() + 11.5);
                                            let pr = 4.6;
                                            let ps = Stroke::new(1.4_f32, pwr_col);
                                            let segs = 14;
                                            let start_a = -std::f32::consts::FRAC_PI_2 + 0.62;
                                            let span_a = std::f32::consts::TAU - 1.24;
                                            for s_idx in 0..segs {
                                                let a0 = start_a + (s_idx as f32 / segs as f32) * span_a;
                                                let a1 = start_a + ((s_idx + 1) as f32 / segs as f32) * span_a;
                                                ui.painter().line_segment(
                                                    [pc + Vec2::new(a0.cos() * pr, a0.sin() * pr), pc + Vec2::new(a1.cos() * pr, a1.sin() * pr)],
                                                    ps,
                                                );
                                            }
                                            ui.painter().line_segment(
                                                [Pos2::new(pc.x, pc.y - pr - 1.0), Pos2::new(pc.x, pc.y + 0.2)],
                                                ps,
                                            );
                                            ui.painter().text(
                                                Pos2::new(pwr_rect.center().x, pwr_rect.bottom() - 8.0),
                                                egui::Align2::CENTER_CENTER,
                                                "Off",
                                                egui::FontId::proportional(9.0),
                                                pwr_col,
                                            );
                                            if pwr_resp.on_hover_text("Turn monitor display off (standby)").clicked() {
                                                self.show_toast("Monitor Powering Off (DDC/CI)");
                                                self.send_cmd(&["power", "off"]);
                                            }

                                            ui.add_space(4.0);

                                            // 2. Low GPU quick toggle
                                            let (gpu_rect, gpu_resp) = ui.allocate_exact_size(Vec2::new(44.0, 32.0), egui::Sense::click());
                                            let gpu_col = if self.low_gpu_mode { Color32::from_rgb(74, 222, 128) } else { theme.secondary() };
                                            let gpu_bg = if self.low_gpu_mode { Color32::from_rgb(16, 44, 30) } else if gpu_resp.hovered() { Color32::from_rgb(24, 30, 42) } else { Color32::from_rgb(18, 22, 32) };
                                            ui.painter().rect(gpu_rect, Rounding::same(6.0), gpu_bg, Stroke::new(1.0_f32, if self.low_gpu_mode { Color32::from_rgb(34, 197, 94) } else { theme.surface_border() }));
                                            ui.painter().text(
                                                gpu_rect.center(),
                                                egui::Align2::CENTER_CENTER,
                                                if self.low_gpu_mode { "30 FPS" } else { "Max Hz" },
                                                egui::FontId::proportional(9.0),
                                                gpu_col,
                                            );
                                            if gpu_resp.on_hover_text("Toggle Low GPU Mode (30 FPS vs Native Hz)").clicked() {
                                                self.low_gpu_mode = !self.low_gpu_mode;
                                                self.save_settings();
                                                self.show_toast(if self.low_gpu_mode { "Low GPU Mode: 30 FPS".into() } else { format!("Native {} Hz FPS", self.detected_refresh_rate) });
                                            }

                                            ui.add_space(4.0);

                                            // 3. Dual-tone Theme cycler
                                            let (th_rect, th_resp) = ui.allocate_exact_size(Vec2::new(44.0, 34.0), egui::Sense::click());
                                            let th_bg = if th_resp.hovered() { Color32::from_rgb(26, 32, 46) } else { Color32::from_rgb(18, 22, 32) };
                                            ui.painter().rect(th_rect, Rounding::same(6.0), th_bg, Stroke::new(1.0_f32, theme.surface_border()));
                                            ui.painter().circle_filled(Pos2::new(th_rect.center().x - 5.0, th_rect.top() + 11.0), 3.6, theme.primary());
                                            ui.painter().circle_filled(Pos2::new(th_rect.center().x + 5.0, th_rect.top() + 11.0), 3.0, theme.secondary());
                                            ui.painter().text(
                                                Pos2::new(th_rect.center().x, th_rect.bottom() - 8.0),
                                                egui::Align2::CENTER_CENTER,
                                                "Theme",
                                                egui::FontId::proportional(8.5),
                                                Color32::from_rgb(180, 195, 215),
                                            );
                                            if th_resp.on_hover_text("Cycle color theme").clicked() {
                                                self.theme = self.theme.next();
                                                self.save_settings();
                                                self.show_toast(format!("Theme: {}", self.theme.name()));
                                            }
                                        });
                                    });
                                });

                            // Right Dashboard Content Area
                            ui.vertical(|ui| {
                                let content_w = ui.available_width();
                                ui.set_width(content_w);
                                egui::ScrollArea::vertical()
                                    .id_source("main_tab_scroll")
                                    .max_height(body_h)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        match self.selected_tab {
                                            Tab::Display => self.render_display_tab(ui, accent),
                                            Tab::Gaming => self.render_gaming_tab(ui, accent),
                                            Tab::Color => self.render_color_tab(ui, accent),
                                            Tab::Auto => self.render_auto_tab(ui, accent),
                                            Tab::Tools => self.render_tools_tab(ui, accent),
                                        }
                                    });
                            });
                        });
                    });
                }

                // Floating Action Toast Capsule
                let mut clear_toast = false;
                if let Some((msg, created)) = &self.toast_message {
                    let elapsed = created.elapsed().as_secs_f32();
                    if elapsed < 2.2 {
                        let alpha = if elapsed < 0.2 {
                            elapsed / 0.2
                        } else if elapsed > 1.8 {
                            (2.2 - elapsed) / 0.4
                        } else {
                            1.0
                        };

                        let toast_h = 30.0;
                        let toast_w = (ui.available_width() - 48.0).max(200.0);
                        let toast_rect = Rect::from_center_size(
                            Pos2::new(ui.min_rect().center().x, ui.max_rect().bottom() - 54.0),
                            Vec2::new(toast_w, toast_h),
                        );

                        let bg_color = Color32::from_rgba_unmultiplied(15, 19, 28, (246.0 * alpha) as u8);
                        let border_color = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), (220.0 * alpha) as u8);
                        let text_color = Color32::from_rgba_unmultiplied(255, 255, 255, (255.0 * alpha) as u8);
                        let display_msg = if msg.chars().count() > 56 {
                            let mut s: String = msg.chars().take(55).collect();
                            s.push('…');
                            s
                        } else {
                            msg.clone()
                        };

                        ui.painter().rect_filled(toast_rect, Rounding::same(8.0), bg_color);
                        ui.painter().rect_stroke(toast_rect, Rounding::same(8.0), Stroke::new(1.2_f32, border_color));
                        ui.painter().text(
                            toast_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            display_msg,
                            egui::FontId::proportional(11.0),
                            text_color,
                        );
                    } else {
                        clear_toast = true;
                    }
                }
                if clear_toast {
                    self.toast_message = None;
                }

                // Bottom Live Hardware Status Bar
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        let dot_color = if self.is_hdr_active { Color32::from_rgb(34, 197, 94) } else { accent };
                        let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), egui::Sense::hover());
                        ui.painter().circle_filled(dot_rect.center(), 3.0, dot_color);

                        let hdr_txt = if self.is_hdr_active { "HDR ACTIVE" } else { "HDR OFF" };
                        ui.label(egui::RichText::new(hdr_txt).size(9.5).color(Color32::from_rgb(148, 163, 184)));
                        ui.label(egui::RichText::new("|").size(9.5).color(Color32::from_rgb(50, 55, 68)));
                        ui.label(egui::RichText::new(format!("Preset: {}", self.selected_preset)).strong().size(9.5).color(accent));
                        ui.label(egui::RichText::new("|").size(9.5).color(Color32::from_rgb(50, 55, 68)));
                        let (status_display, status_color) = if is_animating_sync {
                            ("🔄 Syncing... (locked)".to_string(), accent)
                        } else if let Some(active) = &self.active_app_rule {
                            (format!("⚡ {}", active.exe_name), accent)
                        } else {
                            (self.status_text.clone(), Color32::from_rgb(120, 130, 150))
                        };
                        ui.label(egui::RichText::new(status_display).size(9.0).color(status_color));
                        ui.label(egui::RichText::new("|").size(9.5).color(Color32::from_rgb(50, 55, 68)));
                        let fps_mode_str = if self.low_gpu_mode { "🍃 30 FPS".to_string() } else { format!("⚡ {} Hz", self.detected_refresh_rate) };
                        ui.label(egui::RichText::new(fps_mode_str).size(9.0).color(if self.low_gpu_mode { Color32::from_rgb(34, 197, 94) } else { accent }));
                    });
                    ui.separator();
                });
            });

        if self.show_update_modal {
            self.render_update_modal(ctx, accent);
        }
        if self.show_app_rules_window {
            self.render_app_rules_popup(ctx, accent);
        }
        if self.editing_hotkeys {
            self.render_hotkeys_popup(ctx, accent);
        }
    }
}

impl AcerQuickSettingsApp {
    fn render_card_button(
        ui: &mut egui::Ui,
        id: egui::Id,
        text: &str,
        is_selected: bool,
        size: Vec2,
        accent: Color32,
    ) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
        let is_hovered = response.hovered();

        let anim_val = ui.ctx().animate_value_with_time(id, if is_selected { 1.0 } else if is_hovered { 0.4 } else { 0.0 }, 0.12);

        let bg_color = if is_selected {
            Color32::from_rgba_unmultiplied(accent.r() / 6, accent.g() / 6, accent.b() / 6, 255)
        } else if is_hovered {
            Color32::from_rgb(24, 28, 38)
        } else {
            Color32::from_rgb(16, 19, 26)
        };

        let stroke_color = if is_selected {
            accent
        } else if is_hovered {
            Color32::from_rgb(60, 72, 95)
        } else {
            Color32::from_rgb(28, 34, 46)
        };

        let text_color = if is_selected {
            Color32::WHITE
        } else if is_hovered {
            Color32::from_rgb(225, 235, 250)
        } else {
            Color32::from_rgb(148, 163, 184)
        };

        let rounding = Rounding::same(5.0);
        let painter = ui.painter();
        painter.rect_filled(rect, rounding, bg_color);
        painter.rect_stroke(rect, rounding, Stroke::new(1.0 + anim_val * 0.5, stroke_color));

        let clean_text = text.replace(['\u{FE0F}', '\u{FE0E}'], "");
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            clean_text,
            egui::FontId::proportional(11.0),
            text_color,
        );

        response
    }

    fn render_custom_slider(
        ui: &mut egui::Ui,
        val: &mut u32,
        min: u32,
        max: u32,
        accent: Color32,
    ) -> bool {
        let width = ui.available_width();
        let height = 18.0;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::click_and_drag());
        let mut changed = false;

        let track_h = 5.0;
        let track_rect = Rect::from_center_size(rect.center(), Vec2::new(rect.width() - 12.0, track_h));

        if resp.clicked() || resp.dragged() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let t = ((pos.x - track_rect.left()) / track_rect.width()).clamp(0.0, 1.0);
                let new_val = (min as f32 + t * (max - min) as f32).round() as u32;
                if new_val != *val {
                    *val = new_val;
                    changed = true;
                }
            }
        }

        let anim_val = if resp.dragged() {
            *val as f32
        } else {
            ui.ctx().animate_value_with_time(resp.id.with("slider_anim"), *val as f32, 0.12)
        };
        let progress = ((anim_val - min as f32) / (max - min) as f32).clamp(0.0, 1.0);
        let knob_x = track_rect.left() + progress * track_rect.width();
        let knob_center = Pos2::new(knob_x, track_rect.center().y);

        let is_hovered = resp.hovered();
        let is_dragged = resp.dragged();
        let knob_radius = if is_dragged { 7.5 } else if is_hovered { 6.5 } else { 5.5 };

        let painter = ui.painter();

        // 1. Inactive Track Background
        painter.rect_filled(track_rect, Rounding::same(2.5), Color32::from_rgb(22, 26, 36));
        painter.rect_stroke(track_rect, Rounding::same(2.5), Stroke::new(1.0, Color32::from_rgb(36, 42, 58)));

        // 2. Active Filled Track
        if progress > 0.005 {
            let fill_rect = Rect::from_min_max(
                track_rect.min,
                Pos2::new(knob_x, track_rect.max.y),
            );
            painter.rect_filled(fill_rect, Rounding::same(2.5), accent);
        }

        // 3. Glowing Interactive Knob
        if is_hovered || is_dragged {
            painter.circle_filled(knob_center, knob_radius + 4.0, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 60));
        }
        painter.circle_filled(knob_center, knob_radius, Color32::WHITE);
        painter.circle_stroke(knob_center, knob_radius, Stroke::new(1.5, accent));

        changed
    }

    fn render_hdr_card(&mut self, ui: &mut egui::Ui, accent: Color32) {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), egui::Sense::click());

        let is_hovered = resp.hovered();
        let bg_color = if self.unified_hdr_bridge {
            Color32::from_rgba_unmultiplied(accent.r() / 7, accent.g() / 7, accent.b() / 7, 255)
        } else if is_hovered {
            Color32::from_rgb(22, 26, 34)
        } else {
            Color32::from_rgb(16, 19, 26)
        };

        let stroke_color = if self.unified_hdr_bridge {
            accent
        } else if is_hovered {
            Color32::from_rgb(52, 60, 80)
        } else {
            Color32::from_rgb(28, 34, 46)
        };

        let painter = ui.painter();
        painter.rect(rect, Rounding::same(6.0), bg_color, Stroke::new(1.0, stroke_color));

        // Title and description
        painter.text(
            Pos2::new(rect.left() + 12.0, rect.top() + 15.0),
            egui::Align2::LEFT_CENTER,
            "✨ Unified HDR Bridge",
            egui::FontId::proportional(11.5),
            Color32::WHITE,
        );
        let subtext = if self.unified_hdr_bridge {
            "ON: Presets sync BOTH Windows 11 & Monitor HDR"
        } else {
            "OFF: Presets ONLY change Monitor Hardware"
        };
        painter.text(
            Pos2::new(rect.left() + 12.0, rect.top() + 31.0),
            egui::Align2::LEFT_CENTER,
            subtext,
            egui::FontId::proportional(9.5),
            if self.unified_hdr_bridge { accent } else { Color32::from_rgb(148, 163, 184) },
        );

        // Status Pill Badge
        let (pill_bg, pill_stroke, status_text, status_color) = if self.unified_hdr_bridge {
            (
                self.theme.badge_bg(),
                Stroke::new(1.0, accent),
                "ON",
                Color32::WHITE,
            )
        } else {
            (
                Color32::from_rgb(24, 28, 36),
                Stroke::new(1.0, Color32::from_rgb(45, 52, 68)),
                "OFF",
                Color32::from_rgb(148, 163, 184),
            )
        };

        let pill_rect = Rect::from_center_size(
            Pos2::new(rect.right() - 34.0, rect.center().y),
            Vec2::new(48.0, 22.0),
        );
        painter.rect(pill_rect, Rounding::same(4.0), pill_bg, pill_stroke);
        painter.text(
            pill_rect.center(),
            egui::Align2::CENTER_CENTER,
            status_text,
            egui::FontId::proportional(10.5),
            status_color,
        );

        if resp.clicked() {
            self.unified_hdr_bridge = !self.unified_hdr_bridge;
            self.save_settings();
            if self.unified_hdr_bridge {
                self.show_toast("Unified HDR Bridge ON (Syncs OS + Monitor)");
            } else {
                self.show_toast("Unified HDR Bridge OFF (Monitor Only)");
            }
        }
    }

    fn render_hdr_exit_preset_card(&mut self, ui: &mut egui::Ui, accent: Color32) {
        egui::Frame::none()
            .fill(self.theme.surface_bg())
            .stroke(Stroke::new(1.0_f32, self.theme.surface_border()))
            .rounding(Rounding::same(6.0))
            .inner_margin(egui::Margin::symmetric(12.0, 8.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("↩ Return Preset from HDR")
                            .strong()
                            .size(11.0)
                            .color(self.theme.text_primary()),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let cur_label = sdr_preset_label(&self.hdr_exit_preset);
                        ui.label(
                            egui::RichText::new(cur_label)
                                .strong()
                                .size(10.0)
                                .color(accent),
                        );
                    });
                });
                ui.add_space(4.0);
                let col_w = (ui.available_width() - 12.0) / 4.0;
                egui::Grid::new("hdr_exit_preset_grid")
                    .num_columns(4)
                    .spacing([4.0, 4.0])
                    .show(ui, |ui| {
                        for (i, &(cmd, label)) in SDR_EXIT_PRESETS.iter().enumerate() {
                            let is_sel = self.hdr_exit_preset.eq_ignore_ascii_case(cmd);
                            let id = egui::Id::new(format!("hdr_exit_btn_{cmd}"));
                            if Self::render_card_button(ui, id, label, is_sel, Vec2::new(col_w, 22.0), accent).clicked() {
                                self.hdr_exit_preset = cmd.to_string();
                                self.save_settings();
                                self.show_toast(format!("HDR Return Preset saved: {label}"));
                            }
                            if (i + 1) % 4 == 0 {
                                ui.end_row();
                            }
                        }
                    });
            });
    }

    fn render_low_gpu_card(&mut self, ui: &mut egui::Ui, accent: Color32) {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), egui::Sense::click());

        let is_hovered = resp.hovered();
        let bg_color = if self.low_gpu_mode {
            Color32::from_rgba_unmultiplied(16, 185, 129, 28)
        } else if is_hovered {
            Color32::from_rgb(22, 26, 34)
        } else {
            Color32::from_rgb(16, 19, 26)
        };

        let stroke_color = if self.low_gpu_mode {
            Color32::from_rgb(34, 197, 94)
        } else if is_hovered {
            Color32::from_rgb(52, 60, 80)
        } else {
            Color32::from_rgb(28, 34, 46)
        };

        let painter = ui.painter();
        painter.rect(rect, Rounding::same(6.0), bg_color, Stroke::new(1.0, stroke_color));

        // Title and description
        painter.text(
            Pos2::new(rect.left() + 12.0, rect.top() + 15.0),
            egui::Align2::LEFT_CENTER,
            "🍃 Low GPU Power Saving Mode",
            egui::FontId::proportional(11.5),
            Color32::WHITE,
        );
        let subtext = if self.low_gpu_mode {
            "ON: Locked to 30 FPS for near-zero background CPU/GPU usage".to_string()
        } else {
            format!("OFF: Uncapped - Running at native monitor refresh rate ({} Hz)", self.detected_refresh_rate)
        };
        painter.text(
            Pos2::new(rect.left() + 12.0, rect.top() + 31.0),
            egui::Align2::LEFT_CENTER,
            &subtext,
            egui::FontId::proportional(9.5),
            if self.low_gpu_mode { Color32::from_rgb(74, 222, 128) } else { Color32::from_rgb(148, 163, 184) },
        );

        // Status Pill Badge
        let (pill_bg, pill_stroke, status_text, status_color) = if self.low_gpu_mode {
            (
                Color32::from_rgb(16, 80, 48),
                Stroke::new(1.0, Color32::from_rgb(34, 197, 94)),
                "30 FPS [ON]",
                Color32::WHITE,
            )
        } else {
            (
                Color32::from_rgb(24, 28, 36),
                Stroke::new(1.0, Color32::from_rgb(45, 52, 68)),
                "MAX FPS [OFF]",
                Color32::from_rgb(148, 163, 184),
            )
        };

        let pill_rect = Rect::from_center_size(
            Pos2::new(rect.right() - 48.0, rect.center().y),
            Vec2::new(76.0, 22.0),
        );
        painter.rect(pill_rect, Rounding::same(4.0), pill_bg, pill_stroke);
        painter.text(
            pill_rect.center(),
            egui::Align2::CENTER_CENTER,
            status_text,
            egui::FontId::proportional(9.5),
            status_color,
        );

        if resp.clicked() {
            self.low_gpu_mode = !self.low_gpu_mode;
            self.save_settings();
            if self.low_gpu_mode {
                self.show_toast("Low GPU Mode: Capped at 30 FPS");
            } else {
                self.show_toast(format!("Low GPU OFF: Native {} Hz Monitor FPS", self.detected_refresh_rate));
            }
        }
    }

    fn render_hotkeys_card(&mut self, ui: &mut egui::Ui, accent: Color32) {
        let card_h = 46.0;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), card_h), egui::Sense::click());
        let is_hovered = resp.hovered();

        let bg_color = if self.hotkeys_enabled {
            self.theme.badge_bg()
        } else if is_hovered {
            Color32::from_rgb(22, 26, 34)
        } else {
            Color32::from_rgb(16, 19, 26)
        };

        let stroke_color = if self.hotkeys_enabled {
            accent
        } else if is_hovered {
            Color32::from_rgb(52, 60, 80)
        } else {
            Color32::from_rgb(28, 34, 46)
        };

        let painter = ui.painter();
        painter.rect(rect, Rounding::same(6.0), bg_color, Stroke::new(1.0, stroke_color));

        // Title and description
        painter.text(
            Pos2::new(rect.left() + 12.0, rect.top() + 15.0),
            egui::Align2::LEFT_CENTER,
            "⌨  Global Hotkeys & Shortcuts",
            egui::FontId::proportional(11.5),
            Color32::WHITE,
        );
        let subtext = if self.hotkeys_enabled {
            "ACTIVE: System-wide shortcuts enabled"
        } else {
            "DISABLED: System-wide shortcuts paused"
        };
        painter.text(
            Pos2::new(rect.left() + 12.0, rect.top() + 31.0),
            egui::Align2::LEFT_CENTER,
            subtext,
            egui::FontId::proportional(9.5),
            if self.hotkeys_enabled { accent } else { Color32::from_rgb(148, 163, 184) },
        );

        // Status Pill Badge
        let (pill_bg, pill_stroke, status_text, status_color) = if self.hotkeys_enabled {
            (
                self.theme.badge_bg(),
                Stroke::new(1.0, accent),
                "ON",
                Color32::WHITE,
            )
        } else {
            (
                Color32::from_rgb(24, 28, 36),
                Stroke::new(1.0, Color32::from_rgb(45, 52, 68)),
                "OFF",
                Color32::from_rgb(148, 163, 184),
            )
        };

        let pill_rect = Rect::from_center_size(
            Pos2::new(rect.right() - 34.0, rect.center().y),
            Vec2::new(48.0, 22.0),
        );
        painter.rect(pill_rect, Rounding::same(4.0), pill_bg, pill_stroke);
        painter.text(
            pill_rect.center(),
            egui::Align2::CENTER_CENTER,
            status_text,
            egui::FontId::proportional(10.5),
            status_color,
        );

        if resp.clicked() {
            self.hotkeys_enabled = !self.hotkeys_enabled;
            self.hotkey_config.enabled = self.hotkeys_enabled;
            let _ = self.hotkey_config.save();
            self.send_cmd(&["hotkeys", if self.hotkeys_enabled { "on" } else { "off" }]);
            if self.hotkeys_enabled {
                self.show_toast("Global Hotkeys Enabled");
            } else {
                self.show_toast("Global Hotkeys Disabled");
            }
        }
    }

    fn render_pill_slider(
        ui: &mut egui::Ui,
        id: egui::Id,
        icon: Option<VectorIcon>,
        label: &str,
        val: &mut u32,
        min: u32,
        max: u32,
        unit: &str,
        accent: Color32,
    ) -> bool {
        let width = ui.available_width();
        let height = 30.0;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::click_and_drag());
        let mut changed = false;

        if resp.clicked() || resp.dragged() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let t = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
                let new_val = (min as f32 + t * (max - min) as f32).round() as u32;
                if new_val != *val {
                    *val = new_val;
                    changed = true;
                }
            }
        }

        let anim_val = if resp.dragged() {
            *val as f32
        } else {
            ui.ctx().animate_value_with_time(id, *val as f32, 0.10)
        };
        let progress = ((anim_val - min as f32) / (max - min).max(1) as f32).clamp(0.0, 1.0);
        let is_hovered = resp.hovered() || resp.dragged();

        let painter = ui.painter();
        let rounding = Rounding::same(8.0);
        painter.rect_filled(rect, rounding, Color32::from_rgb(13, 16, 23));

        if progress > 0.005 {
            let fill_w = (rect.width() * progress).max(12.0);
            let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height()));
            let fill_alpha = if is_hovered { 95 } else { 72 };
            painter.rect_filled(
                fill_rect,
                rounding,
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), fill_alpha),
            );
            // Bright leading edge bar
            let edge_x = (rect.left() + fill_w - 2.0).clamp(rect.left() + 4.0, rect.right() - 4.0);
            painter.line_segment(
                [Pos2::new(edge_x, rect.top() + 5.0), Pos2::new(edge_x, rect.bottom() - 5.0)],
                Stroke::new(2.2_f32, accent),
            );
        }

        let border_col = if is_hovered {
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 170)
        } else {
            Color32::from_rgb(32, 39, 54)
        };
        painter.rect_stroke(rect, rounding, Stroke::new(1.0_f32, border_col));

        let mut text_x = rect.left() + 10.0;
        if let Some(ico) = icon {
            draw_vector_icon(painter, ico, Pos2::new(rect.left() + 16.0, rect.center().y), 6.2, Color32::WHITE);
            text_x = rect.left() + 28.0;
        }
        let clean_label = label.replace(['\u{FE0F}', '\u{FE0E}'], "");
        painter.text(
            Pos2::new(text_x, rect.center().y),
            egui::Align2::LEFT_CENTER,
            clean_label,
            egui::FontId::proportional(11.0),
            Color32::WHITE,
        );
        painter.text(
            Pos2::new(rect.right() - 10.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            format!("{}{}", *val, unit),
            egui::FontId::proportional(11.5),
            Color32::WHITE,
        );

        changed
    }

    fn render_slider_card(
        &mut self,
        ui: &mut egui::Ui,
        title: &str,
        val: &mut u32,
        max: u32,
        unit: &str,
        quick_chips: &[u32],
        on_change: &mut Option<(Instant, u32)>,
        accent: Color32,
    ) -> bool {
        let mut user_interacted = false;
        let icon = if title.contains("Brightness") {
            Some(VectorIcon::Sun)
        } else if title.contains("Contrast") {
            Some(VectorIcon::Contrast)
        } else if title.contains("Black Boost") {
            Some(VectorIcon::Bolt)
        } else if title.contains("Gain") {
            Some(VectorIcon::Palette)
        } else {
            None
        };

        let clean_title = title
            .trim_start_matches(|c: char| !c.is_ascii_alphanumeric())
            .trim()
            .to_string();

        let id = egui::Id::new(format!("pill_slider_{title}"));
        if Self::render_pill_slider(ui, id, icon, &clean_title, val, 0, max, unit, accent) {
            user_interacted = true;
            *on_change = Some((Instant::now(), *val));
        }

        if !quick_chips.is_empty() {
            ui.add_space(3.0);
            let chip_w = (ui.available_width() - (quick_chips.len() as f32 - 1.0) * 4.0) / (quick_chips.len() as f32);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for &chip in quick_chips {
                    let is_sel = *val == chip;
                    let btn_id = egui::Id::new(format!("chip_{title}_{chip}"));
                    let chip_txt = format!("{chip}{unit}");

                    if Self::render_card_button(ui, btn_id, &chip_txt, is_sel, Vec2::new(chip_w, 19.0), accent).clicked() {
                        user_interacted = true;
                        *val = chip;
                        *on_change = Some((Instant::now(), chip));
                    }
                }
            });
        }

        user_interacted
    }

    fn render_monitor_hero_card(&self, ui: &mut egui::Ui, accent: Color32) {
        let card_h = 74.0;
        let (outer_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), card_h + 2.0), egui::Sense::hover());
        // Inset by 1px vertically so top border and dual-tone highlight never clip in ScrollArea
        let rect = Rect::from_min_max(
            Pos2::new(outer_rect.left() + 0.5, outer_rect.top() + 1.0),
            Pos2::new(outer_rect.right() - 0.5, outer_rect.bottom() - 1.0),
        );
        let painter = ui.painter();

        // Elevated glass-style card harmonized to active theme
        painter.rect_filled(rect, Rounding::same(8.0), self.theme.surface_bg());
        painter.rect_stroke(rect, Rounding::same(8.0), Stroke::new(1.0_f32, self.theme.surface_border()));
        // Subtle dual-tone top highlight line (primary -> secondary)
        let mid_x = rect.center().x;
        painter.line_segment(
            [Pos2::new(rect.left() + 12.0, rect.top() + 1.0), Pos2::new(mid_x, rect.top() + 1.0)],
            Stroke::new(1.4_f32, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 180)),
        );
        let sec = self.theme.secondary();
        painter.line_segment(
            [Pos2::new(mid_x, rect.top() + 1.0), Pos2::new(rect.right() - 12.0, rect.top() + 1.0)],
            Stroke::new(1.4_f32, Color32::from_rgba_unmultiplied(sec.r(), sec.g(), sec.b(), 180)),
        );

        // Left: Live Vector Monitor Silhouette
        let mon_x = rect.left() + 12.0;
        let mon_y = rect.top() + 11.0;
        let screen_outer = Rect::from_min_size(Pos2::new(mon_x, mon_y), Vec2::new(72.0, 43.0));
        let screen_inner = screen_outer.shrink(3.5);

        // Screen glow color reflects Color Temp + Brightness
        let base_tint = match self.color_temp.to_ascii_lowercase().as_str() {
            "warm" => Color32::from_rgb(255, 178, 92),
            "cool" => Color32::from_rgb(130, 196, 255),
            "bluelight" => Color32::from_rgb(245, 195, 115),
            _ => accent,
        };
        let lum_alpha = (35.0 + (self.brightness as f32 / 100.0) * 145.0).clamp(35.0, 185.0) as u8;
        let screen_fill = Color32::from_rgba_unmultiplied(base_tint.r(), base_tint.g(), base_tint.b(), lum_alpha);

        // Bezel + Screen + Stand
        painter.rect_filled(screen_outer, Rounding::same(4.0), Color32::from_rgb(24, 29, 40));
        painter.rect_stroke(screen_outer, Rounding::same(4.0), Stroke::new(1.0_f32, Color32::from_rgb(56, 66, 86)));
        painter.rect_filled(screen_inner, Rounding::same(2.0), screen_fill);
        // Glass reflection diagonal
        painter.line_segment(
            [screen_inner.left_bottom() + Vec2::new(4.0, -3.0), screen_inner.right_top() + Vec2::new(-8.0, 3.0)],
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 45)),
        );
        // Stand neck & base
        let cx = screen_outer.center().x;
        painter.rect_filled(Rect::from_min_size(Pos2::new(cx - 4.0, screen_outer.bottom()), Vec2::new(8.0, 5.0)), Rounding::ZERO, Color32::from_rgb(48, 56, 72));
        painter.rect_filled(Rect::from_min_size(Pos2::new(cx - 16.0, screen_outer.bottom() + 5.0), Vec2::new(32.0, 3.0)), Rounding::same(1.5), Color32::from_rgb(66, 76, 96));

        // Right: Model Name + Live Status Pills
        let info_x = screen_outer.right() + 14.0;
        let model_str = if self.monitor_name.is_empty() || self.monitor_name.starts_with("Connected") {
            "Acer VG271U M3"
        } else {
            self.monitor_name.as_str()
        };
        painter.text(
            Pos2::new(info_x, rect.top() + 18.0),
            egui::Align2::LEFT_CENTER,
            model_str,
            egui::FontId::proportional(12.5),
            self.theme.text_primary(),
        );

        let hz_txt = if self.low_gpu_mode {
            "30 FPS".to_string()
        } else {
            format!("{} Hz", self.detected_refresh_rate)
        };
        painter.text(
            Pos2::new(rect.right() - 12.0, rect.top() + 18.0),
            egui::Align2::RIGHT_CENTER,
            hz_txt,
            egui::FontId::proportional(10.0),
            accent,
        );

        let sub_line = if let Some(active) = &self.active_app_rule {
            format!("{}  ·  {}  ·  Auto: {}", self.selected_preset, self.selected_input, active.exe_name)
        } else {
            format!("{}  ·  {}  ·  {}% Brightness", self.selected_preset, self.selected_input, self.brightness)
        };
        painter.text(
            Pos2::new(info_x, rect.top() + 38.0),
            egui::Align2::LEFT_CENTER,
            sub_line,
            egui::FontId::proportional(10.0),
            self.theme.text_muted(),
        );

        let hdr_pill = if self.is_hdr_active { "HDR ACTIVE" } else { "SDR MODE" };
        let hdr_col = if self.is_hdr_active { Color32::from_rgb(74, 222, 128) } else { self.theme.text_muted() };
        painter.text(
            Pos2::new(info_x, rect.top() + 56.0),
            egui::Align2::LEFT_CENTER,
            format!("{hdr_pill}  ·  Temp: {}", self.color_temp),
            egui::FontId::proportional(9.5),
            hdr_col,
        );
    }

    fn render_display_tab(&mut self, ui: &mut egui::Ui, accent: Color32) {
        self.render_monitor_hero_card(ui, accent);
        ui.add_space(6.0);

        let b_title = if self.is_hdr_active {
            "SDR Brightness (HDR)"
        } else {
            "Brightness"
        };
        let mut b_val = self.brightness;
        let mut b_change = self.last_b_change;
        if self.render_slider_card(ui, b_title, &mut b_val, 100, "%", &[0, 25, 50, 75, 100], &mut b_change, self.theme.primary()) {
            self.last_user_b_edit = Instant::now();
        }
        self.brightness = b_val;
        self.last_b_change = b_change;

        ui.add_space(5.0);

        let mut c_val = self.contrast;
        let mut c_change = self.last_c_change;
        if self.render_slider_card(ui, "Contrast", &mut c_val, 100, "%", &[40, 50, 60, 75], &mut c_change, self.theme.secondary()) {
            self.last_user_c_edit = Instant::now();
        }
        self.contrast = c_val;
        self.last_c_change = c_change;

        ui.add_space(5.0);

        // Volume Pill Slider + Inline Mute Button
        let mut v_val = self.volume;
        let mut v_change = self.last_v_change;
        let mut user_v_interacted = false;
        let vol_accent = self.theme.tertiary();

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let slider_w = (ui.available_width() - 62.0).max(160.0);
            ui.allocate_ui(Vec2::new(slider_w, 30.0), |ui| {
                let vol_id = egui::Id::new("pill_slider_volume");
                if Self::render_pill_slider(ui, vol_id, Some(VectorIcon::Speaker), "Volume", &mut v_val, 0, 100, "%", vol_accent) {
                    user_v_interacted = true;
                    v_change = Some((Instant::now(), v_val));
                }
            });

            let mute_txt = if self.is_muted { "MUTED" } else { "MUTE" };
            let mute_col = if self.is_muted { Color32::from_rgb(248, 113, 113) } else { Color32::from_rgb(165, 178, 198) };
            let mute_bg = if self.is_muted { Color32::from_rgb(48, 22, 26) } else { Color32::from_rgb(16, 19, 26) };
            let mute_stroke = if self.is_muted { Color32::from_rgb(239, 68, 68) } else { Color32::from_rgb(32, 39, 54) };
            if ui.add(
                egui::Button::new(egui::RichText::new(mute_txt).size(9.5).strong().color(mute_col))
                    .fill(mute_bg)
                    .stroke(Stroke::new(1.0_f32, mute_stroke))
                    .rounding(Rounding::same(8.0))
                    .min_size(Vec2::new(56.0, 30.0)),
            ).clicked() {
                self.is_muted = !self.is_muted;
                let cmd_val = if self.is_muted { "1" } else { "0" };
                self.show_toast(if self.is_muted { "Monitor Audio Muted" } else { "Monitor Audio Unmuted" });
                self.send_cmd(&["mute", cmd_val]);
            }
        });

        if user_v_interacted {
            self.last_user_v_edit = Instant::now();
        }
        self.volume = v_val;
        self.last_v_change = v_change;

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("🎮 Display Presets").strong().size(10.5).color(Color32::from_rgb(148, 163, 184)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let rule_count = self.app_rules_config.rules.iter().filter(|r| r.enabled).count();
                let btn_label = if rule_count > 0 {
                    format!("⚡ App Rules ({rule_count})")
                } else {
                    "⚡ App Rules".to_string()
                };
                let (btn_bg, btn_stroke, btn_col) = if self.show_app_rules_window || (self.app_rules_config.enabled && rule_count > 0) {
                    (
                        Color32::from_rgba_unmultiplied(accent.r() / 6, accent.g() / 6, accent.b() / 6, 255),
                        Stroke::new(1.0, accent),
                        Color32::WHITE,
                    )
                } else {
                    (
                        Color32::from_rgb(22, 26, 36),
                        Stroke::new(1.0, Color32::from_rgb(38, 44, 60)),
                        Color32::from_rgb(148, 163, 184),
                    )
                };
                if ui.add(
                    egui::Button::new(egui::RichText::new(btn_label).size(9.5).color(btn_col))
                        .fill(btn_bg)
                        .stroke(btn_stroke)
                        .rounding(Rounding::same(4.0))
                        .min_size(Vec2::new(72.0, 18.0)),
                ).on_hover_text("Open App Auto-Mode Rules popup window").clicked() {
                    self.refresh_running_apps_async();
                    self.show_app_rules_window = true;
                }
            });
        });
        ui.add_space(2.0);

        // 4x2 Preset Grid with Signature Colors per Mode
        let presets = [
            ("⚔ Action", "action", Color32::from_rgb(244, 63, 94)),
            ("⚡ Standard", "standard", Color32::from_rgb(56, 189, 248)),
            ("✨ HDR", "hdr", Color32::from_rgb(236, 72, 153)),
            ("🌱 ECO", "eco", Color32::from_rgb(34, 197, 94)),
            ("🏁 Racing", "racing", Color32::from_rgb(245, 158, 11)),
            ("⚽ Sports", "sports", Color32::from_rgb(20, 184, 166)),
            ("🎨 Graphics", "graphics", Color32::from_rgb(168, 85, 247)),
            ("👤 User", "user", Color32::from_rgb(99, 102, 241)),
        ];

        let col_w = (ui.available_width() - 12.0) / 4.0;
        egui::Grid::new("presets_grid").num_columns(4).spacing([4.0, 4.0]).show(ui, |ui| {
            for (i, &(label, cmd, preset_col)) in presets.iter().enumerate() {
                let clean_sel = self.selected_preset
                    .replace(['⚔', '⚡', '✨', '🌱', '🏁', '⚽', '🎨', '👤', ' '], "")
                    .to_ascii_lowercase();
                let clean_label = label
                    .replace(['⚔', '⚡', '✨', '🌱', '🏁', '⚽', '🎨', '👤', ' '], "")
                    .to_ascii_lowercase();
                let is_sel = if self.is_hdr_active {
                    cmd == "hdr"
                } else {
                    self.selected_preset.eq_ignore_ascii_case(cmd)
                        || self.selected_preset.eq_ignore_ascii_case(label)
                        || clean_sel == cmd
                        || clean_sel == clean_label
                        || (clean_sel.contains("eco") && cmd == "eco")
                        || (clean_sel.contains("standard") && cmd == "standard")
                };
                let btn_id = egui::Id::new(format!("preset_btn_{cmd}"));

                if Self::render_card_button(ui, btn_id, label, is_sel, Vec2::new(col_w, 26.0), preset_col).clicked() {
                    let is_target_hdr = cmd == "hdr" || label.eq_ignore_ascii_case("HDR Game");
                    self.selected_preset = label.into();
                    self.is_hdr_active = is_target_hdr;
                    self.last_user_preset_edit = Instant::now();
                    self.last_b_change = None;
                    self.last_c_change = None;
                    self.show_toast(format!("Applied Preset: {label}"));

                    if self.unified_hdr_bridge {
                        // Unified HDR Bridge is ON: Change BOTH Monitor Hardware & Windows OS HDR!
                        self.send_cmd(&["preset", cmd, "--unified"]);
                    } else {
                        // Unified HDR Bridge is OFF: ONLY change Monitor Hardware! Windows OS HDR untouched.
                        self.send_cmd(&["preset", cmd]);
                    }
                    self.save_settings();
                }
                if (i + 1) % 4 == 0 { ui.end_row(); }
            }
        });

        ui.add_space(8.0);
        ui.label(egui::RichText::new("🔌 Input Source").strong().size(10.5).color(self.theme.text_muted()));
        ui.add_space(2.0);

        let inputs = [("🔌 DP", "dp", "DP"), ("📺 HDMI 1", "hdmi1", "HDMI 1"), ("📺 HDMI 2", "hdmi2", "HDMI 2"), ("🔄 AUTO", "auto", "AUTO"), ("⏭ NEXT", "next", "")];
        let inp_w = (ui.available_width() - 16.0) / 5.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for &(label, cmd, canonical) in &inputs {
                let is_sel = !canonical.is_empty()
                    && (self.selected_input.eq_ignore_ascii_case(cmd)
                        || self.selected_input.eq_ignore_ascii_case(canonical));
                let btn_id = egui::Id::new(format!("inp_btn_{cmd}"));

                if Self::render_card_button(ui, btn_id, label, is_sel, Vec2::new(inp_w, 26.0), accent).clicked() {
                    if !canonical.is_empty() {
                        self.selected_input = canonical.into();
                        self.last_user_misc_edit = Instant::now();
                    }
                    self.show_toast(format!("Input switched to {label}"));
                    self.send_cmd(&["input", cmd]);
                }
            }
        });

        ui.add_space(8.0);
        ui.label(egui::RichText::new("👁  Quick Eye & Motion Controls").strong().size(10.5).color(Color32::from_rgb(148, 163, 184)));
        ui.add_space(3.0);

        let half_w = (ui.available_width() - 6.0) / 2.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;

            // Blue Light Shield quick cycler card
            let (bl_rect, bl_resp) = ui.allocate_exact_size(Vec2::new(half_w, 46.0), egui::Sense::click());
            let bl_active = self.blue_light > 0;
            let bl_col = self.theme.tertiary();
            let bl_bg = if bl_active {
                Color32::from_rgba_unmultiplied(bl_col.r() / 6, bl_col.g() / 6, bl_col.b() / 6, 255)
            } else if bl_resp.hovered() {
                Color32::from_rgb(24, 28, 38)
            } else {
                self.theme.surface_bg()
            };
            ui.painter().rect(
                bl_rect,
                Rounding::same(6.0),
                bl_bg,
                Stroke::new(1.0_f32, if bl_active { bl_col } else { self.theme.surface_border() }),
            );
            ui.painter().text(
                Pos2::new(bl_rect.left() + 10.0, bl_rect.top() + 14.0),
                egui::Align2::LEFT_CENTER,
                "🛡 Blue Light",
                egui::FontId::proportional(10.5),
                Color32::WHITE,
            );
            let bl_val_txt = match self.blue_light {
                0 => "Off (Click to cycle)",
                1 => "Level 1 (50%)",
                2 => "Level 2 (60%)",
                3 => "Level 3 (70%)",
                _ => "Level 4 (80%)",
            };
            ui.painter().text(
                Pos2::new(bl_rect.left() + 10.0, bl_rect.top() + 31.0),
                egui::Align2::LEFT_CENTER,
                bl_val_txt,
                egui::FontId::proportional(9.5),
                if bl_active { bl_col } else { Color32::from_rgb(148, 163, 184) },
            );
            if bl_resp.clicked() {
                self.blue_light = (self.blue_light + 1) % 5;
                self.show_toast(format!("Blue Light: Level {}", self.blue_light));
                self.send_cmd(&["bluelight", &self.blue_light.to_string()]);
            }

            // OverDrive quick cycler card
            let (od_rect, od_resp) = ui.allocate_exact_size(Vec2::new(half_w, 46.0), egui::Sense::click());
            let od_active = self.overdrive > 0;
            let od_col = self.theme.secondary();
            let od_bg = if od_active {
                Color32::from_rgba_unmultiplied(od_col.r() / 6, od_col.g() / 6, od_col.b() / 6, 255)
            } else if od_resp.hovered() {
                Color32::from_rgb(24, 28, 38)
            } else {
                self.theme.surface_bg()
            };
            ui.painter().rect(
                od_rect,
                Rounding::same(6.0),
                od_bg,
                Stroke::new(1.0_f32, if od_active { od_col } else { self.theme.surface_border() }),
            );
            ui.painter().text(
                Pos2::new(od_rect.left() + 10.0, od_rect.top() + 14.0),
                egui::Align2::LEFT_CENTER,
                "⚡ OverDrive",
                egui::FontId::proportional(10.5),
                Color32::WHITE,
            );
            let od_txt = match self.overdrive {
                0 => "Off (Click to cycle)",
                1 => "Normal Response",
                _ => "Extreme Response",
            };
            ui.painter().text(
                Pos2::new(od_rect.left() + 10.0, od_rect.top() + 31.0),
                egui::Align2::LEFT_CENTER,
                od_txt,
                egui::FontId::proportional(9.5),
                if od_active { od_col } else { Color32::from_rgb(148, 163, 184) },
            );
            if od_resp.clicked() {
                self.overdrive = (self.overdrive + 1) % 3;
                let cmd = match self.overdrive {
                    1 => "normal",
                    2 => "extreme",
                    _ => "off",
                };
                self.show_toast(format!("OverDrive: {cmd}"));
                self.send_cmd(&["od", cmd]);
            }
        });

        ui.add_space(6.0);
        let tri_w = (ui.available_width() - 8.0) / 3.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if Self::render_card_button(ui, egui::Id::new("disp_rules_btn"), "🎯 App Rules", self.show_app_rules_window, Vec2::new(tri_w, 26.0), accent).clicked() {
                self.refresh_running_apps_async();
                self.show_app_rules_window = true;
            }
            if Self::render_card_button(ui, egui::Id::new("disp_unlock_btn"), "🔓 Unlock OSD", false, Vec2::new(tri_w, 26.0), self.theme.secondary()).clicked() {
                self.show_toast("OSD Keys Unlocked");
                self.send_cmd(&["unlock"]);
            }
            if Self::render_card_button(ui, egui::Id::new("disp_pwr_btn"), "🌙 Display Off", false, Vec2::new(tri_w, 26.0), Color32::from_rgb(239, 68, 68)).clicked() {
                self.show_toast("Monitor Powering Off (DDC/CI)");
                self.send_cmd(&["power", "off"]);
            }
        });
    }

    fn render_gaming_tab(&mut self, ui: &mut egui::Ui, accent: Color32) {
        ui.label(egui::RichText::new("⚡  Response Time (OverDrive)").strong().size(10.5).color(Color32::from_rgb(148, 163, 184)));
        ui.add_space(2.0);

        let ods = [
            ("Off", 0, "off", Color32::from_rgb(148, 163, 184)),
            ("⚡ Normal", 1, "normal", Color32::from_rgb(56, 189, 248)),
            ("🔥 Extreme", 2, "extreme", Color32::from_rgb(249, 115, 22)),
        ];
        let od_w = (ui.available_width() - 8.0) / 3.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for &(name, val, cmd, od_col) in &ods {
                let is_sel = self.overdrive == val;
                let btn_id = egui::Id::new(format!("od_btn_{val}"));

                if Self::render_card_button(ui, btn_id, name, is_sel, Vec2::new(od_w, 26.0), od_col).clicked() {
                    self.overdrive = val;
                    self.show_toast(format!("OverDrive: {name}"));
                    self.send_cmd(&["od", cmd]);
                }
            }
        });

        ui.add_space(5.0);

        let mut bb_val = self.black_boost;
        let mut bb_change = self.last_bb_change;
        if self.render_slider_card(ui, "🌑  Black Boost (Shadow Enhancer)", &mut bb_val, 10, "", &[0, 3, 5, 8, 10], &mut bb_change, self.theme.secondary()) {
            self.last_user_bb_edit = Instant::now();
        }
        self.black_boost = bb_val;
        self.last_bb_change = bb_change;

        ui.add_space(5.0);
        ui.label(egui::RichText::new("🎯  AimPoint Hardware Crosshair").strong().size(10.5).color(Color32::from_rgb(148, 163, 184)));
        ui.add_space(2.0);

        let aims = [("Off", 0), ("🔴 Dot", 1), ("✚ Cross", 2), ("▲ Triangle", 3)];
        let aim_w = (ui.available_width() - 12.0) / 4.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for &(name, val) in &aims {
                let is_sel = self.aimpoint == val;
                let btn_id = egui::Id::new(format!("aim_btn_{val}"));

                if Self::render_card_button(ui, btn_id, name, is_sel, Vec2::new(aim_w, 24.0), accent).clicked() {
                    self.aimpoint = val;
                    self.show_toast(format!("AimPoint: {name}"));
                    self.send_cmd(&["aim", &val.to_string()]);
                }
            }
        });

        // Live Tactical AimPoint Reticle Preview
        ui.add_space(4.0);
        let (ret_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 52.0), egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(ret_rect, Rounding::same(6.0), Color32::from_rgb(12, 15, 22));
        p.rect_stroke(ret_rect, Rounding::same(6.0), Stroke::new(1.0_f32, Color32::from_rgb(28, 34, 46)));
        let rc = ret_rect.center();
        let grid_col = Color32::from_rgba_unmultiplied(148, 163, 184, 24);
        p.line_segment([Pos2::new(ret_rect.left() + 8.0, rc.y), Pos2::new(ret_rect.right() - 8.0, rc.y)], Stroke::new(1.0_f32, grid_col));
        p.line_segment([Pos2::new(rc.x, ret_rect.top() + 6.0), Pos2::new(rc.x, ret_rect.bottom() - 6.0)], Stroke::new(1.0_f32, grid_col));
        let ret_col = Color32::from_rgb(244, 63, 94);
        match self.aimpoint {
            1 => {
                p.circle_filled(rc, 4.5, Color32::from_rgba_unmultiplied(244, 63, 94, 70));
                p.circle_filled(rc, 2.5, ret_col);
            }
            2 => {
                p.circle_stroke(rc, 10.0, Stroke::new(1.4_f32, ret_col));
                p.line_segment([rc + Vec2::new(-15.0, 0.0), rc + Vec2::new(-5.0, 0.0)], Stroke::new(1.6_f32, ret_col));
                p.line_segment([rc + Vec2::new(5.0, 0.0), rc + Vec2::new(15.0, 0.0)], Stroke::new(1.6_f32, ret_col));
                p.line_segment([rc + Vec2::new(0.0, -15.0), rc + Vec2::new(0.0, -5.0)], Stroke::new(1.6_f32, ret_col));
                p.line_segment([rc + Vec2::new(0.0, 5.0), rc + Vec2::new(0.0, 15.0)], Stroke::new(1.6_f32, ret_col));
                p.circle_filled(rc, 1.8, Color32::WHITE);
            }
            3 => {
                let pts = vec![
                    rc + Vec2::new(0.0, -12.0),
                    rc + Vec2::new(11.0, 9.0),
                    rc + Vec2::new(-11.0, 9.0),
                    rc + Vec2::new(0.0, -12.0),
                ];
                p.add(egui::Shape::line(pts, Stroke::new(1.6_f32, ret_col)));
                p.circle_filled(rc + Vec2::new(0.0, 1.0), 1.8, Color32::WHITE);
            }
            _ => {
                p.circle_stroke(rc, 8.0, Stroke::new(1.0_f32, Color32::from_rgb(60, 68, 84)));
                p.text(
                    Pos2::new(ret_rect.left() + 12.0, rc.y),
                    egui::Align2::LEFT_CENTER,
                    "Reticle Off",
                    egui::FontId::proportional(9.5),
                    Color32::from_rgb(100, 112, 132),
                );
            }
        }

        ui.add_space(5.0);
        ui.label(egui::RichText::new("📊  Refresh Rate (Hz) OSD Counter").strong().size(10.5).color(Color32::from_rgb(148, 163, 184)));
        ui.add_space(2.0);

        let hz_w = (ui.available_width() - 4.0) / 2.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let on_id = egui::Id::new("hz_on");
            let off_id = egui::Id::new("hz_off");

            if Self::render_card_button(ui, on_id, "Show FPS / Hz HUD", self.hz_counter, Vec2::new(hz_w, 26.0), accent).clicked() {
                self.hz_counter = true;
                self.show_toast("Refresh Rate HUD Enabled");
                self.send_cmd(&["refreshnum", "1"]);
            }
            if Self::render_card_button(ui, off_id, "Hide FPS HUD", !self.hz_counter, Vec2::new(hz_w, 26.0), accent).clicked() {
                self.hz_counter = false;
                self.show_toast("Refresh Rate HUD Disabled");
                self.send_cmd(&["refreshnum", "0"]);
            }
        });

        ui.add_space(8.0);
        ui.label(egui::RichText::new("🎮  Quick Game Picture Presets").strong().size(10.5).color(self.theme.text_muted()));
        ui.add_space(3.0);

        let game_presets = [
            ("⚔ Action", "action", Color32::from_rgb(244, 63, 94)),
            ("🏁 Racing", "racing", Color32::from_rgb(245, 158, 11)),
            ("⚽ Sports", "sports", Color32::from_rgb(20, 184, 166)),
        ];
        let gp_w = (ui.available_width() - 8.0) / 3.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for &(lbl, cmd, col) in &game_presets {
                let is_sel = self.selected_preset.to_ascii_lowercase().contains(cmd);
                if Self::render_card_button(ui, egui::Id::new(format!("game_pre_{cmd}")), lbl, is_sel, Vec2::new(gp_w, 28.0), col).clicked() {
                    self.selected_preset = lbl.to_string();
                    self.last_user_preset_edit = Instant::now();
                    self.last_b_change = None;
                    self.last_c_change = None;
                    self.is_hdr_active = false;
                    self.show_toast(format!("Switched to {lbl}"));
                    if self.unified_hdr_bridge {
                        self.send_cmd(&["preset", cmd, "--unified"]);
                    } else {
                        self.send_cmd(&["preset", cmd]);
                    }
                    self.save_settings();
                }
            }
        });

        ui.add_space(8.0);
        ui.label(egui::RichText::new("☀  Game Brightness Boost").strong().size(10.5).color(self.theme.text_muted()));
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (lbl, val) in [("50% Balanced", 50_u32), ("75% Bright", 75_u32), ("100% Max", 100_u32)] {
                let is_sel = self.brightness == val;
                if Self::render_card_button(ui, egui::Id::new(format!("game_br_{val}")), lbl, is_sel, Vec2::new(gp_w, 26.0), self.theme.secondary()).clicked() {
                    self.brightness = val;
                    self.last_user_b_edit = Instant::now();
                    self.show_toast(format!("Game Brightness: {val}%"));
                    if self.is_hdr_active {
                        self.send_cmd(&["sdr", &val.to_string()]);
                    } else {
                        self.send_cmd(&["brightness", &val.to_string()]);
                    }
                    self.save_settings();
                }
            }
        });

        ui.add_space(8.0);
        egui::Frame::none()
            .fill(self.theme.surface_bg())
            .stroke(Stroke::new(1.0_f32, self.theme.surface_border()))
            .rounding(Rounding::same(6.0))
            .inner_margin(Margin::symmetric(12.0, 9.0))
            .show(ui, |ui| {
                let od_str = match self.overdrive { 1 => "Normal", 2 => "Extreme", _ => "Off" };
                let aim_str = match self.aimpoint { 1 => "Dot", 2 => "Cross", 3 => "Triangle", _ => "Off" };
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("🎯 Active Gaming Telemetry").strong().size(10.5).color(self.theme.text_primary()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(format!("{} Hz", self.detected_refresh_rate)).strong().size(10.5).color(accent));
                    });
                });
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(format!(
                        "OverDrive: {od_str}  ·  Black Boost: {}  ·  AimPoint: {aim_str}  ·  Preset: {}",
                        self.black_boost, self.selected_preset
                    ))
                    .size(9.8)
                    .color(self.theme.text_muted()),
                );
            });
    }

    fn render_color_tab(&mut self, ui: &mut egui::Ui, accent: Color32) {
        ui.vertical(|ui| {
                ui.label(egui::RichText::new("🌡  Color Temperature").strong().size(10.5).color(Color32::from_rgb(148, 163, 184)));
                ui.add_space(2.0);

                let temps = [
                    ("Warm (4000K)", "warm", Color32::from_rgb(251, 146, 60)),
                    ("Normal (6500K)", "normal", Color32::from_rgb(56, 189, 248)),
                    ("Cool (9300K)", "cool", Color32::from_rgb(96, 165, 250)),
                    ("BlueLight", "bluelight", Color32::from_rgb(250, 204, 21)),
                    ("User", "user", Color32::from_rgb(192, 132, 252)),
                ];
                let ct_w = (ui.available_width() - 16.0) / 5.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for &(name, cmd, ct_col) in &temps {
                        let is_sel = self.color_temp.eq_ignore_ascii_case(cmd);
                        let short_name = name.split(' ').next().unwrap_or(name);
                        let btn_id = egui::Id::new(format!("ct_btn_{cmd}"));

                        if Self::render_card_button(ui, btn_id, short_name, is_sel, Vec2::new(ct_w, 24.0), ct_col).clicked() {
                            self.color_temp = cmd.into();
                            self.show_toast(format!("Color Temp set to {name}"));
                            self.send_cmd(&["colortemp", cmd]);
                        }
                    }
                });

                ui.add_space(5.0);
                ui.label(egui::RichText::new("🛡  Blue Light Eye Shield").strong().size(10.5).color(Color32::from_rgb(148, 163, 184)));
                ui.add_space(2.0);

                let bls = [("Off", 0), ("50%", 1), ("60%", 2), ("70%", 3), ("80%", 4)];
                let bl_w = (ui.available_width() - 16.0) / 5.0;
                let bl_amber = Color32::from_rgb(251, 191, 36);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for &(name, val) in &bls {
                        let is_sel = self.blue_light == val;
                        let btn_id = egui::Id::new(format!("bl_btn_{val}"));

                        if Self::render_card_button(ui, btn_id, name, is_sel, Vec2::new(bl_w, 24.0), bl_amber).clicked() {
                            self.blue_light = val;
                            self.show_toast(format!("Blue Light: {name}"));
                            self.send_cmd(&["bluelight", &val.to_string()]);
                        }
                    }
                });

                ui.add_space(5.0);
                ui.label(egui::RichText::new("📐  Gamma Curve").strong().size(10.5).color(Color32::from_rgb(148, 163, 184)));
                ui.add_space(2.0);

                let gammas = [("1.8", "18"), ("2.0", "20"), ("2.2 (Std)", "22"), ("2.4", "24"), ("2.6", "26")];
                let gm_w = (ui.available_width() - 16.0) / 5.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for &(name, cmd) in &gammas {
                        let is_sel = self.gamma == cmd;
                        let btn_id = egui::Id::new(format!("gm_btn_{cmd}"));

                        if Self::render_card_button(ui, btn_id, name, is_sel, Vec2::new(gm_w, 24.0), accent).clicked() {
                            self.gamma = cmd.into();
                            self.show_toast(format!("Gamma Curve set to {name}"));
                            self.send_cmd(&["gamma", cmd]);
                        }
                    }
                });

                // Live Gamma Response Curve Visualizer
                ui.add_space(4.0);
                let (gm_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), egui::Sense::hover());
                let gp = ui.painter();
                gp.rect_filled(gm_rect, Rounding::same(6.0), Color32::from_rgb(12, 15, 22));
                gp.rect_stroke(gm_rect, Rounding::same(6.0), Stroke::new(1.0_f32, Color32::from_rgb(28, 34, 46)));
                let g_inner = gm_rect.shrink2(Vec2::new(12.0, 6.0));
                gp.line_segment([g_inner.left_bottom(), g_inner.right_top()], Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(148, 163, 184, 35)));
                let gamma_exp: f32 = match self.gamma.as_str() {
                    "18" => 1.8,
                    "20" => 2.0,
                    "24" => 2.4,
                    "26" => 2.6,
                    _ => 2.2,
                };
                let steps = 20;
                let curve_pts: Vec<Pos2> = (0..=steps)
                    .map(|i| {
                        let t = i as f32 / steps as f32;
                        let y_norm = t.powf(gamma_exp);
                        Pos2::new(
                            g_inner.left() + t * g_inner.width(),
                            g_inner.bottom() - y_norm * g_inner.height(),
                        )
                    })
                    .collect();
                gp.add(egui::Shape::line(curve_pts, Stroke::new(2.0_f32, accent)));
                gp.text(
                    Pos2::new(gm_rect.left() + 10.0, gm_rect.top() + 11.0),
                    egui::Align2::LEFT_CENTER,
                    format!("γ = {:.1}", gamma_exp),
                    egui::FontId::proportional(9.5),
                    accent,
                );

                ui.add_space(5.0);
                ui.label(egui::RichText::new("🎨  Color Space Profile").strong().size(10.5).color(Color32::from_rgb(148, 163, 184)));
                ui.add_space(2.0);

                let spaces = [
                    ("sRGB", "0", "0"),
                    ("Rec.709", "0", "1"),
                    ("HDR", "0", "2"),
                    ("EBU", "0", "3"),
                    ("DCI-P3", "0", "4"),
                    ("General", "0", "6"),
                ];
                let sp_w = (ui.available_width() - 8.0) / 3.0;
                egui::Grid::new("color_space_grid").num_columns(3).spacing([4.0, 4.0]).show(ui, |ui| {
                    for (i, &(name, cal, sp)) in spaces.iter().enumerate() {
                        let is_sel = self.color_space.eq_ignore_ascii_case(name);
                        let btn_id = egui::Id::new(format!("cs_btn_{name}"));

                        if Self::render_card_button(ui, btn_id, name, is_sel, Vec2::new(sp_w, 25.0), accent).clicked() {
                            self.color_space = name.into();
                            self.show_toast(format!("Color Space: {name}"));
                            self.send_cmd(&["colorspace", cal, sp]);
                        }
                        if (i + 1) % 3 == 0 { ui.end_row(); }
                    }
                });

                ui.add_space(7.0);

                // Hardware RGB Gain / Balance Header & Reset Button (Positioned at bottom)
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("🎨  Hardware RGB Gain / Balance").strong().size(10.5).color(Color32::from_rgb(148, 163, 184)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let reset_btn = ui.add(
                            egui::Button::new(egui::RichText::new("↺ Reset 50/50/50").size(9.5).color(Color32::WHITE))
                                .fill(Color32::from_rgb(28, 34, 48))
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(48, 56, 76)))
                                .rounding(Rounding::same(3.0))
                                .min_size(Vec2::new(75.0, 18.0)),
                        );
                        if reset_btn.clicked() {
                            let now = Instant::now();
                            self.red_gain = 50;
                            self.green_gain = 50;
                            self.blue_gain = 50;
                            self.last_rg_change = None;
                            self.last_gg_change = None;
                            self.last_bg_change = None;
                            self.last_user_rg_edit = now;
                            self.last_user_gg_edit = now;
                            self.last_user_bg_edit = now;
                            self.show_toast("Reset RGB Gain to 50 / 50 / 50");
                            self.send_cmd(&["gain", "reset"]);
                            self.save_settings();
                        }
                    });
                });
                ui.add_space(3.0);

                // Multi-Color RGB Spectrum Reference + Live Balance Tint Bar
                let (spec_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 5.0), egui::Sense::hover());
                let spec_cols = [
                    Color32::from_rgb(239, 68, 68),
                    Color32::from_rgb(245, 158, 11),
                    Color32::from_rgb(34, 197, 94),
                    Color32::from_rgb(6, 182, 212),
                    Color32::from_rgb(59, 130, 246),
                    Color32::from_rgb(168, 85, 247),
                ];
                let seg_w = spec_rect.width() / spec_cols.len() as f32;
                for (si, &sc) in spec_cols.iter().enumerate() {
                    let seg_r = Rect::from_min_size(
                        Pos2::new(spec_rect.left() + si as f32 * seg_w, spec_rect.top()),
                        Vec2::new(seg_w + 0.5, spec_rect.height()),
                    );
                    ui.painter().rect_filled(seg_r, Rounding::ZERO, sc);
                }
                ui.add_space(2.0);

                // Live RGB Balance Tint Bar
                let (rgb_bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 8.0), egui::Sense::hover());
                let r_c = ((self.red_gain as f32 / 100.0) * 255.0).clamp(20.0, 255.0) as u8;
                let g_c = ((self.green_gain as f32 / 100.0) * 255.0).clamp(20.0, 255.0) as u8;
                let b_c = ((self.blue_gain as f32 / 100.0) * 255.0).clamp(20.0, 255.0) as u8;
                ui.painter().rect_filled(rgb_bar, Rounding::same(4.0), Color32::from_rgb(r_c, g_c, b_c));
                ui.painter().rect_stroke(rgb_bar, Rounding::same(4.0), Stroke::new(1.0_f32, Color32::from_rgb(38, 44, 60)));

                ui.add_space(4.0);

                // Red Gain Slider
                let mut rg_val = self.red_gain;
                let mut rg_change = self.last_rg_change;
                let red_accent = Color32::from_rgb(239, 68, 68);
                if self.render_slider_card(ui, "🔴 Red Gain (0x16)", &mut rg_val, 100, "%", &[25, 50, 75, 100], &mut rg_change, red_accent) {
                    self.last_user_rg_edit = Instant::now();
                }
                self.red_gain = rg_val;
                self.last_rg_change = rg_change;

                ui.add_space(3.0);

                // Green Gain Slider
                let mut gg_val = self.green_gain;
                let mut gg_change = self.last_gg_change;
                let green_accent = Color32::from_rgb(34, 197, 94);
                if self.render_slider_card(ui, "🟢 Green Gain (0x18)", &mut gg_val, 100, "%", &[25, 50, 75, 100], &mut gg_change, green_accent) {
                    self.last_user_gg_edit = Instant::now();
                }
                self.green_gain = gg_val;
                self.last_gg_change = gg_change;

                ui.add_space(3.0);

                // Blue Gain Slider
                let mut bg_val = self.blue_gain;
                let mut bg_change = self.last_bg_change;
                let blue_accent = Color32::from_rgb(59, 130, 246);
                if self.render_slider_card(ui, "🔵 Blue Gain (0x1A)", &mut bg_val, 100, "%", &[25, 50, 75, 100], &mut bg_change, blue_accent) {
                    self.last_user_bg_edit = Instant::now();
                }
                self.blue_gain = bg_val;
                self.last_bg_change = bg_change;

                ui.add_space(4.0);
            });
    }

    fn render_auto_tab(&mut self, ui: &mut egui::Ui, accent: Color32) {
        self.render_app_rules_card(ui, accent);
        ui.add_space(3.0);

        let app_rules_btn = ui.add(
            egui::Button::new(egui::RichText::new("🎯 Configure App Auto-Mode Rules").size(10.5).color(Color32::WHITE))
                .fill(Color32::from_rgb(22, 26, 36))
                .stroke(Stroke::new(1.0, Color32::from_rgb(38, 44, 60)))
                .min_size(Vec2::new(ui.available_width(), 26.0))
                .rounding(Rounding::same(4.0)),
        );
        if app_rules_btn.clicked() {
            self.refresh_running_apps_async();
            self.show_app_rules_window = true;
        }

        ui.add_space(6.0);
        self.render_hotkeys_card(ui, accent);
        ui.add_space(3.0);

        let cfg_resp = ui.add(
            egui::Button::new(egui::RichText::new("⚙ Customize Shortcuts & Keys").size(10.5).color(Color32::WHITE))
                .fill(Color32::from_rgb(22, 26, 36))
                .stroke(Stroke::new(1.0, Color32::from_rgb(38, 44, 60)))
                .min_size(Vec2::new(ui.available_width(), 26.0))
                .rounding(Rounding::same(4.0)),
        );
        if cfg_resp.clicked() {
            self.editing_hotkeys = true;
        }

        ui.add_space(6.0);
        self.render_hdr_card(ui, accent);
        ui.add_space(4.0);
        self.render_hdr_exit_preset_card(ui, accent);
        ui.add_space(4.0);
        self.render_low_gpu_card(ui, accent);
        ui.add_space(6.0);

        // Automation Summary Card (fills Auto tab cleanly)
        egui::Frame::none()
            .fill(self.theme.surface_bg())
            .stroke(Stroke::new(1.0_f32, self.theme.surface_border()))
            .rounding(Rounding::same(6.0))
            .inner_margin(Margin::symmetric(12.0, 9.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("📋 Active App Rules Preview").strong().size(10.5).color(self.theme.text_primary()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(format!("{} hotkeys bound", self.hotkey_config.bindings.len()))
                                .size(9.5)
                                .color(self.theme.secondary()),
                        );
                    });
                });
                ui.add_space(4.0);
                if self.app_rules_config.rules.is_empty() {
                    ui.label(
                        egui::RichText::new("No executable rules yet. Click 'Configure App Auto-Mode Rules' above to add games or apps.")
                            .size(9.5)
                            .color(self.theme.text_muted()),
                    );
                } else {
                    for rule in self.app_rules_config.rules.iter().take(4) {
                        let status_dot = if rule.enabled { "●" } else { "○" };
                        let br_str = rule.brightness.map(|b| format!(" · {b}%")).unwrap_or_default();
                        ui.label(
                            egui::RichText::new(format!("{status_dot} {}  →  {}{br_str}  (Exit: {})", rule.exe_name, rule.mode, rule.on_exit))
                                .size(9.8)
                                .color(if rule.enabled { self.theme.text_primary() } else { self.theme.text_muted() }),
                        );
                    }
                    if self.app_rules_config.rules.len() > 4 {
                        ui.label(
                            egui::RichText::new(format!("+{} more rules...", self.app_rules_config.rules.len() - 4))
                                .size(9.2)
                                .color(self.theme.text_muted()),
                        );
                    }
                }
            });
    }

    fn render_tools_tab(&mut self, ui: &mut egui::Ui, accent: Color32) {
        ui.label(egui::RichText::new("🎨  Theme Accent Color").strong().size(10.5).color(Color32::from_rgb(148, 163, 184)));
        ui.add_space(2.0);

        let theme_w = (ui.available_width() - 8.0) / 3.0;
        egui::Grid::new("theme_grid").num_columns(3).spacing([4.0, 4.0]).show(ui, |ui| {
            for (i, &t) in AccentTheme::ALL.iter().enumerate() {
                let is_sel = self.theme == t;
                let btn_id = egui::Id::new(format!("theme_pick_{}", t.name()));

                let (btn_rect, resp) = ui.allocate_exact_size(Vec2::new(theme_w, 26.0), egui::Sense::click());
                let is_hov = resp.hovered();
                let bg = if is_sel {
                    t.badge_bg()
                } else if is_hov {
                    self.theme.surface_bg()
                } else {
                    Color32::from_rgb(15, 18, 25)
                };
                let stroke_c = if is_sel {
                    t.primary()
                } else if is_hov {
                    t.secondary()
                } else {
                    self.theme.surface_border()
                };
                ui.painter().rect(btn_rect, Rounding::same(5.0), bg, Stroke::new(1.0_f32, stroke_c));
                // Dual-tone swatch (Primary + Complementary Secondary)
                ui.painter().circle_filled(Pos2::new(btn_rect.left() + 9.0, btn_rect.center().y), 3.2, t.primary());
                ui.painter().circle_filled(Pos2::new(btn_rect.left() + 15.0, btn_rect.center().y), 2.5, t.secondary());
                ui.painter().text(
                    Pos2::new(btn_rect.left() + 22.0, btn_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    t.name(),
                    egui::FontId::proportional(9.5),
                    if is_sel { Color32::WHITE } else { Color32::from_rgb(190, 202, 220) },
                );
                if resp.clicked() {
                    self.theme = t;
                    self.save_settings();
                    self.show_toast(format!("Theme set to {}", t.name()));
                }
                let _ = btn_id;
                if (i + 1) % 3 == 0 { ui.end_row(); }
            }
        });

        ui.add_space(6.0);
        ui.label(egui::RichText::new("🔍  UI Scale / Text Size").strong().size(10.5).color(Color32::from_rgb(148, 163, 184)));
        ui.add_space(2.0);
        let scale_w = (ui.available_width() - 8.0) / 3.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (lbl, val) in [("100%", 1.0_f32), ("115%", 1.15_f32), ("125%", 1.25_f32)] {
                let is_sel = (self.ui_scale - val).abs() < 0.03;
                let id = egui::Id::new(format!("ui_scale_{lbl}"));
                if Self::render_card_button(ui, id, lbl, is_sel, Vec2::new(scale_w, 24.0), accent).clicked() {
                    self.ui_scale = val;
                    self.save_settings();
                    self.show_toast(format!("UI Scale set to {lbl}"));
                }
            }
        });

        ui.add_space(6.0);
        ui.label(egui::RichText::new("⚡  Quick Maintenance").strong().size(10.5).color(Color32::from_rgb(148, 163, 184)));
        ui.add_space(2.0);

        let half_w = (ui.available_width() - 4.0) / 2.0;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let unl_id = egui::Id::new("tool_unlock");
            if Self::render_card_button(ui, unl_id, "🔓 Unlock OSD", false, Vec2::new(half_w, 25.0), accent).clicked() {
                self.show_toast("OSD Keys Unlocked");
                self.send_cmd(&["unlock"]);
            }

            let lck_id = egui::Id::new("tool_lock");
            if Self::render_card_button(ui, lck_id, "🔒 Lock OSD", false, Vec2::new(half_w, 25.0), Color32::from_rgb(245, 158, 11)).clicked() {
                self.show_toast("OSD Keys Locked");
                self.send_cmd(&["keylock", "on"]);
            }
        });

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let sync_id = egui::Id::new("tool_sync");
            if Self::render_card_button(ui, sync_id, "🔄 Sync Displays", false, Vec2::new(half_w, 25.0), accent).clicked() {
                self.show_toast("All Displays Synchronized");
                self.send_cmd(&["sync"]);
            }

            let pwr_id = egui::Id::new("tool_pwr_off");
            if Self::render_card_button(ui, pwr_id, "🌙 Display Off", false, Vec2::new(half_w, 25.0), Color32::from_rgb(239, 68, 68)).clicked() {
                self.show_toast("Monitor Powering Off (DDC/CI)");
                self.send_cmd(&["power", "off"]);
            }
        });

        ui.add_space(6.0);
        ui.label(egui::RichText::new("📊  Diagnostics & Factory Control").strong().size(10.5).color(Color32::from_rgb(148, 163, 184)));
        ui.add_space(2.0);

        let tri_w = (ui.available_width() - 8.0) / 3.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let diag_id = egui::Id::new("tool_diag");
            if Self::render_card_button(ui, diag_id, "💻 Diag", false, Vec2::new(tri_w, 25.0), accent).clicked() {
                self.show_toast("Querying Diagnostics...");
                self.send_cmd(&["diag"]);
            }

            let nrg_id = egui::Id::new("tool_nrg");
            if Self::render_card_button(ui, nrg_id, "⚡ Energy", false, Vec2::new(tri_w, 25.0), accent).clicked() {
                self.show_toast("Calculating Energy...");
                self.send_cmd(&["energy"]);
            }

            let reset_id = egui::Id::new("tool_reset");
            if Self::render_card_button(ui, reset_id, "⚠ Reset", false, Vec2::new(tri_w, 25.0), Color32::from_rgb(239, 68, 68)).clicked() {
                self.show_toast("Monitor Reset to Defaults");
                self.send_cmd(&["reset"]);
            }
        });

        ui.add_space(6.0);
        ui.label(egui::RichText::new("🔬  Hardware Reports & Inspection").strong().size(10.5).color(self.theme.text_muted()));
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if Self::render_card_button(ui, egui::Id::new("tool_caps"), "🔍 Caps", false, Vec2::new(tri_w, 25.0), self.theme.secondary()).clicked() {
                self.show_toast("Reading VCP Capabilities...");
                self.send_cmd(&["caps"]);
            }
            if Self::render_card_button(ui, egui::Id::new("tool_edid"), "🖥 EDID", false, Vec2::new(tri_w, 25.0), self.theme.tertiary()).clicked() {
                self.show_toast("Reading Display EDID...");
                self.send_cmd(&["edid"]);
            }
            if Self::render_card_button(ui, egui::Id::new("tool_info"), "ℹ Info", false, Vec2::new(tri_w, 25.0), accent).clicked() {
                self.show_toast("Querying Monitor Info...");
                self.send_cmd(&["info"]);
            }
        });

        ui.add_space(6.0);
        egui::Frame::none()
            .fill(self.theme.surface_bg())
            .stroke(Stroke::new(1.0_f32, self.theme.surface_border()))
            .rounding(Rounding::same(6.0))
            .inner_margin(Margin::symmetric(12.0, 9.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("🖥 Connected Display Summary").strong().size(10.5).color(self.theme.text_primary()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).size(9.5).color(accent));
                    });
                });
                ui.add_space(3.0);
                ui.label(
                    egui::RichText::new(format!(
                        "{}  ·  {} Hz  ·  Theme: {}  ·  Scale: {}%",
                        self.monitor_name,
                        self.detected_refresh_rate,
                        self.theme.name(),
                        (self.ui_scale * 100.0).round() as u32
                    ))
                    .size(9.6)
                    .color(self.theme.text_muted()),
                );
            });
    }

    fn render_hotkey_editor(&mut self, ui: &mut egui::Ui, accent: Color32) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("⚙ Hotkeys Customizer")
                    .strong()
                    .size(12.5)
                    .color(Color32::WHITE),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("💾 Save & Apply")
                                .size(10.0)
                                .color(Color32::WHITE)
                                .strong(),
                        )
                        .fill(accent)
                        .rounding(Rounding::same(4.0))
                        .min_size(Vec2::new(76.0, 22.0)),
                    )
                    .clicked()
                {
                    if let Err(e) = self.hotkey_config.save() {
                        self.show_toast(format!("Save error: {e}"));
                    } else {
                        self.hotkeys_enabled = self.hotkey_config.enabled;
                        self.show_toast("Shortcuts Saved & Applied!");
                        self.editing_hotkeys = false;
                    }
                }

                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("↺ Defaults")
                                .size(10.0)
                                .color(Color32::from_rgb(148, 163, 184)),
                        )
                        .fill(Color32::from_rgb(22, 26, 36))
                        .stroke(Stroke::new(1.0, Color32::from_rgb(38, 44, 60)))
                        .rounding(Rounding::same(4.0))
                        .min_size(Vec2::new(56.0, 22.0)),
                    )
                    .clicked()
                {
                    self.hotkey_config = crate::hotkeys::HotkeyConfig::default();
                    self.hotkeys_enabled = self.hotkey_config.enabled;
                    let _ = self.hotkey_config.save();
                    self.show_toast("Restored Default Shortcuts");
                }
            });
        });

        ui.add_space(2.0);

        // Add Shortcut From Scratch Button Bar
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Configure shortcuts below or create new ones from scratch:")
                    .size(9.0)
                    .color(Color32::from_rgb(148, 163, 184)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let add_btn = ui.add(
                    egui::Button::new(
                        egui::RichText::new("➕ Add New Shortcut")
                            .size(10.0)
                            .color(Color32::WHITE)
                            .strong(),
                    )
                    .fill(Color32::from_rgb(16, 185, 129)) // Emerald green
                    .rounding(Rounding::same(4.0))
                    .min_size(Vec2::new(115.0, 22.0)),
                );

                if add_btn.clicked() {
                    let new_idx = self.hotkey_config.bindings.len() + 1;
                    self.hotkey_config.bindings.push(crate::hotkeys::HotkeyBinding {
                        name: format!("Custom Action {new_idx}"),
                        description: "Custom monitor shortcut".into(),
                        mod_ctrl: true,
                        mod_alt: true,
                        mod_shift: false,
                        mod_win: false,
                        key: "F1".into(),
                        command: vec!["preset".into(), "action".into()],
                    });
                    self.show_toast("New shortcut added! Configure it below.");
                }
            });
        });

        ui.add_space(4.0);

        egui::ScrollArea::vertical()
            .max_height(ui.available_height() - 10.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let keys_options = [
                    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z",
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9",
                    "UP", "DOWN", "LEFT", "RIGHT", "SPACE",
                    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12"
                ];

                let mut to_remove: Option<usize> = None;

                for (i, binding) in self.hotkey_config.bindings.iter_mut().enumerate() {
                    egui::Frame::none()
                        .fill(Color32::from_rgb(16, 19, 26))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(28, 34, 46)))
                        .rounding(Rounding::same(6.0))
                        .inner_margin(Margin::symmetric(10.0, 7.0))
                        .show(ui, |ui| {
                            // Row 1: Action Dropdown & Delete Button
                            ui.horizontal(|ui| {
                                // Find current matching template or custom
                                let cur_label = crate::hotkeys::ACTION_TEMPLATES
                                    .iter()
                                    .find(|t| t.command.iter().map(|s| s.to_string()).collect::<Vec<_>>() == binding.command)
                                    .map(|t| t.label)
                                    .unwrap_or("Custom CLI Command");

                                egui::ComboBox::from_id_source(format!("action_combo_{i}"))
                                    .selected_text(cur_label)
                                    .width(220.0)
                                    .show_ui(ui, |ui| {
                                        for t in crate::hotkeys::ACTION_TEMPLATES {
                                            let is_sel = t.command.iter().map(|s| s.to_string()).collect::<Vec<_>>() == binding.command;
                                            if ui.selectable_label(is_sel, t.label).clicked() {
                                                binding.name = t.label.into();
                                                binding.description = t.description.into();
                                                binding.command = t.command.iter().map(|s| s.to_string()).collect();
                                            }
                                        }
                                    });

                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    // Delete button
                                    let del_btn = ui.add(
                                        egui::Button::new(egui::RichText::new("🗑").size(10.0).color(Color32::from_rgb(239, 68, 68)))
                                            .fill(Color32::from_rgb(32, 20, 24))
                                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(70, 30, 36)))
                                            .rounding(Rounding::same(3.0))
                                            .min_size(Vec2::new(20.0, 18.0)),
                                    );
                                    if del_btn.clicked() {
                                        to_remove = Some(i);
                                    }

                                    ui.label(
                                        egui::RichText::new(binding.to_display_string())
                                            .strong()
                                            .size(10.5)
                                            .color(accent),
                                    );
                                });
                            });

                            ui.add_space(2.0);
                            ui.label(
                                egui::RichText::new(&binding.description)
                                    .size(8.5)
                                    .color(Color32::from_rgb(148, 163, 184)),
                            );

                            ui.add_space(5.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;

                                let ctrl_resp = ui.selectable_label(binding.mod_ctrl, "Ctrl");
                                if ctrl_resp.clicked() { binding.mod_ctrl = !binding.mod_ctrl; }

                                let alt_resp = ui.selectable_label(binding.mod_alt, "Alt");
                                if alt_resp.clicked() { binding.mod_alt = !binding.mod_alt; }

                                let shift_resp = ui.selectable_label(binding.mod_shift, "Shift");
                                if shift_resp.clicked() { binding.mod_shift = !binding.mod_shift; }

                                let win_resp = ui.selectable_label(binding.mod_win, "Win");
                                if win_resp.clicked() { binding.mod_win = !binding.mod_win; }

                                ui.label(egui::RichText::new("+").size(10.0).color(Color32::from_rgb(148, 163, 184)));

                                egui::ComboBox::from_id_source(format!("combo_key_{i}"))
                                    .selected_text(&binding.key)
                                    .width(65.0)
                                    .show_ui(ui, |ui| {
                                        for &k in &keys_options {
                                            ui.selectable_value(&mut binding.key, k.to_string(), k);
                                        }
                                    });
                            });
                        });
                    ui.add_space(4.0);
                }

                if let Some(del_idx) = to_remove {
                    self.hotkey_config.bindings.remove(del_idx);
                    self.show_toast("Shortcut removed");
                }
            });
    }

    fn render_app_rules_card(&mut self, ui: &mut egui::Ui, accent: Color32) {
        let card_h = 46.0;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), card_h), egui::Sense::click());
        let is_hovered = resp.hovered();
        let active_count = self.app_rules_config.rules.iter().filter(|r| r.enabled).count();

        let bg_color = if self.app_rules_config.enabled {
            if is_hovered {
                Color32::from_rgba_unmultiplied(accent.r() / 5, accent.g() / 5, accent.b() / 5, 255)
            } else {
                Color32::from_rgba_unmultiplied(accent.r() / 8, accent.g() / 8, accent.b() / 8, 255)
            }
        } else if is_hovered {
            Color32::from_rgb(24, 28, 38)
        } else {
            Color32::from_rgb(16, 19, 26)
        };

        let stroke_color = if self.app_rules_config.enabled {
            accent
        } else if is_hovered {
            Color32::from_rgb(60, 72, 95)
        } else {
            Color32::from_rgb(32, 38, 52)
        };

        let painter = ui.painter();
        painter.rect(rect, Rounding::same(6.0), bg_color, Stroke::new(1.0, stroke_color));

        painter.text(
            Pos2::new(rect.left() + 10.0, rect.top() + 14.0),
            egui::Align2::LEFT_CENTER,
            "🎯  App Launch Auto-Mode",
            egui::FontId::proportional(11.0),
            Color32::WHITE,
        );

        let subtext = if self.app_rules_config.enabled {
            format!("Auto-switching enabled ({active_count} active rule{})", if active_count == 1 { "" } else { "s" })
        } else {
            "Auto-switching paused (rules preserved)".to_string()
        };
        painter.text(
            Pos2::new(rect.left() + 10.0, rect.top() + 31.0),
            egui::Align2::LEFT_CENTER,
            &subtext,
            egui::FontId::proportional(9.5),
            if self.app_rules_config.enabled { accent } else { Color32::from_rgb(148, 163, 184) },
        );

        let (pill_bg, pill_stroke, status_text, status_color) = if self.app_rules_config.enabled {
            (
                self.theme.badge_bg(),
                Stroke::new(1.0, accent),
                "ACTIVE",
                Color32::WHITE,
            )
        } else {
            (
                Color32::from_rgb(24, 28, 36),
                Stroke::new(1.0, Color32::from_rgb(45, 52, 68)),
                "PAUSED",
                Color32::from_rgb(148, 163, 184),
            )
        };

        let pill_rect = Rect::from_center_size(
            Pos2::new(rect.right() - 40.0, rect.center().y),
            Vec2::new(60.0, 22.0),
        );
        painter.rect(pill_rect, Rounding::same(4.0), pill_bg, pill_stroke);
        painter.text(
            pill_rect.center(),
            egui::Align2::CENTER_CENTER,
            status_text,
            egui::FontId::proportional(9.5),
            status_color,
        );

        if resp.clicked() {
            self.app_rules_config.enabled = !self.app_rules_config.enabled;
            let _ = self.app_rules_config.save();
            if self.app_rules_config.enabled {
                self.show_toast("App Launch Auto-Mode Enabled");
            } else {
                self.show_toast("App Launch Auto-Mode Paused");
            }
        }
    }

    fn render_popup_title_bar(ctx: &egui::Context, ui: &mut egui::Ui, title: &str, accent: Color32) -> bool {
        let mut close_clicked = false;
        let mut interacting_with_btn = false;
        let header_rect = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), egui::Sense::hover());
            ui.painter().circle_filled(dot_rect.center(), 3.5, accent);
            ui.add_space(2.0);
            ui.label(egui::RichText::new(title).strong().size(11.0).color(Color32::WHITE));
            ui.label(egui::RichText::new("·").size(10.5).color(Color32::from_rgb(70, 75, 90)));
            ui.label(
                egui::RichText::new("ACER DISPLAY CENTER")
                    .size(10.0)
                    .color(Color32::from_rgb(130, 142, 165)),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;

                // Custom Close [ × ] button
                let (close_rect, close_resp) = ui.allocate_exact_size(Vec2::new(22.0, 22.0), egui::Sense::click());
                let is_close_hov = close_resp.hovered();
                let close_bg = if is_close_hov { Color32::from_rgb(220, 38, 38) } else { Color32::from_rgb(22, 25, 34) };
                let close_stroke = if is_close_hov {
                    Stroke::new(1.0, Color32::from_rgb(239, 68, 68))
                } else {
                    Stroke::new(1.0, Color32::from_rgb(38, 44, 58))
                };
                let close_color = if is_close_hov { Color32::WHITE } else { Color32::from_rgb(148, 163, 184) };
                ui.painter().rect_filled(close_rect, Rounding::same(4.0), close_bg);
                ui.painter().rect_stroke(close_rect, Rounding::same(4.0), close_stroke);
                let pad = 6.5;
                ui.painter().line_segment(
                    [
                        Pos2::new(close_rect.left() + pad, close_rect.top() + pad),
                        Pos2::new(close_rect.right() - pad, close_rect.bottom() - pad),
                    ],
                    Stroke::new(1.4, close_color),
                );
                ui.painter().line_segment(
                    [
                        Pos2::new(close_rect.left() + pad, close_rect.bottom() - pad),
                        Pos2::new(close_rect.right() - pad, close_rect.top() + pad),
                    ],
                    Stroke::new(1.4, close_color),
                );
                if close_resp.is_pointer_button_down_on() || is_close_hov {
                    interacting_with_btn = true;
                }
                if close_resp.clicked() {
                    close_clicked = true;
                }

                // Custom Minimize [ — ] button
                let (min_rect, min_resp) = ui.allocate_exact_size(Vec2::new(22.0, 22.0), egui::Sense::click());
                let is_min_hov = min_resp.hovered();
                let min_bg = if is_min_hov { Color32::from_rgb(34, 40, 56) } else { Color32::from_rgb(22, 25, 34) };
                let min_stroke = if is_min_hov {
                    Stroke::new(1.0, accent)
                } else {
                    Stroke::new(1.0, Color32::from_rgb(38, 44, 58))
                };
                let min_color = if is_min_hov { Color32::WHITE } else { Color32::from_rgb(148, 163, 184) };
                ui.painter().rect_filled(min_rect, Rounding::same(4.0), min_bg);
                ui.painter().rect_stroke(min_rect, Rounding::same(4.0), min_stroke);
                ui.painter().line_segment(
                    [
                        Pos2::new(min_rect.left() + 6.0, min_rect.center().y),
                        Pos2::new(min_rect.right() - 6.0, min_rect.center().y),
                    ],
                    Stroke::new(1.4, min_color),
                );
                if min_resp.is_pointer_button_down_on() || is_min_hov {
                    interacting_with_btn = true;
                }
                if min_resp.clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
            });
        }).response.rect;

        if !interacting_with_btn
            && !ctx.is_using_pointer()
            && ui.rect_contains_pointer(header_rect)
            && ui.input(|i| i.pointer.primary_down() && i.pointer.delta().length_sq() > 2.0)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }

        ui.add_space(4.0);
        ui.separator();
        ui.add_space(6.0);
        close_clicked
    }

    fn paint_target_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
        painter.circle_stroke(center, 6.5, Stroke::new(1.3, color));
        painter.circle_stroke(center, 3.0, Stroke::new(1.2, color));
        painter.circle_filled(center, 1.3, color);
    }

    fn paint_folder_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
        let s = Stroke::new(1.25, color);
        let top = center.y - 4.0;
        let bot = center.y + 4.5;
        let left = center.x - 5.5;
        let right = center.x + 5.5;
        painter.line_segment([Pos2::new(left, bot), Pos2::new(left, top)], s);
        painter.line_segment([Pos2::new(left, top), Pos2::new(left + 4.0, top)], s);
        painter.line_segment([Pos2::new(left + 4.0, top), Pos2::new(left + 5.5, top + 1.8)], s);
        painter.line_segment([Pos2::new(left + 5.5, top + 1.8), Pos2::new(right, top + 1.8)], s);
        painter.line_segment([Pos2::new(right, top + 1.8), Pos2::new(right, bot)], s);
        painter.line_segment([Pos2::new(right, bot), Pos2::new(left, bot)], s);
    }

    fn paint_monitor_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
        let s = Stroke::new(1.25, color);
        let rect = Rect::from_center_size(Pos2::new(center.x, center.y - 1.0), Vec2::new(11.0, 7.5));
        painter.rect_stroke(rect, Rounding::same(1.5), s);
        painter.line_segment([Pos2::new(center.x, rect.bottom()), Pos2::new(center.x, rect.bottom() + 2.5)], s);
        painter.line_segment([Pos2::new(center.x - 3.0, rect.bottom() + 2.5), Pos2::new(center.x + 3.0, rect.bottom() + 2.5)], s);
    }

    fn paint_chevron(painter: &egui::Painter, center: Pos2, up: bool, color: Color32) {
        let s = Stroke::new(1.4, color);
        let dy = if up { -2.0 } else { 2.0 };
        painter.line_segment([Pos2::new(center.x - 3.5, center.y - dy * 0.6), Pos2::new(center.x, center.y + dy * 0.8)], s);
        painter.line_segment([Pos2::new(center.x + 3.5, center.y - dy * 0.6), Pos2::new(center.x, center.y + dy * 0.8)], s);
    }

    fn paint_plus_icon(painter: &egui::Painter, center: Pos2, half: f32, color: Color32) {
        let s = Stroke::new(1.6, color);
        painter.line_segment([Pos2::new(center.x - half, center.y), Pos2::new(center.x + half, center.y)], s);
        painter.line_segment([Pos2::new(center.x, center.y - half), Pos2::new(center.x, center.y + half)], s);
    }

    fn paint_list_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
        let s = Stroke::new(1.4, color);
        for dy in [-3.5_f32, 0.0, 3.5] {
            painter.circle_filled(Pos2::new(center.x - 4.5, center.y + dy), 1.0, color);
            painter.line_segment([Pos2::new(center.x - 1.5, center.y + dy), Pos2::new(center.x + 5.0, center.y + dy)], s);
        }
    }

    fn paint_sun_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
        painter.circle_stroke(center, 2.5, Stroke::new(1.2, color));
        let s = Stroke::new(1.1, color);
        for i in 0..8 {
            let a = (i as f32) * std::f32::consts::FRAC_PI_4;
            let p1 = center + Vec2::new(a.cos() * 4.0, a.sin() * 4.0);
            let p2 = center + Vec2::new(a.cos() * 5.6, a.sin() * 5.6);
            painter.line_segment([p1, p2], s);
        }
    }

    fn paint_shield_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
        let s = Stroke::new(1.2, color);
        let pts = [
            Pos2::new(center.x, center.y - 5.2),
            Pos2::new(center.x + 4.5, center.y - 3.4),
            Pos2::new(center.x + 3.8, center.y + 1.4),
            Pos2::new(center.x, center.y + 5.2),
            Pos2::new(center.x - 3.8, center.y + 1.4),
            Pos2::new(center.x - 4.5, center.y - 3.4),
        ];
        for w in 0..pts.len() {
            painter.line_segment([pts[w], pts[(w + 1) % pts.len()]], s);
        }
    }

    fn paint_refresh_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
        let r = 4.5;
        let s = Stroke::new(1.3, color);
        let segs = 12;
        for i in 0..segs {
            let a0 = -0.3 + (i as f32 / segs as f32) * (std::f32::consts::TAU * 0.78);
            let a1 = -0.3 + ((i + 1) as f32 / segs as f32) * (std::f32::consts::TAU * 0.78);
            painter.line_segment(
                [center + Vec2::new(a0.cos() * r, a0.sin() * r), center + Vec2::new(a1.cos() * r, a1.sin() * r)],
                s,
            );
        }
        let tip = center + Vec2::new((-0.3_f32).cos() * r, (-0.3_f32).sin() * r);
        painter.line_segment([tip, tip + Vec2::new(-3.2, -0.8)], s);
        painter.line_segment([tip, tip + Vec2::new(-0.2, -3.2)], s);
    }

    fn paint_play_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
        let pts = vec![
            Pos2::new(center.x - 3.2, center.y - 4.4),
            Pos2::new(center.x + 4.4, center.y),
            Pos2::new(center.x - 3.2, center.y + 4.4),
        ];
        painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
    }

    fn paint_trash_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
        let s = Stroke::new(1.25, color);
        painter.line_segment([Pos2::new(center.x - 5.0, center.y - 3.2), Pos2::new(center.x + 5.0, center.y - 3.2)], s);
        painter.line_segment([Pos2::new(center.x - 2.0, center.y - 5.0), Pos2::new(center.x + 2.0, center.y - 5.0)], s);
        painter.line_segment([Pos2::new(center.x - 3.8, center.y - 3.2), Pos2::new(center.x - 3.2, center.y + 5.0)], s);
        painter.line_segment([Pos2::new(center.x + 3.8, center.y - 3.2), Pos2::new(center.x + 3.2, center.y + 5.0)], s);
        painter.line_segment([Pos2::new(center.x - 3.2, center.y + 5.0), Pos2::new(center.x + 3.2, center.y + 5.0)], s);
        painter.line_segment([Pos2::new(center.x - 1.2, center.y - 1.2), Pos2::new(center.x - 1.0, center.y + 3.2)], Stroke::new(1.0, color));
        painter.line_segment([Pos2::new(center.x + 1.2, center.y - 1.2), Pos2::new(center.x + 1.0, center.y + 3.2)], Stroke::new(1.0, color));
    }

    fn render_app_rules_popup(&mut self, ctx: &egui::Context, accent: Color32) {
        let popup_w = 660.0;
        let popup_h = 540.0;

        let mut builder = egui::ViewportBuilder::default()
            .with_inner_size([popup_w, popup_h])
            .with_min_inner_size([600.0, 450.0])
            .with_title("App Auto-Mode Rules — Acer Display Center")
            .with_decorations(false)
            .with_resizable(true)
            .with_always_on_top()
            .with_active(true);

        #[cfg(windows)]
        if let Some(pos) = get_center_popup_pos(popup_w, popup_h) {
            builder = builder.with_position(pos);
        }

        let viewport_id = egui::ViewportId::from_hash_of("acer_app_rules_popup");
        ctx.show_viewport_immediate(viewport_id, builder, |vctx, _class| {
            if vctx.input(|i| i.viewport().close_requested() || i.key_pressed(egui::Key::Escape)) {
                self.show_app_rules_window = false;
                self.browsing_exe = false;
                return;
            }

            // Apply cohesive dark studio visuals (prevents harsh gray default ComboBoxes & pure-black TextEdit)
            let mut visuals = egui::Visuals::dark();
            visuals.panel_fill = self.theme.canvas_bg();
            visuals.window_fill = Color32::from_rgb(16, 20, 28);
            visuals.extreme_bg_color = Color32::from_rgb(12, 15, 22);
            visuals.override_text_color = Some(self.theme.text_primary());
            visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 65);
            visuals.selection.stroke = Stroke::new(1.0_f32, accent);

            visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(18, 22, 30);
            visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(36, 44, 58));
            visuals.widgets.noninteractive.rounding = Rounding::same(5.0);

            visuals.widgets.inactive.bg_fill = Color32::from_rgb(20, 25, 35);
            visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(20, 25, 35);
            visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(42, 52, 70));
            visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(215, 225, 240));
            visuals.widgets.inactive.rounding = Rounding::same(5.0);

            visuals.widgets.hovered.bg_fill = Color32::from_rgb(26, 33, 46);
            visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(26, 33, 46);
            visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, accent);
            visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
            visuals.widgets.hovered.rounding = Rounding::same(5.0);

            visuals.widgets.active.bg_fill = Color32::from_rgb(30, 38, 54);
            visuals.widgets.active.weak_bg_fill = Color32::from_rgb(30, 38, 54);
            visuals.widgets.active.bg_stroke = Stroke::new(1.2_f32, accent);
            visuals.widgets.active.rounding = Rounding::same(5.0);
            vctx.set_visuals(visuals);

            vctx.style_mut(|style| {
                style.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(13.0));
                style.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(12.5));
                style.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(11.5));
                style.text_styles.insert(egui::TextStyle::Monospace, egui::FontId::monospace(12.5));
                style.spacing.button_padding = Vec2::new(8.0, 4.0);
            });

            let mut changed = false;

            egui::CentralPanel::default()
                .frame(
                    egui::Frame::none()
                        .fill(self.theme.canvas_bg())
                        .stroke(Stroke::new(1.0_f32, self.theme.surface_border()))
                        .rounding(Rounding::same(10.0))
                        .inner_margin(Margin::symmetric(16.0, 12.0)),
                )
                .show(vctx, |ui| {
                    if Self::render_popup_title_bar(vctx, ui, "APP AUTO-MODE RULES", accent) {
                        self.show_app_rules_window = false;
                        self.browsing_exe = false;
                        return;
                    }

                    // Header row: painted target icon + title + Watcher Active/Paused toggle pill
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.horizontal(|ui| {
                                let (ico_rect, _) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), egui::Sense::hover());
                                Self::paint_target_icon(ui.painter(), ico_rect.center(), accent);
                                ui.label(
                                    egui::RichText::new("App Launch Auto-Mode Rules")
                                        .strong()
                                        .size(16.0)
                                        .color(Color32::WHITE),
                                );
                            });
                            ui.label(
                                egui::RichText::new("Automatically switch Display Mode when selected executables launch")
                                    .size(11.8)
                                    .color(Color32::from_rgb(152, 166, 188)),
                            );
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let active = self.app_rules_config.enabled;
                            let pill_size = Vec2::new(138.0, 30.0);
                            let (pill_rect, pill_resp) = ui.allocate_exact_size(pill_size, egui::Sense::click());
                            let hov = pill_resp.hovered();
                            let (en_txt, en_bg, en_stroke, en_col) = if active {
                                (
                                    "Watcher Active",
                                    if hov { Color32::from_rgb(20, 74, 52) } else { Color32::from_rgb(14, 54, 38) },
                                    Stroke::new(1.0_f32, if hov { Color32::from_rgb(74, 222, 128) } else { Color32::from_rgb(34, 197, 94) }),
                                    Color32::from_rgb(74, 222, 128),
                                )
                            } else {
                                (
                                    "Watcher Paused",
                                    if hov { Color32::from_rgb(38, 44, 58) } else { Color32::from_rgb(26, 30, 40) },
                                    Stroke::new(1.0_f32, if hov { Color32::from_rgb(148, 163, 184) } else { Color32::from_rgb(58, 68, 92) }),
                                    Color32::from_rgb(165, 178, 198),
                                )
                            };
                            ui.painter().rect_filled(pill_rect, Rounding::same(6.0), en_bg);
                            ui.painter().rect_stroke(pill_rect, Rounding::same(6.0), en_stroke);
                            let dot_c = Pos2::new(pill_rect.left() + 18.0, pill_rect.center().y);
                            if active {
                                ui.painter().circle_filled(dot_c, 6.0, Color32::from_rgba_unmultiplied(74, 222, 128, 40));
                                ui.painter().circle_filled(dot_c, 3.6, en_col);
                            } else {
                                ui.painter().circle_stroke(dot_c, 3.6, Stroke::new(1.4, en_col));
                            }
                            ui.painter().text(
                                Pos2::new(pill_rect.left() + 31.0, pill_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                en_txt,
                                egui::FontId::proportional(12.2),
                                en_col,
                            );
                            if pill_resp
                                .on_hover_text(if active {
                                    "Click to pause automatic rule switching"
                                } else {
                                    "Click to resume automatic rule switching"
                                })
                                .clicked()
                            {
                                self.app_rules_config.enabled = !self.app_rules_config.enabled;
                                self.show_toast(if self.app_rules_config.enabled {
                                    "Background watcher resumed"
                                } else {
                                    "Background watcher paused"
                                });
                                changed = true;
                            }
                        });
                    });

                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(10.0);

                    // Add Application Rule Card
                    let mut submit_rule = false;
                    egui::Frame::none()
                        .fill(self.theme.surface_bg())
                        .stroke(Stroke::new(1.0_f32, self.theme.surface_border()))
                        .rounding(Rounding::same(8.0))
                        .inner_margin(Margin::same(14.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (plus_rect, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), egui::Sense::hover());
                                Self::paint_plus_icon(ui.painter(), plus_rect.center(), 4.5, accent);
                                ui.label(
                                    egui::RichText::new("Add Application Rule")
                                        .strong()
                                        .size(13.0)
                                        .color(accent),
                                );
                            });
                            ui.add_space(8.0);

                            // Row 1: Bordered Input + Browse Button + Running Apps Toggle
                            let browse_w = if cfg!(windows) { 114.0 } else { 116.0 };
                            let running_w = 112.0;
                            let gap = 6.0;
                            let mut input_enter = false;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                let edit_w = (ui.available_width() - browse_w - running_w - gap * 2.0).max(160.0);

                                let input_id = ui.make_persistent_id("app_rule_exe_input_field");
                                let has_focus = ui.memory(|m| m.has_focus(input_id));
                                let field_frame = egui::Frame::none()
                                    .fill(Color32::from_rgb(12, 15, 22))
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if has_focus { accent } else { Color32::from_rgb(42, 52, 70) },
                                    ))
                                    .rounding(Rounding::same(5.0))
                                    .inner_margin(Margin::symmetric(8.0, 5.0));

                                ui.allocate_ui_with_layout(
                                    Vec2::new(edit_w, 30.0),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        field_frame.show(ui, |ui| {
                                            ui.set_min_size(Vec2::new(edit_w - 16.0, 18.0));
                                            let hint_txt = if cfg!(windows) {
                                                "e.g. eldenring.exe or C:\\Games\\app.exe"
                                            } else {
                                                "e.g. vlc, steam, or /usr/bin/mpv"
                                            };
                                            let clear_reserve = if self.app_rule_exe_input.is_empty() { 0.0 } else { 20.0 };
                                            let resp = ui.add(
                                                egui::TextEdit::singleline(&mut self.app_rule_exe_input)
                                                    .id(input_id)
                                                    .frame(false)
                                                    .desired_width((edit_w - 22.0 - clear_reserve).max(80.0))
                                                    .font(egui::FontId::proportional(12.8))
                                                    .hint_text(
                                                        egui::RichText::new(hint_txt)
                                                            .color(Color32::from_rgb(100, 114, 138)),
                                                    ),
                                            );
                                            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                                input_enter = true;
                                            }
                                            if !self.app_rule_exe_input.is_empty() {
                                                let (cr, cresp) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), egui::Sense::click());
                                                let cc = if cresp.hovered() { Color32::WHITE } else { Color32::from_rgb(130, 142, 165) };
                                                let p = cr.center();
                                                ui.painter().line_segment([p + Vec2::new(-3.5, -3.5), p + Vec2::new(3.5, 3.5)], Stroke::new(1.3, cc));
                                                ui.painter().line_segment([p + Vec2::new(-3.5, 3.5), p + Vec2::new(3.5, -3.5)], Stroke::new(1.3, cc));
                                                if cresp.on_hover_text("Clear").clicked() {
                                                    self.app_rule_exe_input.clear();
                                                }
                                            }
                                        });
                                    },
                                );

                                // Browse Button (vector folder icon)
                                let (b_rect, b_resp) = ui.allocate_exact_size(
                                    Vec2::new(browse_w, 30.0),
                                    if self.browsing_exe { egui::Sense::hover() } else { egui::Sense::click() },
                                );
                                let b_hov = b_resp.hovered() && !self.browsing_exe;
                                let b_bg = if b_hov { Color32::from_rgb(36, 46, 66) } else { Color32::from_rgb(26, 33, 47) };
                                let b_stroke = Stroke::new(1.0_f32, if b_hov { accent } else { Color32::from_rgb(50, 62, 84) });
                                let b_col = if self.browsing_exe { Color32::from_rgb(130, 144, 168) } else { self.theme.text_primary() };
                                ui.painter().rect_filled(b_rect, Rounding::same(5.0), b_bg);
                                ui.painter().rect_stroke(b_rect, Rounding::same(5.0), b_stroke);
                                Self::paint_folder_icon(ui.painter(), Pos2::new(b_rect.left() + 18.0, b_rect.center().y), b_col);
                                let browse_lbl = if self.browsing_exe {
                                    "Waiting..."
                                } else if cfg!(windows) {
                                    "Browse .exe"
                                } else {
                                    "Browse App"
                                };
                                ui.painter().text(
                                    Pos2::new(b_rect.left() + 31.0, b_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    browse_lbl,
                                    egui::FontId::proportional(12.2),
                                    b_col,
                                );
                                if b_resp.clicked() && !self.browsing_exe {
                                    self.browsing_exe = true;
                                    let tx = self.tx_browse_exe.clone();
                                    std::thread::spawn(move || {
                                        let res = crate::app_rules::browse_exe_dialog();
                                        let _ = tx.send(res);
                                    });
                                }

                                // Running Apps Picker Toggle (vector monitor + chevron)
                                let (r_rect, r_resp) = ui.allocate_exact_size(Vec2::new(running_w, 30.0), egui::Sense::click());
                                let r_hov = r_resp.hovered();
                                let r_open = self.show_running_apps_picker;
                                let r_bg = if r_open {
                                    self.theme.badge_bg()
                                } else if r_hov {
                                    Color32::from_rgb(32, 40, 58)
                                } else {
                                    Color32::from_rgb(24, 29, 40)
                                };
                                let r_stroke = Stroke::new(
                                    1.0_f32,
                                    if r_open || r_hov { accent } else { Color32::from_rgb(48, 58, 78) },
                                );
                                let r_col = if r_open { Color32::WHITE } else { self.theme.text_primary() };
                                ui.painter().rect_filled(r_rect, Rounding::same(5.0), r_bg);
                                ui.painter().rect_stroke(r_rect, Rounding::same(5.0), r_stroke);
                                Self::paint_monitor_icon(ui.painter(), Pos2::new(r_rect.left() + 18.0, r_rect.center().y), if r_open { accent } else { r_col });
                                ui.painter().text(
                                    Pos2::new(r_rect.left() + 31.0, r_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    "Running",
                                    egui::FontId::proportional(12.2),
                                    r_col,
                                );
                                Self::paint_chevron(ui.painter(), Pos2::new(r_rect.right() - 16.0, r_rect.center().y), r_open, if r_open { accent } else { Color32::from_rgb(160, 174, 198) });
                                if r_resp.on_hover_text("Pick from currently running applications").clicked() {
                                    self.show_running_apps_picker = !self.show_running_apps_picker;
                                    if self.show_running_apps_picker {
                                        self.refresh_running_apps_async();
                                    }
                                }
                            });

                            // Determine normalized preview & whether this updates an existing rule
                            let parsed_preview = crate::app_rules::normalize_exe_input(&self.app_rule_exe_input);
                            let is_updating_existing = parsed_preview.as_ref().map(|(name, _)| {
                                let lower = name.to_ascii_lowercase();
                                self.app_rules_config
                                    .rules
                                    .iter()
                                    .any(|r| r.exe_name.to_ascii_lowercase() == lower)
                            }).unwrap_or(false);

                            if !self.app_rule_exe_input.trim().is_empty() {
                                ui.add_space(4.0);
                                match &parsed_preview {
                                    Some((name, Some(_))) => {
                                        ui.label(
                                            egui::RichText::new(format!("Matches executable: {name}"))
                                                .size(11.0)
                                                .color(Color32::from_rgb(120, 140, 168)),
                                        );
                                    }
                                    None => {
                                        ui.label(
                                            egui::RichText::new("Enter a valid executable filename (not a bare directory).")
                                                .size(11.0)
                                                .color(Color32::from_rgb(248, 113, 113)),
                                        );
                                    }
                                    _ => {}
                                }
                            }

                            ui.add_space(10.0);

                            // Aligned 2x2 Options Grid + Right-aligned Add/Update Rule button
                            let bl_label = |v: Option<u32>| -> &'static str {
                                match v {
                                    None => "Keep",
                                    Some(0) => "Off",
                                    Some(1) => "Lv 1",
                                    Some(2) => "Lv 2",
                                    Some(3) => "Lv 3",
                                    _ => "Lv 4",
                                }
                            };

                            ui.horizontal(|ui| {
                                egui::Grid::new("add_rule_options_grid")
                                    .num_columns(4)
                                    .spacing([10.0, 8.0])
                                    .show(ui, |ui| {
                                        ui.label(egui::RichText::new("On Launch:").size(12.0).color(Color32::from_rgb(165, 178, 198)));
                                        egui::ComboBox::from_id_source("add_rule_mode")
                                            .selected_text(egui::RichText::new(&self.app_rule_mode_input).size(12.0).color(Color32::WHITE))
                                            .width(106.0)
                                            .show_ui(ui, |ui| {
                                                for &m in crate::app_rules::APP_MODE_OPTIONS {
                                                    ui.selectable_value(&mut self.app_rule_mode_input, m.to_string(), m);
                                                }
                                            });

                                        ui.label(egui::RichText::new("On Exit:").size(12.0).color(Color32::from_rgb(165, 178, 198)));
                                        egui::ComboBox::from_id_source("add_rule_exit")
                                            .selected_text(egui::RichText::new(&self.app_rule_exit_input).size(12.0).color(Color32::WHITE))
                                            .width(106.0)
                                            .show_ui(ui, |ui| {
                                                for &m in crate::app_rules::APP_EXIT_OPTIONS {
                                                    ui.selectable_value(&mut self.app_rule_exit_input, m.to_string(), m);
                                                }
                                            });
                                        ui.end_row();

                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 5.0;
                                            let (sr, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), egui::Sense::hover());
                                            Self::paint_sun_icon(ui.painter(), sr.center(), Color32::from_rgb(250, 204, 21));
                                            ui.label(egui::RichText::new("Brightness:").size(12.0).color(Color32::from_rgb(148, 163, 184)));
                                        });
                                        let br_txt = match self.app_rule_brightness_input {
                                            None => "Keep".to_string(),
                                            Some(v) => format!("{v}%"),
                                        };
                                        egui::ComboBox::from_id_source("add_rule_brightness")
                                            .selected_text(egui::RichText::new(br_txt).size(12.0).color(Color32::WHITE))
                                            .width(106.0)
                                            .show_ui(ui, |ui| {
                                                ui.selectable_value(&mut self.app_rule_brightness_input, None, "Keep");
                                                for v in [10, 20, 30, 40, 50, 60, 70, 80, 90, 100] {
                                                    ui.selectable_value(&mut self.app_rule_brightness_input, Some(v), format!("{v}%"));
                                                }
                                            });

                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 5.0;
                                            let (shr, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), egui::Sense::hover());
                                            Self::paint_shield_icon(ui.painter(), shr.center(), Color32::from_rgb(96, 165, 250));
                                            ui.label(egui::RichText::new("Blue Light:").size(12.0).color(Color32::from_rgb(148, 163, 184)));
                                        });
                                        egui::ComboBox::from_id_source("add_rule_bluelight")
                                            .selected_text(egui::RichText::new(bl_label(self.app_rule_bluelight_input)).size(12.0).color(Color32::WHITE))
                                            .width(106.0)
                                            .show_ui(ui, |ui| {
                                                ui.selectable_value(&mut self.app_rule_bluelight_input, None, "Keep");
                                                ui.selectable_value(&mut self.app_rule_bluelight_input, Some(0), "Off");
                                                ui.selectable_value(&mut self.app_rule_bluelight_input, Some(1), "Lv 1");
                                                ui.selectable_value(&mut self.app_rule_bluelight_input, Some(2), "Lv 2");
                                                ui.selectable_value(&mut self.app_rule_bluelight_input, Some(3), "Lv 3");
                                                ui.selectable_value(&mut self.app_rule_bluelight_input, Some(4), "Lv 4");
                                            });
                                        ui.end_row();
                                    });

                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Max), |ui| {
                                    let can_add = parsed_preview.is_some();
                                    let btn_size = Vec2::new(122.0, 32.0);
                                    let (add_rect, add_resp) = ui.allocate_exact_size(
                                        btn_size,
                                        if can_add { egui::Sense::click() } else { egui::Sense::hover() },
                                    );
                                    let hov = add_resp.hovered() && can_add;
                                    let add_bg = if can_add {
                                        if hov { accent } else { Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 215) }
                                    } else {
                                        Color32::from_rgb(26, 31, 42)
                                    };
                                    let add_stroke = Stroke::new(
                                        1.0_f32,
                                        if can_add { accent } else { Color32::from_rgb(44, 52, 68) },
                                    );
                                    let add_fg = if can_add {
                                        Color32::from_rgb(10, 14, 20)
                                    } else {
                                        Color32::from_rgb(105, 118, 138)
                                    };
                                    ui.painter().rect_filled(add_rect, Rounding::same(6.0), add_bg);
                                    ui.painter().rect_stroke(add_rect, Rounding::same(6.0), add_stroke);
                                    Self::paint_plus_icon(ui.painter(), Pos2::new(add_rect.left() + 18.0, add_rect.center().y), 4.2, add_fg);
                                    ui.painter().text(
                                        Pos2::new(add_rect.left() + 28.0, add_rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        if is_updating_existing { "Update Rule" } else { "Add Rule" },
                                        egui::FontId::proportional(12.5),
                                        add_fg,
                                    );
                                    let tip = if can_add {
                                        if is_updating_existing {
                                            "Update existing rule (Enter)"
                                        } else {
                                            "Save new auto-mode rule (Enter)"
                                        }
                                    } else {
                                        "Enter an executable name or path first"
                                    };
                                    if add_resp.on_hover_text(tip).clicked() && can_add {
                                        submit_rule = true;
                                    }
                                });
                            });

                            if (submit_rule || input_enter) && parsed_preview.is_some() {
                                if let Some((exe_name, exe_path)) = parsed_preview {
                                    let lower = exe_name.to_ascii_lowercase();
                                    if let Some(existing) = self
                                        .app_rules_config
                                        .rules
                                        .iter_mut()
                                        .find(|r| r.exe_name.to_ascii_lowercase() == lower)
                                    {
                                        existing.enabled = true;
                                        existing.mode = self.app_rule_mode_input.clone();
                                        existing.on_exit = self.app_rule_exit_input.clone();
                                        existing.brightness = self.app_rule_brightness_input;
                                        existing.bluelight = self.app_rule_bluelight_input;
                                        if exe_path.is_some() {
                                            existing.exe_path = exe_path;
                                        }
                                        self.show_toast(format!("Updated rule for {exe_name}"));
                                    } else {
                                        self.app_rules_config.rules.push(crate::app_rules::AppModeRule {
                                            enabled: true,
                                            exe_name: exe_name.clone(),
                                            exe_path,
                                            mode: self.app_rule_mode_input.clone(),
                                            on_exit: self.app_rule_exit_input.clone(),
                                            brightness: self.app_rule_brightness_input,
                                            bluelight: self.app_rule_bluelight_input,
                                        });
                                        self.show_toast(format!("Added rule: {exe_name} -> {}", self.app_rule_mode_input));
                                    }
                                    self.app_rule_exe_input.clear();
                                    changed = true;
                                }
                            }

                            if self.show_running_apps_picker {
                                ui.add_space(10.0);
                                egui::Frame::none()
                                    .fill(Color32::from_rgb(12, 15, 22))
                                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 66)))
                                    .rounding(Rounding::same(6.0))
                                    .inner_margin(Margin::same(10.0))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new("Select a running application:")
                                                    .strong()
                                                    .size(11.8)
                                                    .color(Color32::from_rgb(190, 204, 225)),
                                            );
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                let (ref_rect, ref_resp) = ui.allocate_exact_size(Vec2::new(78.0, 24.0), egui::Sense::click());
                                                let ref_hov = ref_resp.hovered();
                                                ui.painter().rect_filled(
                                                    ref_rect,
                                                    Rounding::same(4.0),
                                                    if ref_hov { Color32::from_rgb(30, 40, 56) } else { Color32::from_rgb(20, 26, 36) },
                                                );
                                                ui.painter().rect_stroke(
                                                    ref_rect,
                                                    Rounding::same(4.0),
                                                    Stroke::new(1.0_f32, if ref_hov { accent } else { Color32::from_rgb(44, 54, 72) }),
                                                );
                                                Self::paint_refresh_icon(ui.painter(), Pos2::new(ref_rect.left() + 14.0, ref_rect.center().y), accent);
                                                ui.painter().text(
                                                    Pos2::new(ref_rect.left() + 24.0, ref_rect.center().y),
                                                    egui::Align2::LEFT_CENTER,
                                                    if self.loading_running_apps { "..." } else { "Refresh" },
                                                    egui::FontId::proportional(11.3),
                                                    accent,
                                                );
                                                if ref_resp.clicked() {
                                                    self.refresh_running_apps_async();
                                                }
                                            });
                                        });
                                        ui.add_space(6.0);
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.app_rule_running_filter)
                                                .desired_width(ui.available_width())
                                                .font(egui::FontId::proportional(12.0))
                                                .hint_text("Filter running apps..."),
                                        );
                                        ui.add_space(6.0);

                                        if self.loading_running_apps && self.app_rule_running_apps.is_empty() {
                                            ui.label(
                                                egui::RichText::new("Scanning running applications...")
                                                    .size(12.0)
                                                    .color(Color32::from_rgb(148, 163, 184)),
                                            );
                                        } else {
                                            let filter_lower = self.app_rule_running_filter.trim().to_ascii_lowercase();
                                            let filtered: Vec<_> = self
                                                .app_rule_running_apps
                                                .iter()
                                                .filter(|a| {
                                                    filter_lower.is_empty()
                                                        || a.exe_name.to_ascii_lowercase().contains(&filter_lower)
                                                        || a.window_title.to_ascii_lowercase().contains(&filter_lower)
                                                })
                                                .cloned()
                                                .collect();
                                            if filtered.is_empty() {
                                                ui.label(
                                                    egui::RichText::new("No matching desktop apps found.")
                                                        .size(12.0)
                                                        .color(Color32::from_rgb(148, 163, 184)),
                                                );
                                            } else {
                                                egui::ScrollArea::vertical()
                                                    .id_source("running_apps_scroll")
                                                    .max_height(140.0)
                                                    .auto_shrink([false, false])
                                                    .show(ui, |ui| {
                                                        for app in filtered {
                                                            let full_tip = app.exe_path.clone().unwrap_or_else(|| app.exe_name.clone());
                                                            let (row_rect, row_resp) = ui.allocate_exact_size(
                                                                Vec2::new(ui.available_width(), 26.0),
                                                                egui::Sense::click(),
                                                            );
                                                            let r_hov = row_resp.hovered();
                                                            ui.painter().rect_filled(
                                                                row_rect,
                                                                Rounding::same(4.0),
                                                                if r_hov { Color32::from_rgb(28, 38, 54) } else { Color32::from_rgb(18, 22, 31) },
                                                            );
                                                            if r_hov {
                                                                ui.painter().rect_stroke(row_rect, Rounding::same(4.0), Stroke::new(1.0_f32, accent));
                                                            }
                                                            let detail = if app.window_title == app.exe_name {
                                                                String::new()
                                                            } else {
                                                                format!("  —  {}", app.window_title)
                                                            };
                                                            let combined = format!("{}{detail}", app.exe_name);
                                                            let truncated = if combined.chars().count() > 68 {
                                                                let mut s: String = combined.chars().take(67).collect();
                                                                s.push('…');
                                                                s
                                                            } else {
                                                                combined
                                                            };
                                                            ui.painter().text(
                                                                Pos2::new(row_rect.left() + 10.0, row_rect.center().y),
                                                                egui::Align2::LEFT_CENTER,
                                                                truncated,
                                                                egui::FontId::proportional(12.0),
                                                                if r_hov { Color32::WHITE } else { Color32::from_rgb(215, 225, 240) },
                                                            );
                                                            if row_resp.on_hover_text(full_tip).clicked() {
                                                                self.app_rule_exe_input = app.exe_path.unwrap_or(app.exe_name);
                                                                self.app_rule_running_filter.clear();
                                                                self.show_running_apps_picker = false;
                                                            }
                                                            ui.add_space(2.0);
                                                        }
                                                    });
                                            }
                                        }
                                    });
                            }
                        });

                    ui.add_space(12.0);

                    if !self.app_rules_config.enabled && !self.app_rules_config.rules.is_empty() {
                        egui::Frame::none()
                            .fill(Color32::from_rgb(48, 36, 16))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(180, 120, 32)))
                            .rounding(Rounding::same(5.0))
                            .inner_margin(Margin::symmetric(10.0, 6.0))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new("Watcher is paused — configured rules will not trigger automatically.")
                                        .size(11.5)
                                        .color(Color32::from_rgb(251, 191, 36)),
                                );
                            });
                        ui.add_space(8.0);
                    }

                    // Configured Rules Header
                    ui.horizontal(|ui| {
                        let (l_rect, _) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), egui::Sense::hover());
                        Self::paint_list_icon(ui.painter(), l_rect.center(), Color32::from_rgb(180, 194, 218));
                        ui.label(
                            egui::RichText::new(format!("Configured Rules ({})", self.app_rules_config.rules.len()))
                                .strong()
                                .size(13.2)
                                .color(Color32::from_rgb(210, 220, 236)),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new("Auto-saved to background watcher")
                                    .size(11.3)
                                    .color(Color32::from_rgb(128, 142, 165)),
                            );
                        });
                    });
                    ui.add_space(6.0);

                    // Reserve space for inline toast bar at bottom
                    let toast_reserve = 30.0;
                    let list_h = (ui.available_height() - toast_reserve).max(110.0);
                    egui::ScrollArea::vertical()
                        .id_source("app_rules_list_scroll")
                        .max_height(list_h)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if self.app_rules_config.rules.is_empty() {
                                let empty_h = list_h.max(120.0);
                                let (empty_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), empty_h), egui::Sense::hover());
                                ui.painter().rect_filled(empty_rect, Rounding::same(8.0), Color32::from_rgb(15, 18, 25));
                                ui.painter().rect_stroke(empty_rect, Rounding::same(8.0), Stroke::new(1.0_f32, Color32::from_rgb(30, 38, 52)));

                                let center = empty_rect.center();
                                Self::paint_target_icon(ui.painter(), Pos2::new(center.x, center.y - 28.0), Color32::from_rgb(70, 82, 106));
                                ui.painter().text(
                                    Pos2::new(center.x, center.y - 2.0),
                                    egui::Align2::CENTER_CENTER,
                                    "No application rules configured yet",
                                    egui::FontId::proportional(13.5),
                                    Color32::from_rgb(176, 190, 212),
                                );
                                let empty_hint = if cfg!(windows) {
                                    "Browse an .exe, pick a running app, or type a process name above."
                                } else {
                                    "Browse an app, pick a running process, or type a process name above."
                                };
                                ui.painter().text(
                                    Pos2::new(center.x, center.y + 20.0),
                                    egui::Align2::CENTER_CENTER,
                                    empty_hint,
                                    egui::FontId::proportional(11.8),
                                    Color32::from_rgb(114, 128, 152),
                                );
                            } else {
                                let mut to_remove: Option<usize> = None;
                                let mut test_rule: Option<(String, Option<u32>, Option<u32>)> = None;
                                let active_exe_lower = self
                                    .active_app_rule
                                    .as_ref()
                                    .map(|a| a.exe_name.to_ascii_lowercase());

                                for (idx, rule) in self.app_rules_config.rules.iter_mut().enumerate() {
                                    let is_live_active = active_exe_lower
                                        .as_deref()
                                        .map(|a| a == rule.exe_name.to_ascii_lowercase())
                                        .unwrap_or(false);
                                    let rule_id_key = format!(
                                        "{}_{}",
                                        rule.exe_name,
                                        rule.exe_path.as_deref().unwrap_or("")
                                    );
                                    let card_stroke = if is_live_active {
                                        Stroke::new(1.2_f32, accent)
                                    } else if rule.enabled && self.app_rules_config.enabled {
                                        Stroke::new(1.0_f32, Color32::from_rgb(40, 50, 68))
                                    } else {
                                        Stroke::new(1.0_f32, Color32::from_rgb(28, 34, 46))
                                    };
                                    egui::Frame::none()
                                        .fill(Color32::from_rgb(18, 22, 31))
                                        .stroke(card_stroke)
                                        .rounding(Rounding::same(6.0))
                                        .inner_margin(Margin::symmetric(12.0, 9.0))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                if ui.checkbox(&mut rule.enabled, "").changed() {
                                                    changed = true;
                                                }

                                                // Reserve width for right-hand controls so long exe names truncate cleanly
                                                let right_controls_w = 326.0;
                                                let left_w = (ui.available_width() - right_controls_w).max(90.0);
                                                ui.allocate_ui_with_layout(
                                                    Vec2::new(left_w, 24.0),
                                                    egui::Layout::left_to_right(egui::Align::Center),
                                                    |ui| {
                                                        let exe_lbl = ui.add(
                                                            egui::Label::new(
                                                                egui::RichText::new(&rule.exe_name)
                                                                    .strong()
                                                                    .size(13.0)
                                                                    .color(if rule.enabled {
                                                                        Color32::WHITE
                                                                    } else {
                                                                        Color32::from_rgb(130, 142, 164)
                                                                    }),
                                                            )
                                                            .truncate(),
                                                        );
                                                        if let Some(p) = &rule.exe_path {
                                                            exe_lbl.on_hover_text(p);
                                                        }
                                                        if is_live_active {
                                                            egui::Frame::none()
                                                                .fill(self.theme.badge_bg())
                                                                .stroke(Stroke::new(1.0_f32, accent))
                                                                .rounding(Rounding::same(4.0))
                                                                .inner_margin(Margin::symmetric(5.0, 1.0))
                                                                .show(ui, |ui| {
                                                                    ui.label(egui::RichText::new("ACTIVE").size(9.5).strong().color(accent));
                                                                });
                                                        }
                                                    },
                                                );

                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    ui.spacing_mut().item_spacing.x = 6.0;

                                                    // Delete button (vector trash)
                                                    let (del_rect, del_resp) = ui.allocate_exact_size(Vec2::new(26.0, 26.0), egui::Sense::click());
                                                    let del_hov = del_resp.hovered();
                                                    ui.painter().rect_filled(
                                                        del_rect,
                                                        Rounding::same(4.0),
                                                        if del_hov { Color32::from_rgb(66, 26, 32) } else { Color32::from_rgb(34, 22, 26) },
                                                    );
                                                    ui.painter().rect_stroke(
                                                        del_rect,
                                                        Rounding::same(4.0),
                                                        Stroke::new(1.0_f32, if del_hov { Color32::from_rgb(248, 113, 113) } else { Color32::from_rgb(76, 36, 42) }),
                                                    );
                                                    Self::paint_trash_icon(ui.painter(), del_rect.center(), Color32::from_rgb(248, 113, 113));
                                                    if del_resp.on_hover_text("Remove rule").clicked() {
                                                        to_remove = Some(idx);
                                                    }

                                                    // Test button (vector play)
                                                    let (play_rect, play_resp) = ui.allocate_exact_size(Vec2::new(26.0, 26.0), egui::Sense::click());
                                                    let play_hov = play_resp.hovered();
                                                    ui.painter().rect_filled(
                                                        play_rect,
                                                        Rounding::same(4.0),
                                                        if play_hov { Color32::from_rgb(26, 38, 56) } else { Color32::from_rgb(20, 28, 40) },
                                                    );
                                                    ui.painter().rect_stroke(
                                                        play_rect,
                                                        Rounding::same(4.0),
                                                        Stroke::new(1.0_f32, if play_hov { accent } else { Color32::from_rgb(42, 54, 74) }),
                                                    );
                                                    Self::paint_play_icon(ui.painter(), play_rect.center(), accent);
                                                    if play_resp.on_hover_text("Test switching to this mode now").clicked() {
                                                        test_rule = Some((rule.mode.clone(), rule.brightness, rule.bluelight));
                                                    }

                                                    let prev_exit = rule.on_exit.clone();
                                                    egui::ComboBox::from_id_source(format!("rule_exit_{rule_id_key}"))
                                                        .selected_text(egui::RichText::new(&rule.on_exit).size(11.8).color(Color32::from_rgb(205, 216, 232)))
                                                        .width(88.0)
                                                        .show_ui(ui, |ui| {
                                                            for &m in crate::app_rules::APP_EXIT_OPTIONS {
                                                                ui.selectable_value(&mut rule.on_exit, m.to_string(), m);
                                                            }
                                                        });
                                                    if rule.on_exit != prev_exit {
                                                        changed = true;
                                                    }
                                                    ui.label(egui::RichText::new("Exit:").size(11.5).color(Color32::from_rgb(142, 156, 178)));

                                                    let prev_mode = rule.mode.clone();
                                                    egui::ComboBox::from_id_source(format!("rule_mode_{rule_id_key}"))
                                                        .selected_text(egui::RichText::new(&rule.mode).size(11.8).color(accent).strong())
                                                        .width(88.0)
                                                        .show_ui(ui, |ui| {
                                                            for &m in crate::app_rules::APP_MODE_OPTIONS {
                                                                ui.selectable_value(&mut rule.mode, m.to_string(), m);
                                                            }
                                                        });
                                                    if rule.mode != prev_mode {
                                                        changed = true;
                                                    }
                                                    ui.label(egui::RichText::new("->").size(11.5).color(Color32::from_rgb(142, 156, 178)));
                                                });
                                            });

                                            // Row 2: Optional Brightness & Blue Light overrides (vector icons)
                                            ui.add_space(5.0);
                                            ui.horizontal(|ui| {
                                                ui.add_space(24.0);
                                                let prev_br = rule.brightness;
                                                let br_txt = match rule.brightness {
                                                    None => "Keep".to_string(),
                                                    Some(v) => format!("{v}%"),
                                                };
                                                let (sr, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), egui::Sense::hover());
                                                Self::paint_sun_icon(ui.painter(), sr.center(), Color32::from_rgb(250, 204, 21));
                                                ui.label(egui::RichText::new("Brightness:").size(11.5).color(Color32::from_rgb(140, 152, 172)));
                                                egui::ComboBox::from_id_source(format!("rule_br_{rule_id_key}"))
                                                    .selected_text(egui::RichText::new(br_txt).size(11.5).color(Color32::from_rgb(210, 222, 240)))
                                                    .width(74.0)
                                                    .show_ui(ui, |ui| {
                                                        ui.selectable_value(&mut rule.brightness, None, "Keep");
                                                        for v in [10, 20, 30, 40, 50, 60, 70, 80, 90, 100] {
                                                            ui.selectable_value(&mut rule.brightness, Some(v), format!("{v}%"));
                                                        }
                                                    });
                                                if rule.brightness != prev_br {
                                                    changed = true;
                                                }

                                                ui.add_space(12.0);
                                                let prev_bl = rule.bluelight;
                                                let bl_txt = match rule.bluelight {
                                                    None => "Keep",
                                                    Some(0) => "Off",
                                                    Some(1) => "Lv 1",
                                                    Some(2) => "Lv 2",
                                                    Some(3) => "Lv 3",
                                                    _ => "Lv 4",
                                                };
                                                let (shr, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), egui::Sense::hover());
                                                Self::paint_shield_icon(ui.painter(), shr.center(), Color32::from_rgb(96, 165, 250));
                                                ui.label(egui::RichText::new("Blue Light:").size(11.5).color(Color32::from_rgb(140, 152, 172)));
                                                egui::ComboBox::from_id_source(format!("rule_bl_{rule_id_key}"))
                                                    .selected_text(egui::RichText::new(bl_txt).size(11.5).color(Color32::from_rgb(210, 222, 240)))
                                                    .width(74.0)
                                                    .show_ui(ui, |ui| {
                                                        ui.selectable_value(&mut rule.bluelight, None, "Keep");
                                                        ui.selectable_value(&mut rule.bluelight, Some(0), "Off");
                                                        ui.selectable_value(&mut rule.bluelight, Some(1), "Lv 1");
                                                        ui.selectable_value(&mut rule.bluelight, Some(2), "Lv 2");
                                                        ui.selectable_value(&mut rule.bluelight, Some(3), "Lv 3");
                                                        ui.selectable_value(&mut rule.bluelight, Some(4), "Lv 4");
                                                    });
                                                if rule.bluelight != prev_bl {
                                                    changed = true;
                                                }
                                            });
                                        });
                                    ui.add_space(6.0);
                                }

                                if let Some(idx) = to_remove {
                                    let removed = self.app_rules_config.rules.remove(idx);
                                    self.show_toast(format!("Removed rule for {}", removed.exe_name));
                                    changed = true;
                                }

                                if let Some((m, br, bl)) = test_rule {
                                    let cmd = crate::app_rules::mode_to_preset_cmd(&m);
                                    self.selected_preset = m.clone();
                                    self.last_user_preset_edit = Instant::now();
                                    self.last_b_change = None;
                                    self.last_c_change = None;
                                    self.is_hdr_active = cmd == "hdr";
                                    if self.unified_hdr_bridge {
                                        self.send_cmd(&["preset", cmd, "--unified"]);
                                    } else {
                                        self.send_cmd(&["preset", cmd]);
                                    }
                                    if let Some(b) = br {
                                        self.brightness = b;
                                        self.last_user_b_edit = Instant::now();
                                        if self.is_hdr_active {
                                            self.send_cmd(&["sdr", &b.to_string()]);
                                        } else {
                                            self.send_cmd(&["brightness", &b.to_string()]);
                                        }
                                    }
                                    if let Some(l) = bl {
                                        self.blue_light = l;
                                        self.last_user_misc_edit = Instant::now();
                                        self.send_cmd(&["bluelight", &l.to_string()]);
                                    }
                                    self.save_settings();
                                    self.show_toast(format!("Tested rule: {m}"));
                                }
                            }
                        });

                    // Inline status toast inside popup viewport so user gets direct feedback here
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let maybe_msg = self
                            .toast_message
                            .as_ref()
                            .filter(|(_, t)| t.elapsed().as_secs_f32() < 3.0)
                            .map(|(m, _)| m.as_str());
                        if let Some(msg) = maybe_msg {
                            let (dr, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), egui::Sense::hover());
                            ui.painter().circle_filled(dr.center(), 3.0, accent);
                            ui.label(egui::RichText::new(msg).size(11.3).color(accent));
                        } else {
                            let cfg_path = crate::app_rules::AppRulesConfig::config_path();
                            ui.label(
                                egui::RichText::new(format!("Config: {}", cfg_path.display()))
                                    .size(10.5)
                                    .color(Color32::from_rgb(92, 104, 126)),
                            );
                        }
                    });
                });

            if changed {
                if let Err(e) = self.app_rules_config.save() {
                    self.show_toast(format!("Save error: {e}"));
                }
            }
        });
    }

    fn render_update_modal(&mut self, ctx: &egui::Context, accent: Color32) {
        let cur_ver = env!("CARGO_PKG_VERSION");
        let state_snapshot = self.update_state.clone();
        let mut action_install: Option<(String, String, Option<String>)> = None;
        let mut action_open_url: Option<String> = None;
        let mut action_recheck = false;
        let mut action_restart: Option<PathBuf> = None;
        let mut action_close = false;

        // Dim backdrop
        let screen_rect = ctx.screen_rect();
        egui::Area::new(egui::Id::new("update_modal_backdrop"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen_rect.min)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(screen_rect.size(), egui::Sense::click());
                ui.painter().rect_filled(rect, Rounding::ZERO, Color32::from_rgba_unmultiplied(6, 8, 12, 200));
            });

        egui::Area::new(egui::Id::new("update_modal_card"))
            .order(egui::Order::Tooltip)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(Color32::from_rgb(16, 20, 28))
                    .stroke(Stroke::new(1.2_f32, Color32::from_rgb(48, 58, 78)))
                    .rounding(Rounding::same(10.0))
                    .inner_margin(Margin::same(18.0))
                    .show(ui, |ui| {
                        ui.set_width(380.0);
                        match &state_snapshot {
                            UpdateCheckState::Available { version, url, asset_url, notes } => {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new("⬆ Update Available").strong().size(14.0).color(Color32::from_rgb(52, 211, 153)));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.small_button("✕").clicked() {
                                            action_close = true;
                                        }
                                    });
                                });
                                ui.add_space(6.0);
                                ui.label(
                                    egui::RichText::new(format!("A new version of Acer Display Center is ready to install.\nCurrent: v{cur_ver}  →  Latest: {version}"))
                                        .size(11.5)
                                        .color(Color32::from_rgb(210, 220, 235)),
                                );
                                if !notes.is_empty() {
                                    ui.add_space(8.0);
                                    egui::Frame::none()
                                        .fill(Color32::from_rgb(11, 14, 20))
                                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(32, 38, 52)))
                                        .rounding(Rounding::same(6.0))
                                        .inner_margin(Margin::same(8.0))
                                        .show(ui, |ui| {
                                            egui::ScrollArea::vertical().max_height(130.0).show(ui, |ui| {
                                                ui.label(
                                                    egui::RichText::new(notes)
                                                        .size(10.2)
                                                        .color(Color32::from_rgb(175, 188, 208)),
                                                );
                                            });
                                        });
                                }
                                ui.add_space(12.0);
                                ui.horizontal(|ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(egui::RichText::new("⬇ Install Update").strong().size(11.5).color(Color32::WHITE))
                                                .fill(Color32::from_rgb(16, 145, 98))
                                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(52, 211, 153)))
                                                .rounding(Rounding::same(5.0))
                                                .min_size(Vec2::new(124.0, 28.0)),
                                        )
                                        .clicked()
                                    {
                                        action_install = Some((version.clone(), url.clone(), asset_url.clone()));
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(egui::RichText::new("Release Page").size(11.0).color(accent))
                                                .fill(Color32::from_rgb(20, 26, 38))
                                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(44, 54, 74)))
                                                .rounding(Rounding::same(5.0))
                                                .min_size(Vec2::new(88.0, 28.0)),
                                        )
                                        .clicked()
                                    {
                                        action_open_url = Some(url.clone());
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(egui::RichText::new("Recheck").size(11.0).color(Color32::from_rgb(180, 192, 210)))
                                                .fill(Color32::from_rgb(24, 28, 38))
                                                .rounding(Rounding::same(5.0))
                                                .min_size(Vec2::new(66.0, 28.0)),
                                        )
                                        .clicked()
                                    {
                                        action_recheck = true;
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(egui::RichText::new("Later").size(11.0).color(Color32::from_rgb(148, 163, 184)))
                                                .fill(Color32::from_rgb(24, 28, 38))
                                                .rounding(Rounding::same(5.0))
                                                .min_size(Vec2::new(54.0, 28.0)),
                                        )
                                        .clicked()
                                    {
                                        action_close = true;
                                    }
                                });
                            }
                            UpdateCheckState::Installing { version, status, .. } => {
                                ctx.request_repaint_after(Duration::from_millis(50));
                                ui.label(egui::RichText::new(format!("Installing {version}...")).strong().size(14.0).color(accent));
                                ui.add_space(10.0);
                                ui.horizontal(|ui| {
                                    let (r, _) = ui.allocate_exact_size(Vec2::new(18.0, 18.0), egui::Sense::hover());
                                    let angle = (ui.input(|i| i.time) * 8.0) as f32;
                                    ui.painter().circle_stroke(r.center(), 7.0, Stroke::new(1.5, Color32::from_rgb(40, 50, 70)));
                                    let p = r.center() + Vec2::new(angle.cos() * 7.0, angle.sin() * 7.0);
                                    ui.painter().circle_filled(p, 2.5, Color32::from_rgb(52, 211, 153));
                                    ui.label(egui::RichText::new(status).size(11.5).color(Color32::from_rgb(210, 220, 235)));
                                });
                                ui.add_space(6.0);
                                ui.label(egui::RichText::new("Please keep this window open until installation finishes.").size(10.0).color(Color32::from_rgb(148, 163, 184)));
                            }
                            UpdateCheckState::Installed { version, installed_path } => {
                                ui.label(egui::RichText::new(format!("✓ {version} Installed!")).strong().size(14.0).color(Color32::from_rgb(74, 222, 128)));
                                ui.add_space(6.0);
                                ui.label(
                                    egui::RichText::new(format!("Updated binary written to:\n{}\n\nRestart now to launch the new version.", installed_path.display()))
                                        .size(11.0)
                                        .color(Color32::from_rgb(210, 220, 235)),
                                );
                                ui.add_space(12.0);
                                ui.horizontal(|ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(egui::RichText::new("Restart Now").strong().size(11.5).color(Color32::WHITE))
                                                .fill(Color32::from_rgb(16, 145, 98))
                                                .rounding(Rounding::same(5.0))
                                                .min_size(Vec2::new(110.0, 28.0)),
                                        )
                                        .clicked()
                                    {
                                        action_restart = Some(installed_path.clone());
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(egui::RichText::new("Later").size(11.0).color(Color32::from_rgb(180, 192, 210)))
                                                .fill(Color32::from_rgb(24, 28, 38))
                                                .rounding(Rounding::same(5.0))
                                                .min_size(Vec2::new(72.0, 28.0)),
                                        )
                                        .clicked()
                                    {
                                        action_close = true;
                                    }
                                });
                            }
                            UpdateCheckState::Error { message, version, url, asset_url } => {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new("Update Failed").strong().size(14.0).color(Color32::from_rgb(248, 113, 113)));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.small_button("✕").clicked() {
                                            action_close = true;
                                        }
                                    });
                                });
                                ui.add_space(6.0);
                                ui.label(egui::RichText::new(message).size(11.0).color(Color32::from_rgb(225, 200, 200)));
                                ui.add_space(12.0);
                                ui.horizontal(|ui| {
                                    if let Some(ver) = version {
                                        if ui
                                            .add(
                                                egui::Button::new(egui::RichText::new("Retry Install").strong().size(11.0).color(Color32::WHITE))
                                                    .fill(accent)
                                                    .rounding(Rounding::same(5.0))
                                                    .min_size(Vec2::new(100.0, 28.0)),
                                            )
                                            .clicked()
                                        {
                                            action_install = Some((
                                                ver.clone(),
                                                url.clone().unwrap_or_else(|| REPO_RELEASES_PAGE.to_string()),
                                                asset_url.clone(),
                                            ));
                                        }
                                    } else if ui
                                        .add(
                                            egui::Button::new(egui::RichText::new("Check Again").strong().size(11.0).color(Color32::WHITE))
                                                .fill(accent)
                                                .rounding(Rounding::same(5.0))
                                                .min_size(Vec2::new(96.0, 28.0)),
                                        )
                                        .clicked()
                                    {
                                        action_recheck = true;
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(egui::RichText::new("Open Release Page").size(11.0).color(accent))
                                                .fill(Color32::from_rgb(20, 26, 38))
                                                .rounding(Rounding::same(5.0))
                                                .min_size(Vec2::new(124.0, 28.0)),
                                        )
                                        .clicked()
                                    {
                                        action_open_url = Some(url.clone().unwrap_or_else(|| REPO_RELEASES_PAGE.to_string()));
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(egui::RichText::new("Close").size(11.0).color(Color32::from_rgb(180, 192, 210)))
                                                .fill(Color32::from_rgb(24, 28, 38))
                                                .rounding(Rounding::same(5.0))
                                                .min_size(Vec2::new(60.0, 28.0)),
                                        )
                                        .clicked()
                                    {
                                        action_close = true;
                                    }
                                });
                            }
                            _ => {
                                action_close = true;
                            }
                        }
                    });
            });

        if let Some((ver, url, asset_url)) = action_install {
            self.start_update_install(ver, url, asset_url);
        } else if let Some(url) = action_open_url {
            open_release_url(&url);
        } else if action_recheck {
            self.show_update_modal = false;
            self.start_update_check();
        } else if let Some(path) = action_restart {
            restart_into_updated(&path);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if action_close {
            self.show_update_modal = false;
        }
    }

    fn render_hotkeys_popup(&mut self, ctx: &egui::Context, accent: Color32) {
        let popup_w = 640.0;
        let popup_h = 620.0;

        let mut builder = egui::ViewportBuilder::default()
            .with_inner_size([popup_w, popup_h])
            .with_min_inner_size([560.0, 440.0])
            .with_title("Hotkeys Customizer — Acer Display Center")
            .with_decorations(false)
            .with_resizable(true)
            .with_always_on_top()
            .with_active(true);

        #[cfg(windows)]
        if let Some(pos) = get_center_popup_pos(popup_w, popup_h) {
            builder = builder.with_position(pos);
        }

        let viewport_id = egui::ViewportId::from_hash_of("acer_hotkeys_popup");
        ctx.show_viewport_immediate(viewport_id, builder, |vctx, _class| {
            if vctx.input(|i| i.viewport().close_requested() || i.key_pressed(egui::Key::Escape)) {
                self.editing_hotkeys = false;
                return;
            }

            vctx.style_mut(|style| {
                style.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(13.0));
                style.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(12.5));
                style.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(11.5));
            });

            egui::CentralPanel::default()
                .frame(
                    egui::Frame::none()
                        .fill(self.theme.canvas_bg())
                        .stroke(Stroke::new(1.0_f32, self.theme.surface_border()))
                        .rounding(Rounding::same(10.0))
                        .inner_margin(Margin::symmetric(14.0, 12.0)),
                )
                .show(vctx, |ui| {
                    if Self::render_popup_title_bar(vctx, ui, "HOTKEYS CUSTOMIZER", accent) {
                        self.editing_hotkeys = false;
                        return;
                    }
                    self.render_hotkey_editor(ui, accent);
                });
        });
    }
}

#[cfg(windows)]
fn get_tray_popup_pos(width: f32, height: f32) -> Option<Pos2> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETWORKAREA, GetDesktopWindow,
    };
    use windows_sys::Win32::Graphics::Gdi::{GetDC, ReleaseDC, GetDeviceCaps, LOGPIXELSX};

    unsafe {
        let mut work_area: RECT = std::mem::zeroed();
        let success = SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            &mut work_area as *mut _ as *mut _,
            0,
        );

        if success != 0 {
            let desktop = GetDesktopWindow();
            let hdc = GetDC(desktop);
            let dpi_x = if hdc != 0 as _ {
                let d = GetDeviceCaps(hdc, LOGPIXELSX as i32);
                ReleaseDC(desktop, hdc);
                d as f32
            } else {
                96.0
            };
            let scale = (dpi_x / 96.0).max(1.0);

            // Convert physical work area to egui logical points (flush with bottom-right)
            let logical_right = (work_area.right as f32) / scale;
            let logical_bottom = (work_area.bottom as f32) / scale;

            let x = (logical_right - width).max(0.0);
            let y = (logical_bottom - height).max(0.0);
            Some(Pos2::new(x, y))
        } else {
            None
        }
    }
}

#[cfg(target_os = "linux")]
fn get_tray_popup_pos(width: f32, _height: f32) -> Option<Pos2> {
    // 1. Try querying _NET_WORKAREA via xprop (accurately detects top panel height and dock)
    if let Ok(output) = std::process::Command::new("xprop")
        .args(&["-root", "_NET_WORKAREA"])
        .output()
    {
        if output.status.success() {
            let s = String::from_utf8_lossy(&output.stdout);
            if let Some(vals_str) = s.split('=').nth(1) {
                let nums: Vec<f32> = vals_str
                    .split(',')
                    .filter_map(|p| p.trim().parse::<f32>().ok())
                    .collect();
                if nums.len() >= 4 {
                    let work_x = nums[0];
                    let work_y = nums[1];
                    let work_w = nums[2];
                    let x = (work_x + work_w - width - 12.0).max(0.0);
                    let y = (work_y + 6.0).max(0.0);
                    return Some(Pos2::new(x, y));
                }
            }
        }
    }

    // 2. Try querying screen size via xrandr
    if let Ok(output) = std::process::Command::new("xrandr")
        .arg("--current")
        .output()
    {
        if output.status.success() {
            let s = String::from_utf8_lossy(&output.stdout);
            for line in s.lines() {
                if line.contains("Screen 0:") && line.contains("current") {
                    let parts: Vec<&str> = line.split("current").collect();
                    if let Some(res) = parts.get(1) {
                        let dims: Vec<f32> = res
                            .split(',')
                            .next()
                            .unwrap_or("")
                            .split('x')
                            .filter_map(|d| d.trim().parse::<f32>().ok())
                            .collect();
                        if dims.len() >= 2 {
                            let screen_w = dims[0];
                            let x = (screen_w - width - 16.0).max(0.0);
                            let y = 38.0; // below top bar
                            return Some(Pos2::new(x, y));
                        }
                    }
                }
            }
        }
    }

    // Default top-right fallback
    Some(Pos2::new(1920.0 - width - 16.0, 38.0))
}

pub fn run_gui() -> Result<(), String> {
    #[cfg(windows)]
    unsafe {
        // Best-effort cleanup of previous auto-update backup
        if let Ok(exe) = std::env::current_exe() {
            if let Some(name) = exe.file_name().and_then(|n| n.to_str()) {
                let old = exe.with_file_name(format!("{name}.old"));
                let _ = std::fs::remove_file(old);
            }
        }
        windows_sys::Win32::System::Console::FreeConsole();

        use std::os::windows::ffi::OsStrExt;
        let title: Vec<u16> = std::ffi::OsStr::new("Acer Display Center")
            .encode_wide()
            .chain(Some(0))
            .collect();
        let existing = windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW(std::ptr::null(), title.as_ptr());
        if existing != 0 as _ {
            windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(existing, 9 /* SW_RESTORE */);
            windows_sys::Win32::UI::WindowsAndMessaging::SetForegroundWindow(existing);
            return Ok(());
        }
    }

    #[cfg(target_os = "linux")]
    {
        // Force XWayland/X11 backend on Wayland so top-right tray popup positioning works
        std::env::remove_var("WAYLAND_DISPLAY");
    }

    let width = 480.0;
    let height = 700.0;

    let mut builder = egui::ViewportBuilder::default()
        .with_inner_size([width, height])
        .with_min_inner_size([width, height])
        .with_max_inner_size([width, height])
        .with_title("Acer Display Center")
        .with_decorations(false)
        .with_resizable(false)
        .with_always_on_top()
        .with_active(true);

    if let Ok(img) = image::load_from_memory(include_bytes!("../assets/acer_display_center.png")) {
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        builder = builder.with_icon(egui::IconData {
            rgba: rgba.into_raw(),
            width: w,
            height: h,
        });
    }

    #[cfg(any(windows, target_os = "linux"))]
    if let Some(pos) = get_tray_popup_pos(width, height) {
        builder = builder.with_position(pos);
    }

    let native_options = eframe::NativeOptions {
        viewport: builder,
        ..Default::default()
    };

    eframe::run_native(
        "Acer Display Center",
        native_options,
        Box::new(|cc| Ok(Box::new(AcerQuickSettingsApp::new(cc)))),
    )
    .map_err(|e| format!("GUI launch failed: {e}"))
}

pub struct AcerReportApp {
    pub title: String,
    pub content: String,
    pub copied: bool,
    pub copied_at: Option<Instant>,
    pub last_frame_instant: Instant,
}

impl AcerReportApp {
    pub fn new(title: String, content: String) -> Self {
        Self {
            title,
            content,
            copied: false,
            copied_at: None,
            last_frame_instant: Instant::now(),
        }
    }
}

impl eframe::App for AcerReportApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Non-blocking 15 FPS refresh cap (no UI thread sleep)
        ctx.request_repaint_after(Duration::from_millis(66));
        self.last_frame_instant = Instant::now();

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        let accent = Color32::from_rgb(6, 182, 212); // Cyan accent

        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(11, 13, 18);
        visuals.window_fill = Color32::from_rgb(11, 13, 18);
        ctx.set_visuals(visuals);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(Color32::from_rgb(11, 13, 18))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(32, 36, 48)))
                    .rounding(Rounding::same(10.0))
                    .inner_margin(Margin::symmetric(14.0, 12.0)),
            )
            .show(ctx, |ui| {
                if AcerQuickSettingsApp::render_popup_title_bar(ctx, ui, &self.title.to_uppercase(), accent) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }

                // Top Action Bar
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(&self.title)
                            .strong()
                            .size(12.5)
                            .color(Color32::WHITE),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {

                        let copy_label = if self.copied { "✔ Copied!" } else { "📋 Copy" };
                        let copy_color = if self.copied { Color32::from_rgb(16, 185, 129) } else { Color32::WHITE };
                        let copy_btn = ui.add(
                            egui::Button::new(egui::RichText::new(copy_label).size(10.5).color(copy_color).strong())
                                .fill(if self.copied { Color32::from_rgb(20, 48, 38) } else { accent })
                                .rounding(Rounding::same(4.0))
                                .min_size(Vec2::new(75.0, 24.0)),
                        );

                        if copy_btn.clicked() {
                            ui.output_mut(|o| o.copied_text = self.content.clone());
                            self.copied = true;
                            self.copied_at = Some(Instant::now());
                        }
                    });
                });

                if let Some(t) = self.copied_at {
                    if t.elapsed() > Duration::from_millis(2000) {
                        self.copied = false;
                        self.copied_at = None;
                    }
                }

                ui.add_space(8.0);

                // Code / Content Scrollable Area
                egui::Frame::none()
                    .fill(Color32::from_rgb(16, 19, 26))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(28, 34, 46)))
                    .rounding(Rounding::same(6.0))
                    .inner_margin(Margin::same(12.0))
                    .show(ui, |ui| {
                        egui::ScrollArea::both()
                            .max_height(ui.available_height() - 4.0)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(&self.content)
                                        .monospace()
                                        .size(11.5)
                                        .color(Color32::from_rgb(226, 232, 240)),
                                );
                            });
                    });
            });
    }
}

#[cfg(windows)]
fn get_center_popup_pos(width: f32, height: f32) -> Option<Pos2> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETWORKAREA, GetDesktopWindow,
    };
    use windows_sys::Win32::Graphics::Gdi::{GetDC, ReleaseDC, GetDeviceCaps, LOGPIXELSX};

    unsafe {
        let mut work_area: RECT = std::mem::zeroed();
        let success = SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            &mut work_area as *mut _ as *mut _,
            0,
        );

        if success != 0 {
            let desktop = GetDesktopWindow();
            let hdc = GetDC(desktop);
            let dpi_x = if hdc != 0 as _ {
                let d = GetDeviceCaps(hdc, LOGPIXELSX as i32);
                ReleaseDC(desktop, hdc);
                d as f32
            } else {
                96.0
            };
            let scale = (dpi_x / 96.0).max(1.0);

            let logical_width = ((work_area.right - work_area.left) as f32) / scale;
            let logical_height = ((work_area.bottom - work_area.top) as f32) / scale;

            let x = (logical_width - width) / 2.0;
            let y = (logical_height - height) / 2.0;
            Some(Pos2::new(x.max(0.0), y.max(0.0)))
        } else {
            None
        }
    }
}

pub fn run_report_gui(title: String, content: String) -> Result<(), String> {
    let width = 580.0;
    let height = 480.0;

    let mut builder = egui::ViewportBuilder::default()
        .with_inner_size([width, height])
        .with_min_inner_size([400.0, 300.0])
        .with_title(&title)
        .with_decorations(false)
        .with_resizable(true)
        .with_always_on_top()
        .with_active(true);

    #[cfg(windows)]
    if let Some(pos) = get_center_popup_pos(width, height) {
        builder = builder.with_position(pos);
    }

    let native_options = eframe::NativeOptions {
        viewport: builder,
        ..Default::default()
    };

    let title_clone = title.clone();
    eframe::run_native(
        &title_clone,
        native_options,
        Box::new(move |_cc| Ok(Box::new(AcerReportApp::new(title, content)))),
    )
    .map_err(|e| format!("Report GUI launch failed: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_parsing_handles_valid_invalid_and_prerelease() {
        assert_eq!(parse_semver("v1.4.2"), Some((1, 4, 2)));
        assert_eq!(parse_semver("1.4"), Some((1, 4, 0)));
        assert_eq!(parse_semver("V2.0.1+build.7"), Some((2, 0, 1)));
        assert_eq!(parse_semver("1.5.0-rc.1"), None);
        assert_eq!(parse_semver("nightly"), None);
        assert_eq!(parse_semver(""), None);
    }

    #[test]
    fn release_and_download_url_validation_blocks_injection_and_wrong_hosts() {
        assert!(is_valid_release_url(
            "https://github.com/sidhantjohnaind/acer-display-center/releases/tag/v1.4.2"
        ));
        assert!(!is_valid_release_url(
            "https://github.com/sidhantjohnaind/acer-display-center/releases/tag/v1.4.2&calc.exe"
        ));
        assert!(!is_valid_release_url("file:///etc/passwd"));
        assert!(!is_valid_release_url("https://evil.example/releases/tag/v9.9.9"));

        assert!(is_valid_download_url(
            "https://github.com/sidhantjohnaind/acer-display-center/releases/download/v1.4.2/amctl-x86_64-unknown-linux-gnu"
        ));
        assert!(!is_valid_download_url(
            "http://github.com/sidhantjohnaind/acer-display-center/releases/download/v1.4.2/amctl-x86_64-unknown-linux-gnu"
        ));
        assert!(!is_valid_download_url(
            "https://evil.example/amctl-x86_64-unknown-linux-gnu"
        ));
    }
}
