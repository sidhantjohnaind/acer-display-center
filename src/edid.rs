use std::fs;

#[derive(Debug, Default, Clone)]
pub struct EdidInfo {
    pub manufacturer: String,
    pub product_code: u16,
    pub serial_number_u32: u32,
    pub serial_string: String,
    pub model_name: String,
    pub week_of_manufacture: u8,
    pub year_of_manufacture: u16,
    pub edid_version: String,
    pub is_digital: bool,
    pub color_depth_bits: u8,
    pub width_cm: u8,
    pub height_cm: u8,
    pub native_resolution: String,
    pub raw_hex: String,
}

impl EdidInfo {
    pub fn report(&self) -> String {
        let mut out = String::new();
        use std::fmt::Write as _;

        let _ = writeln!(out, "Hardware EDID Information:");
        let _ = writeln!(out, "  Model Name:       {}", if self.model_name.is_empty() { "Unknown" } else { &self.model_name });
        let _ = writeln!(out, "  Manufacturer ID:  {}", self.manufacturer);
        let _ = writeln!(out, "  Product Code:     0x{:04X}", self.product_code);
        let serial_disp = if !self.serial_string.is_empty() { self.serial_string.clone() } else { self.serial_number_u32.to_string() };
        let _ = writeln!(out, "  Serial Number:    {}", serial_disp);
        let mfg_date = if self.week_of_manufacture == 0xFF {
            format!("Model Year {}", self.year_of_manufacture)
        } else {
            format!("Week {}, Year {}", self.week_of_manufacture, self.year_of_manufacture)
        };
        let _ = writeln!(out, "  Manufactured:     {}", mfg_date);
        let _ = writeln!(out, "  EDID Version:     {}", self.edid_version);
        let _ = writeln!(out, "  Signal Type:      {}", if self.is_digital { "Digital" } else { "Analog" });
        if self.color_depth_bits > 0 {
            let _ = writeln!(out, "  Color Depth:      {}-bit per channel", self.color_depth_bits);
        }
        if self.width_cm > 0 && self.height_cm > 0 {
            let diag_inches = (f64::from(self.width_cm).powi(2) + f64::from(self.height_cm).powi(2)).sqrt() / 2.54;
            let _ = writeln!(out, "  Physical Size:    {} cm x {} cm ({:.1}\")", self.width_cm, self.height_cm, diag_inches);
        }
        if !self.native_resolution.is_empty() {
            let _ = writeln!(out, "  Native Timing:    {}", self.native_resolution);
        }

        out
    }

    pub fn parse(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 128 {
            return None;
        }

        // Verify EDID Header: 00 FF FF FF FF FF FF 00
        if bytes[0..8] != [0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00] {
            return None;
        }

        // Verify base 128-byte EDID checksum
        let checksum = bytes[..128].iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
        if checksum != 0 {
            return None;
        }

        let mut info = EdidInfo::default();

        // Manufacturer ID (bytes 8, 9 - 3 compressed 5-bit uppercase letters, 1..=26)
        let m_code = u16::from(bytes[8]) << 8 | u16::from(bytes[9]);
        let decode_letter = |val: u16| -> char {
            let v = (val & 0x1F) as u8;
            if (1..=26).contains(&v) {
                (b'A' + v - 1) as char
            } else {
                '?'
            }
        };
        info.manufacturer = format!(
            "{}{}{}",
            decode_letter(m_code >> 10),
            decode_letter(m_code >> 5),
            decode_letter(m_code)
        );

        // Product Code (bytes 10, 11 - little endian)
        info.product_code = u16::from(bytes[10]) | (u16::from(bytes[11]) << 8);

        // Serial Number (bytes 12..16 - little endian 32-bit uint)
        info.serial_number_u32 = u32::from(bytes[12])
            | (u32::from(bytes[13]) << 8)
            | (u32::from(bytes[14]) << 16)
            | (u32::from(bytes[15]) << 24);

        info.week_of_manufacture = bytes[16];
        info.year_of_manufacture = 1990 + u16::from(bytes[17]);

        let edid_major = bytes[18];
        let edid_minor = bytes[19];
        info.edid_version = format!("{edid_major}.{edid_minor}");

        // Video Input Definition (byte 20)
        let input_byte = bytes[20];
        info.is_digital = (input_byte & 0x80) != 0;
        if info.is_digital && (edid_major > 1 || (edid_major == 1 && edid_minor >= 4)) {
            info.color_depth_bits = match (input_byte >> 4) & 0x07 {
                1 => 6,
                2 => 8,
                3 => 10,
                4 => 12,
                5 => 14,
                6 => 16,
                _ => 0,
            };
        }

        info.width_cm = bytes[21];
        info.height_cm = bytes[22];

        // Read Detailed Timings / Descriptor Blocks (bytes 54..126 in 18-byte chunks)
        for chunk in bytes[54..126].chunks(18) {
            if chunk.len() < 18 {
                continue;
            }

            if chunk[0] == 0x00 && chunk[1] == 0x00 && chunk[2] == 0x00 {
                let tag = chunk[3];
                let raw = &chunk[5..18];
                let end = raw.iter().position(|&b| b == 0x0A || b == 0x00).unwrap_or(raw.len());
                let cleaned: String = raw[..end]
                    .iter()
                    .filter(|&&b| (0x20..0x7F).contains(&b))
                    .map(|&b| b as char)
                    .collect::<String>()
                    .trim()
                    .to_string();

                match tag {
                    0xFC => info.model_name = cleaned,       // Monitor Name
                    0xFF => info.serial_string = cleaned,     // Serial String
                    _ => {}
                }
            } else if info.native_resolution.is_empty() {
                // Parse Detailed Timing Descriptor (Pixel clock in 10kHz units)
                let pixel_clock_khz = (u32::from(chunk[0]) | (u32::from(chunk[1]) << 8)) * 10;
                if pixel_clock_khz > 0 {
                    let hactive = u32::from(chunk[2]) | (u32::from(chunk[4] & 0xF0) << 4);
                    let vactive = u32::from(chunk[5]) | (u32::from(chunk[7] & 0xF0) << 4);
                    let htotal = hactive + (u32::from(chunk[3]) | (u32::from(chunk[4] & 0x0F) << 8));
                    let vtotal = vactive + (u32::from(chunk[6]) | (u32::from(chunk[7] & 0x0F) << 8));

                    if htotal > 0 && vtotal > 0 {
                        let refresh_hz = (pixel_clock_khz as f64 * 1000.0) / (htotal as f64 * vtotal as f64);
                        info.native_resolution = format!("{}x{} @ {:.2} Hz", hactive, vactive, refresh_hz);
                    }
                }
            }
        }

        info.raw_hex = bytes.iter().take(128).map(|b| format!("{b:02X}")).collect::<Vec<_>>().join("");
        Some(info)
    }

    pub fn inspect_connected() -> Option<Self> {
        let entries = fs::read_dir("/sys/class/drm").ok()?;
        for entry in entries.flatten() {
            let path = entry.path();
            let status_file = path.join("status");
            let edid_file = path.join("edid");

            if status_file.exists() && edid_file.exists() {
                if let Ok(status) = fs::read_to_string(&status_file) {
                    if status.trim() == "connected" {
                        if let Ok(bytes) = fs::read(&edid_file) {
                            if let Some(parsed) = Self::parse(&bytes) {
                                return Some(parsed);
                            }
                        }
                    }
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::EdidInfo;

    #[test]
    fn edid_parse_verifies_checksum_and_filters_descriptors() {
        let mut block = [0u8; 128];
        block[0..8].copy_from_slice(&[0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00]);
        // Manufacturer "ACR" -> A=1, C=3, R=18
        let mfg: u16 = (1 << 10) | (3 << 5) | 18;
        block[8] = (mfg >> 8) as u8;
        block[9] = (mfg & 0xFF) as u8;
        block[16] = 0xFF; // model year flag
        block[17] = 34;   // 2024
        block[18] = 1;
        block[19] = 4;
        block[20] = 0xA0; // digital, 8-bit in EDID 1.4
        // Descriptor tag 0xFC with trailing LF and escape junk
        block[54..59].copy_from_slice(&[0x00, 0x00, 0x00, 0xFC, 0x00]);
        block[59..68].copy_from_slice(b"VG271U\n\x1bX");
        // Bad checksum fails
        block[127] = 1;
        assert!(EdidInfo::parse(&block).is_none());
        // Valid checksum succeeds
        let sum = block[..127].iter().fold(0u8, |a, &b| a.wrapping_add(b));
        block[127] = 0u8.wrapping_sub(sum);
        let parsed = EdidInfo::parse(&block).expect("valid EDID should parse");
        assert_eq!(parsed.manufacturer, "ACR");
        assert_eq!(parsed.model_name, "VG271U");
        assert_eq!(parsed.color_depth_bits, 8);
        assert!(parsed.report().contains("Model Year 2024"));
    }
}
