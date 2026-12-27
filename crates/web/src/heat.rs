//! Drives the yearly sun-hours map: restarts, time slices and colours.

use crate::gfx::Gfx;
use sunroom_scene::{Scene, Shell, sun_dir_room};
use sunroom_solar::{azimuth_elevation, year_samples};
use sunroom_trace::{Blas, Heatmap, HeatmapSpec, Quad, SunSample, Tlas};

const CELL: f32 = 0.05;
const RESTART_DELAY_MS: f64 = 400.0;
const REFRESH_MS: f64 = 250.0;

/// Viridis at 16 even steps, sRGB.
const VIRIDIS: [[u8; 3]; 16] = [
    [68, 1, 84],
    [72, 26, 108],
    [71, 47, 125],
    [65, 68, 135],
    [57, 86, 140],
    [49, 104, 142],
    [42, 120, 142],
    [35, 136, 142],
    [31, 152, 139],
    [34, 168, 132],
    [53, 183, 121],
    [84, 197, 104],
    [122, 209, 81],
    [165, 219, 54],
    [210, 226, 27],
    [253, 231, 37],
];

fn viridis(t: f32) -> [u8; 3] {
    let x = t.clamp(0.0, 1.0) * (VIRIDIS.len() - 1) as f32;
    let i = (x as usize).min(VIRIDIS.len() - 2);
    let f = x - i as f32;
    std::array::from_fn(|c| {
        let (a, b) = (VIRIDIS[i][c] as f32, VIRIDIS[i + 1][c] as f32);
        (a + (b - a) * f).round() as u8
    })
}

/// The colour scale as a CSS background, for the legend.
pub fn css_gradient() -> String {
    let stops: Vec<String> = VIRIDIS.iter().map(|[r, g, b]| format!("rgb({r} {g} {b})")).collect();
    format!("linear-gradient(to right, {})", stops.join(", "))
}

pub struct HeatRunner {
    map: Option<Heatmap>,
    finished: bool,
    /// The scene changed since `map` was started; start again once this time has passed.
    restart_at: Option<f64>,
    refreshed_at: f64,
    hours: Vec<f32>,
}

impl HeatRunner {
    pub fn new() -> HeatRunner {
        HeatRunner {
            map: None,
            finished: false,
            restart_at: Some(0.0),
            refreshed_at: 0.0,
            hours: Vec::new(),
        }
    }

    /// Stops the current run and starts over shortly after the last call.
    pub fn invalidate(&mut self, now: f64) {
        self.map = None;
        self.finished = false;
        self.restart_at = Some(now + RESTART_DELAY_MS);
    }

    fn start(scene: &Scene, shell: &Shell) -> Heatmap {
        let l = &scene.location;
        let samples = year_samples(l.lat_deg, l.lon_deg, scene.time.year, l.utc_offset_hours, 10.0);
        let samples = samples.iter().map(|s| {
            let (azimuth, elevation) = azimuth_elevation(s.dir.map(f64::from));
            SunSample { dir: sun_dir_room(l.bearing_deg, azimuth, elevation), hours: s.hours }
        });
        let openings = shell.openings.iter().map(|q| Quad { origin: q.origin, u: q.u, v: q.v });
        Heatmap::new(HeatmapSpec {
            floor_rects: shell.floor_rects.clone(),
            cell: CELL,
            openings: openings.collect(),
            samples: samples.collect(),
        })
    }

    /// Works for up to `budget_ms`. Returns true when the texture was refreshed.
    pub fn step(
        &mut self,
        now: f64,
        budget_ms: f64,
        scene: &Scene,
        shell: &Shell,
        tlas: &Tlas,
        blases: &[Blas],
        gfx: &mut Gfx,
    ) -> bool {
        if self.restart_at.is_some_and(|at| now >= at) {
            self.restart_at = None;
            self.map = Some(Self::start(scene, shell));
            self.refreshed_at = now;
            return false;
        }
        let Some(map) = &mut self.map else { return false };
        if self.finished {
            return false;
        }
        let deadline = crate::now() + budget_ms;
        self.finished = map.step(tlas, blases, &mut || crate::now() < deadline);
        if !self.finished && now - self.refreshed_at < REFRESH_MS {
            return false;
        }
        self.refreshed_at = now;

        map.write_estimate(&mut self.hours);
        let scale = 1.0 / map.max_hours().max(1e-3);
        let mut rgba = Vec::with_capacity(self.hours.len() * 4);
        for &h in &self.hours {
            if h < 0.0 {
                rgba.extend([0; 4]);
            } else {
                let [r, g, b] = viridis(h * scale);
                rgba.extend([r, g, b, 255]);
            }
        }
        if map.dims().0 > 0 {
            if let Err(e) = gfx.set_heat(&rgba, map.dims(), map.origin(), map.cell()) {
                web_sys::console::error_1(&format!("sunroom: heat map texture: {e}").into());
            }
        }
        true
    }

    /// (progress text, longest time in hours).
    pub fn status(&self) -> (String, String) {
        let Some(map) = &self.map else { return ("waiting".into(), String::new()) };
        let progress = if self.finished {
            "done".into()
        } else {
            format!("{:.0}%", (map.progress() * 100.0).min(99.0))
        };
        (progress, format!("{:.0} h", map.max_hours()))
    }
}

