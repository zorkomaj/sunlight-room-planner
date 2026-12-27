//! Sun position, day events and yearly sun samples (NOAA / Meeus low-accuracy formulas).
//!
//! Angles are in degrees, longitude is east-positive, clock time = UTC + offset.

/// Where the sun is at one instant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SunPosition {
    /// Degrees clockwise from true north, in [0, 360).
    pub azimuth_deg: f64,
    /// Degrees, geometric centre of the sun, no refraction.
    pub elevation_deg: f64,
    /// Degrees, with atmospheric refraction added.
    pub apparent_elevation_deg: f64,
    /// Solar declination in degrees.
    pub declination_deg: f64,
    /// Equation of time in minutes.
    pub equation_of_time_min: f64,
}

/// Whether the sun rises and sets on a day.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DayKind {
    Normal,
    PolarDay,
    PolarNight,
}

/// Events of one day, in local clock minutes.
///
/// Sunrise and sunset are not wrapped to [0, 1440), so sunrise < noon < sunset
/// even when the clock offset is far from the longitude.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DayEvents {
    pub kind: DayKind,
    /// None on polar day or night.
    pub sunrise_min: Option<f64>,
    /// None on polar day or night.
    pub sunset_min: Option<f64>,
    /// In [0, 1440).
    pub solar_noon_min: f64,
    /// Hours: 24 on polar day, 0 on polar night.
    pub day_length_hours: f64,
}

/// One above-horizon sample of the year.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SunSample {
    /// Unit vector toward the sun, as in [`direction`].
    pub dir: [f32; 3],
    /// Time represented by the sample, hours.
    pub hours: f32,
}

/// Julian Day at 0h UTC on 1 January (Gregorian calendar).
fn jd_new_year(year: i32) -> f64 {
    let y = i64::from(year) - 1;
    let days = 365 * y + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400);
    1_721_425.5 + days as f64
}

/// Julian Day of a local clock time.
fn julian_day(year: i32, day_of_year: u32, local_minutes: f64, utc_offset_hours: f64) -> f64 {
    jd_new_year(year) + f64::from(day_of_year) - 1.0
        + (local_minutes - 60.0 * utc_offset_hours) / 1440.0
}

/// (declination in degrees, equation of time in minutes) at a Julian Day.
fn declination_eot(jd: f64) -> (f64, f64) {
    let t = (jd - 2_451_545.0) / 36525.0;
    let l0 = (280.46646 + t * (36000.76983 + 0.0003032 * t))
        .rem_euclid(360.0)
        .to_radians();
    let m = (357.52911 + t * (35999.05029 - 0.0001537 * t)).to_radians();
    let e = 0.016708634 - t * (0.000042037 + 0.0000001267 * t);
    let c = m.sin() * (1.914602 - t * (0.004817 + 0.000014 * t))
        + (2.0 * m).sin() * (0.019993 - 0.000101 * t)
        + (3.0 * m).sin() * 0.000289;
    let omega = (125.04 - 1934.136 * t).to_radians();
    let lambda = (l0.to_degrees() + c - 0.00569 - 0.00478 * omega.sin()).to_radians();
    let eps0 =
        23.0 + (26.0 + (21.448 - t * (46.815 + t * (0.00059 - t * 0.001813))) / 60.0) / 60.0;
    let eps = (eps0 + 0.00256 * omega.cos()).to_radians();
    let declination = (eps.sin() * lambda.sin()).asin().to_degrees();
    let y = (eps / 2.0).tan().powi(2);
    let eot = y * (2.0 * l0).sin() - 2.0 * e * m.sin() + 4.0 * e * y * m.sin() * (2.0 * l0).cos()
        - 0.5 * y * y * (4.0 * l0).sin()
        - 1.25 * e * e * (2.0 * m).sin();
    (declination, 4.0 * eot.to_degrees())
}

/// Refraction in degrees for a geometric elevation in degrees.
fn refraction_deg(h: f64) -> f64 {
    let tan = h.to_radians().tan();
    let arcsec = if h > 85.0 {
        0.0
    } else if h > 5.0 {
        58.1 / tan - 0.07 / tan.powi(3) + 0.000086 / tan.powi(5)
    } else if h > -0.575 {
        1735.0 + h * (-518.2 + h * (103.4 + h * (-12.79 + h * 0.711)))
    } else {
        -20.772 / tan
    };
    arcsec / 3600.0
}

fn wrap_360(deg: f64) -> f64 {
    let a = deg.rem_euclid(360.0);
    // rem_euclid can round up to the modulus for tiny negative inputs.
    if a >= 360.0 { 0.0 } else { a }
}

/// Sun position at a local clock time (minutes after local midnight).
pub fn sun_position(
    lat_deg: f64,
    lon_deg: f64,
    year: i32,
    day_of_year: u32,
    local_minutes: f64,
    utc_offset_hours: f64,
) -> SunPosition {
    let jd = julian_day(year, day_of_year, local_minutes, utc_offset_hours);
    let (declination, eot) = declination_eot(jd);
    let tst = (local_minutes + eot + 4.0 * lon_deg - 60.0 * utc_offset_hours).rem_euclid(1440.0);
    let hour_angle = (tst / 4.0 - 180.0).to_radians();
    let (sin_lat, cos_lat) = lat_deg.to_radians().sin_cos();
    let (sin_dec, cos_dec) = declination.to_radians().sin_cos();
    let elevation = (sin_lat * sin_dec + cos_lat * cos_dec * hour_angle.cos())
        .clamp(-1.0, 1.0)
        .asin()
        .to_degrees();
    let azimuth = hour_angle
        .sin()
        .atan2(hour_angle.cos() * sin_lat - sin_dec / cos_dec * cos_lat)
        .to_degrees()
        + 180.0;
    SunPosition {
        azimuth_deg: wrap_360(azimuth),
        elevation_deg: elevation,
        apparent_elevation_deg: elevation + refraction_deg(elevation),
        declination_deg: declination,
        equation_of_time_min: eot,
    }
}

/// Cosine of the sunrise hour angle for a declination in degrees.
fn cos_sunrise_hour_angle(lat_deg: f64, declination_deg: f64) -> f64 {
    let lat = lat_deg.to_radians();
    let dec = declination_deg.to_radians();
    90.833_f64.to_radians().cos() / (lat.cos() * dec.cos()) - lat.tan() * dec.tan()
}

/// Sunrise, sunset (upper limb, standard refraction) and solar noon of one day.
pub fn day_events(
    lat_deg: f64,
    lon_deg: f64,
    year: i32,
    day_of_year: u32,
    utc_offset_hours: f64,
) -> DayEvents {
    let at = |minutes: f64| {
        declination_eot(julian_day(year, day_of_year, minutes, utc_offset_hours))
    };
    let noon_for = |eot: f64| {
        (720.0 - 4.0 * lon_deg - eot + 60.0 * utc_offset_hours).rem_euclid(1440.0)
    };
    let noon = noon_for(at(noon_for(at(720.0).1)).1);

    let cos_ha = cos_sunrise_hour_angle(lat_deg, at(noon).0);
    let polar = if cos_ha > 1.0 {
        Some((DayKind::PolarNight, 0.0))
    } else if cos_ha < -1.0 {
        Some((DayKind::PolarDay, 24.0))
    } else {
        None
    };
    if let Some((kind, day_length_hours)) = polar {
        return DayEvents {
            kind,
            sunrise_min: None,
            sunset_min: None,
            solar_noon_min: noon,
            day_length_hours,
        };
    }

    // One refinement: recompute declination and EoT at the estimated instant.
    let event = |sign: f64| {
        let estimate = noon + sign * 4.0 * cos_ha.acos().to_degrees();
        let (dec, eot) = at(estimate);
        // Keep the event on the same side of the day as the noon it belongs to.
        let shift = noon_for(eot) - noon;
        let shift = shift - 1440.0 * (shift / 1440.0).round();
        // Clamped for days on the edge of polar day or night.
        let ha = cos_sunrise_hour_angle(lat_deg, dec).clamp(-1.0, 1.0).acos();
        noon + shift + sign * 4.0 * ha.to_degrees()
    };
    let (sunrise, sunset) = (event(-1.0), event(1.0));
    DayEvents {
        kind: DayKind::Normal,
        sunrise_min: Some(sunrise),
        sunset_min: Some(sunset),
        solar_noon_min: noon,
        day_length_hours: (sunset - sunrise) / 60.0,
    }
}

/// Unit vector toward the sun: x = east, y = up, z = south.
pub fn direction(azimuth_deg: f64, elevation_deg: f64) -> [f64; 3] {
    let (sin_az, cos_az) = azimuth_deg.to_radians().sin_cos();
    let (sin_el, cos_el) = elevation_deg.to_radians().sin_cos();
    [cos_el * sin_az, sin_el, -cos_el * cos_az]
}

/// Inverse of [`direction`]: (azimuth in [0, 360), elevation), degrees.
pub fn azimuth_elevation(dir: [f64; 3]) -> (f64, f64) {
    let [x, y, z] = dir;
    (
        wrap_360(x.atan2(-z).to_degrees()),
        y.atan2(x.hypot(z)).to_degrees(),
    )
}

/// Above-horizon samples for every day of a year, taken at interval centres.
/// Empty if `step_minutes` is not a positive number.
pub fn year_samples(
    lat_deg: f64,
    lon_deg: f64,
    year: i32,
    utc_offset_hours: f64,
    step_minutes: f64,
) -> Vec<SunSample> {
    let mut samples = Vec::new();
    if !(step_minutes > 0.0) {
        return samples;
    }
    let hours = (step_minutes / 60.0) as f32;
    for day in 1..=days_in_year(year) {
        let mut i = 0u32;
        loop {
            let minutes = (f64::from(i) + 0.5) * step_minutes;
            if minutes >= 1440.0 {
                break;
            }
            let p = sun_position(lat_deg, lon_deg, year, day, minutes, utc_offset_hours);
            if p.elevation_deg > 0.0 {
                let dir = direction(p.azimuth_deg, p.elevation_deg).map(|v| v as f32);
                samples.push(SunSample { dir, hours });
            }
            i += 1;
        }
    }
    samples
}

/// One day's above-horizon path as (local minutes, position), from midnight.
/// Empty if `step_minutes` is not a positive number.
pub fn day_arc(
    lat_deg: f64,
    lon_deg: f64,
    year: i32,
    day_of_year: u32,
    utc_offset_hours: f64,
    step_minutes: f64,
) -> Vec<(f64, SunPosition)> {
    if !(step_minutes > 0.0) {
        return Vec::new();
    }
    (0u32..)
        .map(|i| f64::from(i) * step_minutes)
        .take_while(|&m| m < 1440.0)
        .map(|m| {
            let p = sun_position(lat_deg, lon_deg, year, day_of_year, m, utc_offset_hours);
            (m, p)
        })
        .filter(|(_, p)| p.elevation_deg > 0.0)
        .collect()
}

/// 365 or 366 (Gregorian).
pub fn days_in_year(year: i32) -> u32 {
    if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) {
        366
    } else {
        365
    }
}

/// (month 1..=12, day 1..=31) for a 1-based day of year.
/// Out-of-range input is clamped to the year.
pub fn month_day(year: i32, day_of_year: u32) -> (u32, u32) {
    let february = days_in_year(year) - 337;
    let lengths = [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut day = day_of_year.clamp(1, days_in_year(year));
    let mut month = 1;
    for length in lengths {
        if day <= length {
            break;
        }
        day -= length;
        month += 1;
    }
    (month, day)
}
