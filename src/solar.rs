use std::time::{SystemTime, UNIX_EPOCH};

pub struct SolarSchedule {
    pub lat: f64,
    pub lon: f64,
    pub day_brightness: u32,
    pub night_brightness: u32,
    pub day_bluelight: u32,
    pub night_bluelight: u32,
    pub day_colortemp: Option<u32>,
    pub night_colortemp: Option<u32>,
}

impl SolarSchedule {
    pub fn new(
        lat: f64,
        lon: f64,
        day_b: u32,
        night_b: u32,
        day_bl: u32,
        night_bl: u32,
        day_ct: Option<u32>,
        night_ct: Option<u32>,
    ) -> Self {
        let lat = if lat.is_finite() { lat.clamp(-90.0, 90.0) } else { 0.0 };
        let lon = if lon.is_finite() { lon.clamp(-180.0, 180.0) } else { 0.0 };
        Self {
            lat,
            lon,
            day_brightness: day_b,
            night_brightness: night_b,
            day_bluelight: day_bl,
            night_bluelight: night_bl,
            day_colortemp: day_ct,
            night_colortemp: night_ct,
        }
    }

    pub fn is_daytime(&self) -> bool {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let days_since_epoch = (now / 86400) as f64;
        // Approximate day of year (1..=365) using mean tropical year
        let day_of_year = (days_since_epoch % 365.2422) + 1.0;

        let hour_utc = ((now % 86400) as f64) / 3600.0;
        let local_solar_hour = (hour_utc + (self.lon / 15.0)).rem_euclid(24.0);

        // Solar declination (radians) and hour angle at civil horizon (-0.833 deg)
        let decl = (23.44_f64.to_radians())
            * ((2.0 * std::f64::consts::PI / 365.0) * (day_of_year - 81.0)).sin();
        let lat_rad = self.lat.to_radians();
        let zenith = 90.833_f64.to_radians();
        let denom = (lat_rad.cos() * decl.cos()).abs().max(1e-9);
        let cos_ha = (zenith.cos() - lat_rad.sin() * decl.sin()) / (lat_rad.cos() * decl.cos()).copysign(denom);

        if cos_ha <= -1.0 {
            return true; // Polar day
        }
        if cos_ha >= 1.0 {
            return false; // Polar night
        }

        let half_day_hours = cos_ha.acos().to_degrees() / 15.0;
        let sunrise = 12.0 - half_day_hours;
        let sunset = 12.0 + half_day_hours;
        (sunrise..sunset).contains(&local_solar_hour)
    }

    pub fn calculate_targets(&self) -> (u32, u32, Option<u32>) {
        if self.is_daytime() {
            (self.day_brightness, self.day_bluelight, self.day_colortemp)
        } else {
            (self.night_brightness, self.night_bluelight, self.night_colortemp)
        }
    }
}
