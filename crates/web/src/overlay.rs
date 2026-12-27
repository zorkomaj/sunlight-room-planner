//! Lines and discs with a width in pixels, built on the CPU as clip-space triangles.

use glam::{Mat4, Vec2, Vec3, Vec4};

/// Clip position and colour.
pub const OVERLAY_FLOATS: usize = 8;
const NEAR_W: f32 = 0.05;

pub struct Overlay {
    /// Hidden behind the room.
    pub tested: Vec<f32>,
    /// Always visible.
    pub on_top: Vec<f32>,
    view_proj: Mat4,
    /// Clip units (at w = 1) per pixel.
    pixel: Vec2,
}

impl Overlay {
    /// `viewport` and all widths are in the same pixels.
    pub fn new(view_proj: Mat4, viewport: Vec2) -> Overlay {
        Overlay { tested: Vec::new(), on_top: Vec::new(), view_proj, pixel: 2.0 / viewport }
    }

    fn list(&mut self, on_top: bool) -> &mut Vec<f32> {
        if on_top { &mut self.on_top } else { &mut self.tested }
    }

    pub fn line(&mut self, a: Vec3, b: Vec3, width: f32, color: Vec4, on_top: bool) {
        let (mut a, mut b) = (self.view_proj * a.extend(1.0), self.view_proj * b.extend(1.0));
        if a.w < NEAR_W && b.w < NEAR_W {
            return;
        }
        if a.w < NEAR_W {
            a = a.lerp(b, (NEAR_W - a.w) / (b.w - a.w));
        } else if b.w < NEAR_W {
            b = b.lerp(a, (NEAR_W - b.w) / (a.w - b.w));
        }
        let screen = |p: Vec4| Vec2::new(p.x, p.y) / p.w / self.pixel;
        let along = (screen(b) - screen(a)).normalize_or_zero() * width / 2.0;
        let side = along.perp();
        // Half a width longer at each end, so that corners close.
        let at = |p: Vec4, offset: Vec2| p + (offset * self.pixel * p.w).extend(0.0).extend(0.0);
        let [p, q, r, s] = [at(a, -along - side), at(a, side - along), at(b, along + side), at(b, along - side)];
        for v in [p, q, r, p, r, s] {
            self.list(on_top).extend(v.to_array().into_iter().chain(color.to_array()));
        }
    }

    /// Filled circle facing the screen, fading from `inner` to `outer`.
    pub fn disc(&mut self, center: Vec3, radius: f32, inner: Vec4, outer: Vec4) {
        let c = self.view_proj * center.extend(1.0);
        if c.w < NEAR_W {
            return;
        }
        const SIDES: u32 = 32;
        let rim = |i: u32| {
            let d = Vec2::from_angle(i as f32 / SIDES as f32 * std::f32::consts::TAU) * radius;
            c + (d * self.pixel * c.w).extend(0.0).extend(0.0)
        };
        let rims: Vec<Vec4> = (0..=SIDES).map(rim).collect();
        for pair in rims.windows(2) {
            for (v, color) in [(c, inner), (pair[0], outer), (pair[1], outer)] {
                self.on_top.extend(v.to_array().into_iter().chain(color.to_array()));
            }
        }
    }

    pub fn triangle(&mut self, corners: [Vec3; 3], color: Vec4, on_top: bool) {
        let points = corners.map(|p| self.view_proj * p.extend(1.0));
        if points.iter().any(|p| p.w < NEAR_W) {
            return;
        }
        for v in points {
            self.list(on_top).extend(v.to_array().into_iter().chain(color.to_array()));
        }
    }
}
