//! Sun direction, readout and the day's path for the current scene.

use glam::Vec3;
use sunroom_scene::{Scene, sun_dir_room};
use sunroom_solar::{DayKind, day_arc, day_events, sun_position};

pub struct Sun {
    /// Unit vector toward the sun, room frame.
    pub dir: Vec3,
    pub up: bool,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    /// Directions along the day's path above the horizon, in runs without gaps.
    pub arc: Vec<Vec<Vec3>>,
}

impl Sun {
    pub fn new(scene: &Scene) -> Sun {
        let (l, t) = (&scene.location, &scene.time);
        let (azimuth_deg, elevation_deg) = match scene.settings.manual_sun {
            Some([azimuth, elevation]) => (azimuth, elevation),
            None => {
                let p =
                    sun_position(l.lat_deg, l.lon_deg, t.year, t.day_of_year, t.minutes, l.utc_offset_hours);
                (p.azimuth_deg, p.elevation_deg)
            }
        };
        const STEP: f64 = 5.0;
        let samples = day_arc(l.lat_deg, l.lon_deg, t.year, t.day_of_year, l.utc_offset_hours, STEP);
        let mut arc: Vec<Vec<Vec3>> = Vec::new();
        let mut last = f64::NEG_INFINITY;
        for (minutes, p) in samples {
            // The path can cross local midnight when the clock is far from the longitude.
            if minutes - last > STEP * 1.5 {
                arc.push(Vec::new());
            }
            last = minutes;
            if let Some(run) = arc.last_mut() {
                run.push(sun_dir_room(l.bearing_deg, p.azimuth_deg, p.elevation_deg));
            }
        }
        Sun {
            dir: sun_dir_room(l.bearing_deg, azimuth_deg, elevation_deg),
            up: elevation_deg > 0.0,
            azimuth_deg,
            elevation_deg,
            arc,
        }
    }

    /// Linear light colour: orange and weaker near the horizon, black when down.
    pub fn color(&self) -> Vec3 {
        if !self.up {
            return Vec3::ZERO;
        }
        let k = (self.elevation_deg as f32 / 25.0).clamp(0.0, 1.0);
        let k = k * k * (3.0 - 2.0 * k);
        Vec3::new(0.85, 0.50, 0.24).lerp(Vec3::new(1.05, 0.93, 0.72), k)
    }

    /// Rows for the readout.
    pub fn readout(&self, scene: &Scene) -> Vec<(&'static str, String)> {
        let (l, t) = (&scene.location, &scene.time);
        let events = day_events(l.lat_deg, l.lon_deg, t.year, t.day_of_year, l.utc_offset_hours);
        let event = |minutes: Option<f64>| match (events.kind, minutes) {
            (DayKind::PolarDay, _) => "up all day".to_string(),
            (DayKind::PolarNight, _) => "down all day".to_string(),
            (_, minutes) => minutes.map_or(String::new(), clock),
        };
        let mut rows = Vec::new();
        if scene.settings.manual_sun.is_some() {
            rows.push(("Position", "manual sun".to_string()));
        }
        rows.extend([
            ("Sunrise", event(events.sunrise_min)),
            ("Sunset", event(events.sunset_min)),
            ("Solar noon", clock(events.solar_noon_min)),
            ("Elevation", format!("{:.1}\u{b0}", self.elevation_deg)),
            ("Direction", format!("{:.0}\u{b0} {}", self.azimuth_deg % 360.0, compass_name(self.azimuth_deg))),
        ]);
        rows
    }
}

/// HH:MM of minutes since midnight, wrapped to one day.
pub fn clock(minutes: f64) -> String {
    let m = (minutes.floor() as i64).rem_euclid(1440);
    format!("{:02}:{:02}", m / 60, m % 60)
}

fn compass_name(azimuth_deg: f64) -> &'static str {
    const NAMES: [&str; 16] = [
        "N", "NNE", "NE", "ENE", "E", "ESE", "SE", "SSE", "S", "SSW", "SW", "WSW", "W", "WNW", "NW", "NNW",
    ];
    NAMES[(azimuth_deg / 22.5).round() as usize % 16]
}
