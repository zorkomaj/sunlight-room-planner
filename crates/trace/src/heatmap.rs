//! Progressive estimate of the sun hours per year reaching each patch of floor.

use crate::bvh::{Blas, Tlas};
use glam::{Vec2, Vec3};

/// Height of the measuring points above the floor, in metres.
const POINT_Y: f32 = 0.02;
const MAX_CELLS: f32 = 40_000.0;
const T_MIN: f32 = 1e-4;
const T_MAX: f32 = 1e6;

/// Parallelogram `origin + s * u + t * v` with s and t in 0..1.
#[derive(Clone, Copy, Debug)]
pub struct Quad {
    pub origin: Vec3,
    pub u: Vec3,
    pub v: Vec3,
}

#[derive(Clone, Copy, Debug)]
pub struct SunSample {
    /// Unit vector toward the sun, in scene space.
    pub dir: Vec3,
    /// Hours per year this sample stands for.
    pub hours: f32,
}

pub struct HeatmapSpec {
    /// Parts of the floor at y = 0, each `[x0, z0, x1, z1]`.
    pub floor_rects: Vec<[f32; 4]>,
    /// Wanted cell size in metres.
    pub cell: f32,
    /// Window holes in the shell; sunlight enters only through these.
    pub openings: Vec<Quad>,
    pub samples: Vec<SunSample>,
}

pub struct Heatmap {
    openings: Vec<Quad>,
    samples: Vec<SunSample>,
    origin: [f32; 2],
    cell: f32,
    nx: usize,
    nz: usize,
    inside: Vec<bool>,
    hours: Vec<f32>,
    /// Number of the last sample (1-based) that tested each cell, so overlapping openings count once.
    tested: Vec<u32>,
    done: usize,
    stride: usize,
    hours_done: f64,
    hours_total: f64,
}

impl Heatmap {
    pub fn new(spec: HeatmapSpec) -> Heatmap {
        let rects: Vec<[f32; 4]> = spec
            .floor_rects
            .iter()
            .filter(|r| r.iter().all(|c| c.is_finite()))
            .map(|r| [r[0].min(r[2]), r[1].min(r[3]), r[0].max(r[2]), r[1].max(r[3])])
            .collect();
        let mut cell = if spec.cell.is_finite() && spec.cell > 0.0 { spec.cell } else { 0.1 };
        let (mut origin, mut nx, mut nz) = ([0.0; 2], 0, 0);
        if !rects.is_empty() {
            let lo = rects.iter().fold(Vec2::INFINITY, |a, r| a.min(Vec2::new(r[0], r[1])));
            let hi = rects.iter().fold(Vec2::NEG_INFINITY, |a, r| a.max(Vec2::new(r[2], r[3])));
            // The small subtraction keeps 4.0 / 0.1 at 40 cells despite rounding.
            let count = |cell: f32| ((hi - lo) / cell - 1e-3).ceil().max(Vec2::ONE);
            let mut n = count(cell);
            while n.x * n.y > MAX_CELLS {
                cell *= (n.x * n.y / MAX_CELLS).sqrt().max(1.01);
                n = count(cell);
            }
            origin = lo.to_array();
            (nx, nz) = (n.x as usize, n.y as usize);
        }
        let mut inside = Vec::with_capacity(nx * nz);
        for iz in 0..nz {
            for ix in 0..nx {
                let x = origin[0] + (ix as f32 + 0.5) * cell;
                let z = origin[1] + (iz as f32 + 0.5) * cell;
                inside.push(rects.iter().any(|r| x >= r[0] && x <= r[2] && z >= r[1] && z <= r[3]));
            }
        }
        Heatmap {
            openings: spec.openings,
            stride: scramble_stride(spec.samples.len()),
            hours_total: spec.samples.iter().map(|s| s.hours as f64).sum(),
            samples: spec.samples,
            origin,
            cell,
            nx,
            nz,
            inside,
            hours: vec![0.0; nx * nz],
            tested: vec![0; nx * nz],
            done: 0,
            hours_done: 0.0,
        }
    }

    /// Processes sun samples until `keep_going()` returns false or all are done; returns true when
    /// finished. `keep_going` is asked after each sample, so every call makes some progress.
    /// The scene must stay the same between calls; start a new `Heatmap` when it changes.
    pub fn step(&mut self, tlas: &Tlas, blases: &[Blas], keep_going: &mut dyn FnMut() -> bool) -> bool {
        while self.done < self.samples.len() {
            let sample = self.samples[(self.done as u64 * self.stride as u64 % self.samples.len() as u64) as usize];
            self.done += 1;
            self.hours_done += sample.hours as f64;
            self.add_sample(sample, tlas, blases);
            if self.done < self.samples.len() && !keep_going() {
                return false;
            }
        }
        true
    }

    fn add_sample(&mut self, sample: SunSample, tlas: &Tlas, blases: &[Blas]) {
        let dir = sample.dir;
        if !(dir.y > 1e-4 && sample.hours > 0.0) || self.inside.is_empty() {
            return;
        }
        let stamp = self.done as u32;
        // Shadow of a point or edge on the plane of the measuring points.
        let slope = Vec2::new(dir.x, dir.z) / dir.y;
        let drop = |p: Vec3, y: f32| Vec2::new(p.x, p.z) - slope * (p.y - y);
        let grid = Vec2::from(self.origin);
        for q in &self.openings {
            let base = drop(q.origin, POINT_Y);
            let (u, v) = (drop(q.u, 0.0), drop(q.v, 0.0));
            let det = u.perp_dot(v);
            if det.abs() < 1e-9 {
                continue; // sun runs along the opening's plane
            }
            // Range of cells whose centres lie in the bounding box of the projected opening.
            let lo = base + u.min(Vec2::ZERO) + v.min(Vec2::ZERO);
            let hi = base + u.max(Vec2::ZERO) + v.max(Vec2::ZERO);
            let first = ((lo - grid) / self.cell - 0.5).ceil().max(Vec2::ZERO);
            let last = ((hi - grid) / self.cell - 0.5).floor();
            if last.x < first.x || last.y < first.y {
                continue;
            }
            let (x0, x1) = (first.x as usize, (last.x as usize + 1).min(self.nx));
            let (z0, z1) = (first.y as usize, (last.y as usize + 1).min(self.nz));
            for iz in z0..z1 {
                for ix in x0..x1 {
                    let i = iz * self.nx + ix;
                    if !self.inside[i] || self.tested[i] == stamp {
                        continue;
                    }
                    let c = grid + (Vec2::new(ix as f32, iz as f32) + 0.5) * self.cell;
                    let r = c - base;
                    let s = r.perp_dot(v) / det;
                    let t = u.perp_dot(r) / det;
                    let through = (0.0..=1.0).contains(&s)
                        && (0.0..=1.0).contains(&t)
                        && q.origin.y + s * q.u.y + t * q.v.y > POINT_Y;
                    if !through {
                        continue;
                    }
                    self.tested[i] = stamp;
                    if !tlas.any_hit(blases, Vec3::new(c.x, POINT_Y, c.y), dir, T_MIN, T_MAX) {
                        self.hours[i] += sample.hours;
                    }
                }
            }
        }
    }

    /// Share of the samples processed, 0 to 1.
    pub fn progress(&self) -> f32 {
        if self.samples.is_empty() { 1.0 } else { self.done as f32 / self.samples.len() as f32 }
    }

    /// Cells along x and along z.
    pub fn dims(&self) -> (u32, u32) {
        (self.nx as u32, self.nz as u32)
    }

    /// World x and z of the grid's minimum corner.
    pub fn origin(&self) -> [f32; 2] {
        self.origin
    }

    /// Cell size in metres; larger than requested when the floor is too big for the grid limit.
    pub fn cell(&self) -> f32 {
        self.cell
    }

    fn scale(&self) -> f32 {
        if self.hours_done > 0.0 { (self.hours_total / self.hours_done) as f32 } else { 0.0 }
    }

    /// Estimated sun hours per year for each cell, row-major (z rows, x columns), -1 outside the
    /// floor. Scaled up from the samples processed so far.
    pub fn write_estimate(&self, out: &mut Vec<f32>) {
        let scale = self.scale();
        out.clear();
        out.extend(self.hours.iter().zip(&self.inside).map(|(h, &i)| if i { h * scale } else { -1.0 }));
    }

    /// Largest value of the current estimate.
    pub fn max_hours(&self) -> f32 {
        self.hours.iter().fold(0.0f32, |a, &h| a.max(h)) * self.scale()
    }
}

/// Stride near the golden section of `n` and coprime with it: any run of multiples covers the
/// whole range evenly.
fn scramble_stride(n: usize) -> usize {
    let gcd = |mut a: usize, mut b: usize| {
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a
    };
    let mut s = ((n as f64 * 0.618_034) as usize).max(1);
    while gcd(s, n) > 1 {
        s += 1;
    }
    s
}
