//! Minimal mesh builder. Every part is a closed solid, counter-clockwise from outside.

use glam::{Vec3, vec3};
use sunroom_scene::{Mesh, TAG_OBJECT};

pub type Color = [f32; 3];
pub type P = Vec3;

#[derive(Default)]
pub struct M {
    pub mesh: Mesh,
}

impl M {
    fn tri(&mut self, a: P, b: P, c: P, color: Color) {
        let n = self.mesh.positions.len() as u32;
        self.mesh.positions.extend([a, b, c]);
        self.mesh.indices.extend([n, n + 1, n + 2]);
        self.mesh.tri_colors.push(color);
        self.mesh.tri_tags.push(TAG_OBJECT);
    }

    fn quad(&mut self, a: P, b: P, c: P, d: P, color: Color) {
        self.tri(a, b, c, color);
        self.tri(a, c, d, color);
    }

    /// Corners: bottom (x0,z0), (x1,z0), (x1,z1), (x0,z1), then the top four in the same order.
    fn hexa(&mut self, p: [P; 8], color: Color) {
        const FACES: [[usize; 4]; 6] =
            [[4, 7, 6, 5], [0, 1, 2, 3], [3, 2, 6, 7], [1, 0, 4, 5], [2, 1, 5, 6], [0, 3, 7, 4]];
        for [a, b, c, d] in FACES {
            self.quad(p[a], p[b], p[c], p[d], color);
        }
    }

    /// Axis-aligned box from min and max coordinates.
    pub fn b(&mut self, x: [f32; 2], y: [f32; 2], z: [f32; 2], color: Color) {
        self.slant([x[0], x[1], z[0], z[1]], y[0], [x[0], x[1], z[0], z[1]], y[1], color);
    }

    /// Solid between a bottom rectangle and a top rectangle, each [x0, x1, z0, z1].
    pub fn slant(&mut self, lo: [f32; 4], y0: f32, hi: [f32; 4], y1: f32, color: Color) {
        // Reversed ranges would turn the solid inside out, so every axis is ordered here.
        let ring = |r: [f32; 4], y| {
            let (x0, x1) = (r[0].min(r[1]), r[0].max(r[1]));
            let (z0, z1) = (r[2].min(r[3]), r[2].max(r[3]));
            [vec3(x0, y, z0), vec3(x1, y, z0), vec3(x1, y, z1), vec3(x0, y, z1)]
        };
        let ((lo, y0), (hi, y1)) = if y0 > y1 { ((hi, y1), (lo, y0)) } else { ((lo, y0), (hi, y1)) };
        let (a, b) = (ring(lo, y0), ring(hi, y1));
        self.hexa([a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3]], color);
    }

    /// Box of size w x d centred on (cx, cz), turned `deg` about Y.
    pub fn turned(&mut self, [cx, cz]: [f32; 2], y: [f32; 2], [w, d]: [f32; 2], deg: f32, color: Color) {
        let (s, c) = deg.to_radians().sin_cos();
        let (y, w, d) = ([y[0].min(y[1]), y[0].max(y[1])], w.abs(), d.abs());
        let at = |x: f32, z: f32, y: f32| vec3(cx + x * c + z * s, y, cz - x * s + z * c);
        let (x, z) = (w / 2.0, d / 2.0);
        let corners = [(-x, -z), (x, -z), (x, z), (-x, z)];
        let p: [P; 8] = std::array::from_fn(|i| {
            let (px, pz) = corners[i % 4];
            at(px, pz, y[i / 4])
        });
        self.hexa(p, color);
    }

    /// Convex outline of (z, y) points extruded across x.
    pub fn extrude_x(&mut self, x: [f32; 2], outline: &[(f32, f32)], color: Color) {
        let x = [x[0].min(x[1]), x[0].max(x[1])];
        let mut pts = outline.to_vec();
        let n = pts.len();
        // Must run counter-clockwise seen from +x, where "right" is -z.
        let area: f32 = (0..n).map(|i| (-pts[i].0) * pts[(i + 1) % n].1 - (-pts[(i + 1) % n].0) * pts[i].1).sum();
        if area < 0.0 {
            pts.reverse();
        }
        let at = |x: f32, i: usize| vec3(x, pts[i % n].1, pts[i % n].0);
        for i in 0..n {
            self.quad(at(x[1], i), at(x[0], i), at(x[0], i + 1), at(x[1], i + 1), color);
        }
        for i in 1..n - 1 {
            self.tri(at(x[1], 0), at(x[1], i), at(x[1], i + 1), color);
            self.tri(at(x[0], 0), at(x[0], i + 1), at(x[0], i), color);
        }
    }

    /// Capped n-gon prism or cone from `a` to `b` with radius r0 at `a` and r1 at `b`.
    pub fn rod(&mut self, a: P, b: P, r0: f32, r1: f32, n: usize, color: Color) {
        // The axis follows a to b, so end order cannot invert the solid; negative radii could.
        let (r0, r1) = (r0.abs(), r1.abs());
        let axis = (b - a).normalize();
        let side = if axis.x.abs() < 0.9 { Vec3::X } else { Vec3::Z };
        let u = (side - axis * side.dot(axis)).normalize();
        let v = axis.cross(u);
        let dir = |i: usize| {
            let (s, c) = ((i % n) as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
            u * c + v * s
        };
        for i in 0..n {
            let (p, q) = (dir(i), dir(i + 1));
            let (a0, a1, b0, b1) = (a + p * r0, a + q * r0, b + p * r1, b + q * r1);
            if r0 > 0.0 {
                self.tri(a0, a1, b1, color);
                self.tri(a, a1, a0, color);
            }
            if r1 > 0.0 {
                self.tri(a0, b1, b0, color);
                self.tri(b, b0, b1, color);
            }
        }
    }

    /// Upright cylinder.
    pub fn cyl(&mut self, [cx, cz]: [f32; 2], y: [f32; 2], r: f32, n: usize, color: Color) {
        self.cone([cx, cz], y, [r, r], n, color);
    }

    /// Upright cone section with bottom and top radius.
    pub fn cone(&mut self, [cx, cz]: [f32; 2], y: [f32; 2], r: [f32; 2], n: usize, color: Color) {
        self.rod(vec3(cx, y[0], cz), vec3(cx, y[1], cz), r[0], r[1], n, color);
    }

    /// Low-poly ellipsoid, 8 x 6.
    pub fn ball(&mut self, center: [f32; 3], radii: [f32; 3], color: Color) {
        const SEG: usize = 8;
        const STACK: usize = 6;
        let radii = radii.map(f32::abs);
        let at = |i: usize, k: usize| {
            let (s, c) = ((i % SEG) as f32 / SEG as f32 * std::f32::consts::TAU).sin_cos();
            let (up, out) = (k as f32 / STACK as f32 * std::f32::consts::PI).sin_cos();
            // k = 0 is the bottom pole.
            vec3(center[0] + radii[0] * up * c, center[1] - radii[1] * out, center[2] - radii[2] * up * s)
        };
        for k in 0..STACK {
            for i in 0..SEG {
                if k > 0 {
                    self.tri(at(i, k), at(i + 1, k), at(i + 1, k + 1), color);
                }
                if k < STACK - 1 {
                    self.tri(at(i, k), at(i + 1, k + 1), at(i, k + 1), color);
                }
            }
        }
    }

    /// Four square legs of thickness t at the corners of a w x d footprint centred on (0, cz).
    pub fn legs(&mut self, w: f32, d: f32, cz: f32, y1: f32, t: f32, color: Color) {
        for x in [-w / 2.0, w / 2.0 - t] {
            for z in [cz - d / 2.0, cz + d / 2.0 - t] {
                self.b([x, x + t], [0.0, y1], [z, z + t], color);
            }
        }
    }
}

pub const WOOD: Color = [0.66, 0.48, 0.30];
pub const WOOD_LIGHT: Color = [0.80, 0.66, 0.46];
pub const WOOD_DARK: Color = [0.38, 0.26, 0.17];
pub const WHITE: Color = [0.90, 0.90, 0.88];
pub const CREAM: Color = [0.86, 0.82, 0.72];
pub const GREY: Color = [0.55, 0.56, 0.57];
pub const METAL: Color = [0.68, 0.70, 0.73];
pub const DARK: Color = [0.16, 0.17, 0.19];
pub const SCREEN: Color = [0.07, 0.09, 0.13];
pub const GLASS: Color = [0.62, 0.78, 0.82];
pub const WATER: Color = [0.30, 0.58, 0.68];
pub const BLUE: Color = [0.33, 0.45, 0.60];
pub const BLUE_LIGHT: Color = [0.60, 0.70, 0.80];
pub const SAGE: Color = [0.52, 0.62, 0.48];
pub const TERRA: Color = [0.72, 0.42, 0.30];
pub const MUSTARD: Color = [0.82, 0.65, 0.28];
pub const RED: Color = [0.62, 0.27, 0.24];
pub const LEAF: Color = [0.26, 0.50, 0.24];
pub const LEAF_LIGHT: Color = [0.40, 0.62, 0.28];
pub const SOIL: Color = [0.24, 0.17, 0.12];
pub const SHADE: Color = [0.93, 0.86, 0.66];

/// Shorthand point.
pub fn p(x: f32, y: f32, z: f32) -> P {
    vec3(x, y, z)
}
