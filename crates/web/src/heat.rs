//! Drives the yearly sun-hours map: restarts, time slices and colours.

use crate::app::mesh_key;
use crate::gfx::Gfx;
use std::hash::{DefaultHasher, Hash, Hasher};
use sunroom_scene::{Scene, Shell, sun_dir_room};
use sunroom_solar::{days_in_year, sun_position};
use sunroom_trace::{Blas, Heatmap, HeatmapSpec, Quad, SunSample, Tlas};

/// Finest cell, and the step cell sizes are rounded up to.
const CELL: f32 = 0.05;
/// Large floors get coarser cells, to keep the grid near this many at most.
const MAX_GRID_CELLS: f32 = 12_000.0;
/// Every how many days of the year the sun is sampled, and every how many minutes of those.
const DAY_STEP: u32 = 2;
const STEP_MINUTES: f64 = 10.0;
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
    /// Signature of the geometry the current (or pending) run is for.
    geometry: u64,
}

/// Hash of everything the heat map depends on; names and colours are left out.
fn signature(scene: &Scene) -> u64 {
    let mut h = DefaultHasher::new();
    let floats = |h: &mut DefaultHasher, values: &[f32]| values.iter().for_each(|v| v.to_bits().hash(h));
    for s in &scene.sections {
        floats(&mut h, &[s.x, s.z, s.w, s.d, s.h]);
    }
    for w in &scene.windows {
        (w.section, w.side as u8).hash(&mut h);
        floats(&mut h, &[w.offset, w.width, w.height, w.sill]);
    }
    for o in &scene.objects {
        mesh_key(&o.kind).hash(&mut h);
        floats(&mut h, &o.pos);
        floats(&mut h, &o.size);
        floats(&mut h, &[o.rot_y_deg]);
    }
    let l = &scene.location;
    for v in [l.lat_deg, l.lon_deg, l.utc_offset_hours, l.bearing_deg] {
        v.to_bits().hash(&mut h);
    }
    scene.time.year.hash(&mut h);
    h.finish()
}

/// Cell size for a floor: [`CELL`], or coarser in its steps for large ones.
fn cell_for(floor_rects: &[[f32; 4]]) -> f32 {
    let area: f32 = floor_rects.iter().map(|r| (r[2] - r[0]) * (r[3] - r[1])).sum();
    let wanted = (area / MAX_GRID_CELLS).sqrt();
    (wanted / CELL - 1e-3).ceil().max(1.0) * CELL
}

impl HeatRunner {
    pub fn new() -> HeatRunner {
        HeatRunner {
            map: None,
            finished: false,
            restart_at: Some(0.0),
            refreshed_at: 0.0,
            hours: Vec::new(),
            geometry: 0,
        }
    }

    /// Starts over if the edit changed anything the map depends on.
    pub fn scene_edited(&mut self, now: f64, scene: &Scene) {
        let geometry = signature(scene);
        if geometry != self.geometry {
            self.geometry = geometry;
            self.invalidate(now);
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
        let days = days_in_year(scene.time.year);
        let sampled = days.div_ceil(DAY_STEP);
        // Each sampled day stands for its neighbours too, so the year's total stays the same.
        let hours = (STEP_MINUTES / 60.0 * f64::from(days) / f64::from(sampled)) as f32;
        let mut samples = Vec::new();
        for day in (1..=days).step_by(DAY_STEP as usize) {
            for i in 0..(1440.0 / STEP_MINUTES) as u32 {
                let minutes = (f64::from(i) + 0.5) * STEP_MINUTES;
                let p = sun_position(l.lat_deg, l.lon_deg, scene.time.year, day, minutes, l.utc_offset_hours);
                if p.elevation_deg > 0.0 {
                    let dir = sun_dir_room(l.bearing_deg, p.azimuth_deg, p.elevation_deg);
                    samples.push(SunSample { dir, hours });
                }
            }
        }
        let openings = shell.openings.iter().map(|q| Quad { origin: q.origin, u: q.u, v: q.v });
        Heatmap::new(HeatmapSpec {
            floor_rects: shell.floor_rects.clone(),
            cell: cell_for(&shell.floor_rects),
            openings: openings.collect(),
            samples,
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
            self.geometry = signature(scene);
            self.map = Some(Self::start(scene, shell));
            self.refreshed_at = now;
            return false;
        }
        let Some(map) = &mut self.map else { return false };
        if self.finished {
            return false;
        }
        let mut last = crate::now();
        let deadline = last + budget_ms;
        // Stop early when another sample like the last one would not fit.
        self.finished = map.step(tlas, blases, &mut || {
            let time = crate::now();
            let cost = time - std::mem::replace(&mut last, time);
            time + cost < deadline
        });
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

    /// How finely the current map is computed, for the legend.
    pub fn resolution(&self) -> String {
        let Some(map) = &self.map else { return String::new() };
        let cm = (map.cell() * 100.0).round();
        format!("{cm} cm grid, every {DAY_STEP}nd day, {STEP_MINUTES} min steps")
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

