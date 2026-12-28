use crate::monitor::{self, Monitor};
use std::thread::sleep;
use std::time::Duration;

fn write_banked(mon: &mut Monitor, sel_code: u8, sel_val: u32, data_code: u8, data_val: u32) -> Result<(), String> {
    monitor::with_bank_lock(|| {
        mon.set_vcp(sel_code, sel_val)?;
        sleep(Duration::from_millis(35));
        mon.set_vcp(data_code, data_val)
    })
}

fn read_banked(mon: &mut Monitor, sel_code: u8, sel_val: u32, data_code: u8, delay_ms: u64) -> Result<(u32, u32), String> {
    monitor::with_bank_lock(|| {
        mon.set_vcp(sel_code, sel_val)?;
        sleep(Duration::from_millis(delay_ms));
        mon.get_vcp(data_code)
    })
}

pub fn power_mode(mon: &mut Monitor, on: bool) -> Result<(), String> {
    mon.set_vcp(0xD6, if on { 1 } else { 5 })
}

pub fn factory_reset(mon: &mut Monitor) -> Result<(), String> {
    mon.set_vcp(0x04, 1)
}

pub fn key_lock(mon: &mut Monitor, on: bool) -> Result<(), String> {
    write_banked(mon, 0xE0, 0x00, 0xE1, if on { 1 } else { 0 })
}

pub fn power_key(mon: &mut Monitor, on: bool) -> Result<(), String> {
    write_banked(mon, 0xE0, 0x01, 0xE1, if on { 1 } else { 0 })
}

pub fn power_indicator(mon: &mut Monitor, on: bool) -> Result<(), String> {
    write_banked(mon, 0xE0, 0x02, 0xE1, if on { 1 } else { 0 })
}

pub fn overdrive(mon: &mut Monitor, value: u32) -> Result<(), String> {
    write_banked(mon, 0xE0, 0x04, 0xE1, value)
}

pub fn aim_type(mon: &mut Monitor, value: u32) -> Result<(), String> {
    write_banked(mon, 0xE0, 0x06, 0xE1, value)
}

pub fn refresh_rate_num(mon: &mut Monitor, on: bool) -> Result<(), String> {
    write_banked(mon, 0xE0, 0x05, 0xE1, if on { 1 } else { 0 })
}

pub fn blue_light(mon: &mut Monitor, value: u32) -> Result<(), String> {
    write_banked(mon, 0xE7, 0x00, 0xE8, value)
}

pub fn gamma(mon: &mut Monitor, value: u32) -> Result<(), String> {
    write_banked(mon, 0xE7, 0x01, 0xE8, value)
}

pub fn color_temp(mon: &mut Monitor, value: u32) -> Result<(), String> {
    write_banked(mon, 0xE7, 0x02, 0xE8, value)
}

pub fn display_mode(mon: &mut Monitor, value: u32) -> Result<(), String> {
    mon.set_vcp(0xE2, value)
}

pub fn color_space(mon: &mut Monitor, calibration_index: u32, space_index: u32) -> Result<(), String> {
    write_banked(mon, 0xE9, calibration_index, 0xEA, space_index)
}

pub fn raw_bank(mon: &mut Monitor, bank: u8, selector: u32, value: u32) -> Result<(), String> {
    match bank {
        0xE0 => write_banked(mon, 0xE0, selector, 0xE1, value),
        0xE7 => write_banked(mon, 0xE7, selector, 0xE8, value),
        0xE9 => write_banked(mon, 0xE9, selector, 0xEA, value),
        _ => Err(format!("Unsupported bank 0x{bank:02X}; use e0, e7, or e9")),
    }
}

pub fn black_boost(mon: &mut Monitor, value: u32) -> Result<(), String> {
    mon.set_vcp(0xE5, value)
}

pub fn get_raw_bank(mon: &mut Monitor, bank: u8, selector: u32) -> Result<(u32, u32), String> {
    match bank {
        0xE0 => read_banked(mon, 0xE0, selector, 0xE1, 40),
        0xE7 => read_banked(mon, 0xE7, selector, 0xE8, 50),
        0xE9 => read_banked(mon, 0xE9, selector, 0xEA, 40),
        _ => Err(format!("Unsupported bank 0x{bank:02X}; use e0, e7, or e9")),
    }
}

pub fn contrast(mon: &mut Monitor, value: u32) -> Result<(), String> {
    mon.set_vcp(0x12, value)
}

pub fn volume(mon: &mut Monitor, value: u32) -> Result<(), String> {
    mon.set_vcp(0x62, value)
}

pub fn mute(mon: &mut Monitor, on: bool) -> Result<(), String> {
    mon.set_vcp(0x8D, if on { 1 } else { 2 })
}

pub fn input(mon: &mut Monitor, value: u32) -> Result<(), String> {
    mon.set_vcp(0x60, value)
}

pub fn brightness(mon: &mut Monitor, value: u32) -> Result<(), String> {
    mon.set_vcp(0x10, value)
}

pub fn get_key_lock(mon: &mut Monitor) -> Result<(u32, u32), String> {
    get_raw_bank(mon, 0xE0, 0x00)
}

pub fn get_power_key(mon: &mut Monitor) -> Result<(u32, u32), String> {
    get_raw_bank(mon, 0xE0, 0x01)
}

pub fn get_power_indicator(mon: &mut Monitor) -> Result<(u32, u32), String> {
    get_raw_bank(mon, 0xE0, 0x02)
}

pub fn get_overdrive(mon: &mut Monitor) -> Result<(u32, u32), String> {
    get_raw_bank(mon, 0xE0, 0x04)
}

pub fn get_refresh_rate_num(mon: &mut Monitor) -> Result<(u32, u32), String> {
    get_raw_bank(mon, 0xE0, 0x05)
}

pub fn get_aim_type(mon: &mut Monitor) -> Result<(u32, u32), String> {
    get_raw_bank(mon, 0xE0, 0x06)
}

pub fn get_blue_light(mon: &mut Monitor) -> Result<(u32, u32), String> {
    get_raw_bank(mon, 0xE7, 0x00)
}

pub fn get_gamma(mon: &mut Monitor) -> Result<(u32, u32), String> {
    get_raw_bank(mon, 0xE7, 0x01)
}

pub fn get_color_temp(mon: &mut Monitor) -> Result<(u32, u32), String> {
    get_raw_bank(mon, 0xE7, 0x02)
}

pub fn get_black_boost(mon: &mut Monitor) -> Result<(u32, u32), String> {
    mon.get_vcp(0xE5)
}

pub fn get_color_space(mon: &mut Monitor) -> Result<(u32, u32), String> {
    get_raw_bank(mon, 0xE9, 0x00)
}

pub fn red_gain(mon: &mut Monitor, value: u32) -> Result<(), String> {
    mon.set_vcp(0x16, value)
}

pub fn green_gain(mon: &mut Monitor, value: u32) -> Result<(), String> {
    mon.set_vcp(0x18, value)
}

pub fn blue_gain(mon: &mut Monitor, value: u32) -> Result<(), String> {
    mon.set_vcp(0x1A, value)
}

pub fn get_rgb_gain(mon: &mut Monitor) -> Result<(u32, u32, u32), String> {
    let (r, _) = mon.get_vcp(0x16)?;
    let (g, _) = mon.get_vcp(0x18)?;
    let (b, _) = mon.get_vcp(0x1A)?;
    Ok((r, g, b))
}

pub fn set_rgb_gain(mon: &mut Monitor, r: u32, g: u32, b: u32) -> Result<(), String> {
    mon.set_vcp(0x16, r)?;
    mon.set_vcp(0x18, g)?;
    mon.set_vcp(0x1A, b)?;
    Ok(())
}

pub fn red_bias(mon: &mut Monitor, value: u32) -> Result<(), String> {
    mon.set_vcp(0x6C, value)
}

pub fn green_bias(mon: &mut Monitor, value: u32) -> Result<(), String> {
    mon.set_vcp(0x6E, value)
}

pub fn blue_bias(mon: &mut Monitor, value: u32) -> Result<(), String> {
    mon.set_vcp(0x70, value)
}

pub fn fade_vcp(mon: &mut Monitor, code: u8, start_val: u32, end_val: u32, duration_ms: u64) -> Result<(), String> {
    if duration_ms == 0 {
        return mon.set_vcp(code, end_val);
    }
    let steps = 20u64.min(duration_ms.max(1));
    let step_delay = std::time::Duration::from_millis(duration_ms / steps);

    for i in 0..=steps {
        let start = start_val as f64;
        let end = end_val as f64;
        let t = i as f64 / steps as f64;
        let val = (start + (end - start) * t).round() as u32;

        mon.set_vcp(code, val)?;
        if i < steps && step_delay.as_millis() > 0 {
            std::thread::sleep(step_delay);
        }
    }
    Ok(())
}
