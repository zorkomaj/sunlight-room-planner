//! Plants, lighting, kitchen, bathroom, electronics, structure and decor.
//! Each model fills x in [-w/2, w/2], y in [0, h], z in [-d/2, d/2]; the front is +z.

use crate::builder::*;
use crate::furniture::fronts;

type S = [f32; 3];

// Plants

/// Tapered pot with soil.
fn pot(m: &mut M, at: [f32; 2], y: [f32; 2], r: f32, color: Color) {
    m.cone(at, y, [r * 0.7, r], 12, color);
    m.cyl(at, [y[1], y[1] + 0.008], r * 0.85, 12, SOIL);
}

/// Flat tapering leaf from `a` to `b`.
fn blade(m: &mut M, a: P, b: P, r: f32, color: Color) {
    let mid = a.lerp(b, 0.5);
    m.rod(a, mid, r * 0.3, r, 4, color);
    m.rod(mid, b, r, 0.0, 4, color);
}

pub fn small_plant(m: &mut M, [w, h, d]: S) {
    pot(m, [0.0, 0.0], [0.0, h * 0.4], w * 0.34, TERRA);
    m.ball([0.0, h * 0.7, 0.0], [w / 2.0, h * 0.3, d / 2.0], LEAF);
}

pub fn bushy_plant(m: &mut M, [w, h, d]: S) {
    pot(m, [0.0, 0.0], [0.0, h * 0.32], w * 0.28, CREAM);
    m.ball([0.0, h * 0.58, 0.0], [w * 0.36, h * 0.3, d * 0.36], LEAF);
    for (x, y, z) in [(-1.0, 0.55, 0.0), (1.0, 0.62, 0.0), (0.0, 0.58, -1.0), (0.0, 0.52, 1.0)] {
        m.ball([x * w * 0.26, h * y, z * d * 0.26], [w * 0.24, h * 0.18, d * 0.24], LEAF_LIGHT);
    }
    m.ball([0.02, h * 0.83, -0.02], [w * 0.24, h * 0.17, d * 0.24], LEAF);
}

pub fn tall_plant(m: &mut M, [w, h, d]: S) {
    pot(m, [0.0, 0.0], [0.0, h * 0.22], w * 0.3, DARK);
    m.cone([0.0, 0.0], [h * 0.2, h * 0.7], [0.03, 0.02], 8, WOOD_DARK);
    m.ball([0.0, h * 0.82, 0.0], [w * 0.38, h * 0.18, d * 0.38], LEAF);
    m.ball([-w * 0.24, h * 0.64, 0.0], [w * 0.26, h * 0.11, d * 0.26], LEAF_LIGHT);
    m.ball([w * 0.24, h * 0.72, 0.02], [w * 0.26, h * 0.11, d * 0.26], LEAF_LIGHT);
    m.ball([0.0, h * 0.58, d * 0.24], [w * 0.2, h * 0.09, d * 0.26], LEAF);
    m.ball([0.0, h * 0.66, -d * 0.24], [w * 0.2, h * 0.09, d * 0.26], LEAF);
}

pub fn palm_plant(m: &mut M, [w, h, d]: S) {
    pot(m, [0.0, 0.0], [0.0, h * 0.2], w * 0.2, TERRA);
    m.cone([0.0, 0.0], [h * 0.18, h * 0.7], [0.05, 0.03], 8, WOOD);
    let top = p(0.0, h * 0.7, 0.0);
    for i in 0..8 {
        let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        let elbow = p(c * w * 0.28, h * 0.87, s * d * 0.28);
        let tip = p(c * w * 0.5, h * 0.72, s * d * 0.5);
        m.rod(top, elbow, 0.015, 0.05, 4, LEAF);
        m.rod(elbow, tip, 0.05, 0.0, 4, LEAF);
    }
    blade(m, top, p(0.0, h, 0.0), 0.05, LEAF_LIGHT);
}

pub fn trailing_plant(m: &mut M, [w, h, d]: S) {
    let top = h * 0.75;
    m.cyl([0.0, 0.0], [0.0, 0.03], w * 0.32, 12, DARK);
    m.cyl([0.0, 0.0], [0.03, top], 0.018, 8, DARK);
    pot(m, [0.0, 0.0], [top, h * 0.88], w * 0.28, WHITE);
    m.ball([0.0, h * 0.91, 0.0], [w * 0.4, h * 0.09, d * 0.4], LEAF);
    for i in 0..6 {
        let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
        let len = h * (0.25 + 0.1 * (i % 3) as f32);
        let a = p(c * w * 0.32, h * 0.88, s * d * 0.32);
        let b = p(c * w * 0.44, h * 0.88 - len, s * d * 0.44);
        m.rod(a, b, 0.008, 0.008, 4, LEAF);
        for t in [0.35, 0.7, 1.0] {
            let q = a.lerp(b, t);
            m.rod(p(q.x, q.y + 0.04, q.z), p(q.x, q.y - 0.04, q.z), w * 0.09, 0.0, 4, LEAF_LIGHT);
        }
    }
}

pub fn herb_planter(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    let rim = h * 0.55;
    m.slant([-x + 0.03, x - 0.03, -z + 0.03, z - 0.03], 0.0, [-x, x, -z, z], rim, WOOD);
    m.b([-x + 0.02, x - 0.02], [rim, rim + 0.008], [-z + 0.02, z - 0.02], SOIL);
    for i in 0..5 {
        let c = -x + w * (i as f32 + 0.5) / 5.0;
        let tall = if i % 2 == 0 { h } else { h * 0.88 };
        let color = if i % 2 == 0 { LEAF } else { LEAF_LIGHT };
        m.ball([c, (rim + tall) / 2.0, 0.0], [w * 0.09, (tall - rim) / 2.0, z * 0.7], color);
    }
}

pub fn cactus(m: &mut M, [w, h, _]: S) {
    pot(m, [0.0, 0.0], [0.0, h * 0.25], w * 0.34, TERRA);
    let r = w * 0.17;
    m.cyl([0.0, 0.0], [h * 0.22, h - r], r, 8, SAGE);
    m.ball([0.0, h - r, 0.0], [r, r, r], SAGE);
    for (s, y) in [(-1.0, 0.45), (1.0, 0.57)] {
        let x = s * (w / 2.0 - r * 0.6);
        m.rod(p(0.0, h * y, 0.0), p(x, h * y, 0.0), r * 0.5, r * 0.5, 8, LEAF);
        m.cyl([x, 0.0], [h * y - r * 0.5, h * (y + 0.24)], r * 0.6, 8, LEAF);
        m.ball([x, h * (y + 0.24), 0.0], [r * 0.6, r * 0.6, r * 0.6], LEAF);
    }
}

// Lighting

pub fn floor_lamp(m: &mut M, [w, h, _]: S) {
    m.cyl([0.0, 0.0], [0.0, 0.03], w * 0.34, 12, DARK);
    m.cyl([0.0, 0.0], [0.03, h - 0.25], 0.015, 8, METAL);
    m.cone([0.0, 0.0], [h - 0.3, h], [w / 2.0, w * 0.32], 16, SHADE);
}

pub fn table_lamp(m: &mut M, [w, h, _]: S) {
    m.ball([0.0, h * 0.22, 0.0], [w * 0.28, h * 0.22, w * 0.28], BLUE);
    m.cyl([0.0, 0.0], [h * 0.4, h * 0.65], 0.012, 8, METAL);
    m.cone([0.0, 0.0], [h * 0.58, h], [w / 2.0, w * 0.3], 16, SHADE);
}

pub fn arc_lamp(m: &mut M, [w, h, d]: S) {
    let x = w / 2.0;
    let base = -x + d / 2.0;
    m.cyl([base, 0.0], [0.0, 0.08], d / 2.0, 12, DARK);
    let head = x - d / 2.0;
    let pts = [
        p(base, 0.05, 0.0),
        p(base, h * 0.65, 0.0),
        p(base + w * 0.12, h * 0.88, 0.0),
        p(base + w * 0.35, h - 0.015, 0.0),
        p(base + w * 0.55, h - 0.04, 0.0),
        p(head, h * 0.82, 0.0),
    ];
    for s in pts.windows(2) {
        m.rod(s[0], s[1], 0.015, 0.015, 4, METAL);
    }
    m.cone([head, 0.0], [h * 0.7, h * 0.83], [d / 2.0, d * 0.15], 12, SHADE);
}

pub fn pendant_lamp(m: &mut M, [w, h, _]: S) {
    let x = w / 2.0;
    let shade = w * 0.3;
    let post = -x + 0.04;
    let hang = x - shade;
    m.cyl([-x + shade * 0.7, 0.0], [0.0, 0.03], shade * 0.7, 12, DARK);
    m.cyl([post, 0.0], [0.0, h], 0.02, 8, DARK);
    m.b([post, hang + 0.01], [h - 0.03, h], [-0.012, 0.012], DARK);
    m.cyl([hang, 0.0], [h - 0.35, h - 0.02], 0.005, 4, DARK);
    m.cone([hang, 0.0], [h - 0.55, h - 0.35], [shade, shade * 0.3], 16, MUSTARD);
}

// Kitchen

/// Cabinet with a plinth and an overhanging worktop.
fn counter(m: &mut M, [w, h, d]: S, cols: usize, body: Color, top: Color) {
    let (x, z) = (w / 2.0, d / 2.0);
    fronts(m, [w - 0.02, h - 0.04, d - 0.04], 0.1, [cols, 1], body, body);
    m.b([-x, x], [h - 0.04, h], [-z, z], top);
}

pub fn base_cabinet(m: &mut M, s: S) {
    counter(m, s, 1, WHITE, WOOD);
}

pub fn kitchen_counter(m: &mut M, s: S) {
    counter(m, s, 4, SAGE, WOOD_LIGHT);
}

pub fn kitchen_island(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    fronts(m, [w - 0.1, h - 0.05, d - 0.3], 0.1, [3, 1], BLUE, BLUE);
    m.b([-x, x], [h - 0.05, h], [-z, z], CREAM);
    for s in [-1.0, 1.0] {
        let a = s * (x - 0.07);
        m.b([a - 0.025, a + 0.025], [0.0, h - 0.05], [z - 0.07, z - 0.02], METAL);
    }
}

/// Appliance body with a vertical handle per door; `split` is the freezer height.
fn cold(m: &mut M, [w, h, d]: S, split: f32, color: Color) {
    let (x, z) = (w / 2.0, d / 2.0);
    m.b([-x, x], [0.0, h], [-z, z - 0.08], color);
    for y in [[0.03, split - 0.005], [split + 0.005, h]] {
        m.b([-x, x], y, [z - 0.075, z - 0.035], color);
        let len = (y[1] - y[0]) * 0.45;
        let mid = (y[0] + y[1]) / 2.0;
        m.b([x - 0.09, x - 0.06], [mid - len / 2.0, mid + len / 2.0], [z - 0.035, z], DARK);
    }
}

pub fn fridge(m: &mut M, s: S) {
    cold(m, s, s[1] - 0.3, WHITE);
}

pub fn fridge_freezer(m: &mut M, s: S) {
    cold(m, s, s[1] * 0.4, METAL);
}

pub fn oven_stove(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    let top = h - 0.02;
    m.b([-x, x], [0.0, top], [-z, z - 0.04], METAL);
    m.b([-x + 0.04, x - 0.04], [0.15, top - 0.2], [z - 0.04, z - 0.025], SCREEN);
    m.b([-x + 0.08, x - 0.08], [top - 0.17, top - 0.145], [z - 0.04, z], DARK);
    for i in 0..4 {
        let c = -x + w * (i as f32 + 0.5) / 4.0;
        m.b([c - 0.02, c + 0.02], [top - 0.08, top - 0.04], [z - 0.04, z - 0.01], DARK);
    }
    for cx in [-x * 0.5, x * 0.5] {
        for cz in [-z * 0.5, z * 0.4] {
            m.cyl([cx, cz], [top, h], w * 0.14, 12, DARK);
        }
    }
}

pub fn sink_unit(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    let top = 0.9;
    fronts(m, [w - 0.02, top - 0.04, d - 0.04], 0.1, [2, 1], WHITE, WHITE);
    // Worktop as a frame around the bowl.
    m.b([-x, -x * 0.6], [top - 0.04, top], [-z, z], METAL);
    m.b([x * 0.2, x], [top - 0.04, top], [-z, z], METAL);
    m.b([-x * 0.6, x * 0.2], [top - 0.04, top], [-z, -z * 0.5], METAL);
    m.b([-x * 0.6, x * 0.2], [top - 0.04, top], [z * 0.6, z], METAL);
    m.b([-x * 0.6, x * 0.2], [top - 0.04, top - 0.025], [-z * 0.5, z * 0.6], GREY);
    let tap = -x * 0.2;
    m.cyl([tap, -z * 0.7], [top, h - 0.015], 0.018, 8, METAL);
    m.rod(p(tap, h - 0.015, -z * 0.7), p(tap, h - 0.015, -z * 0.1), 0.015, 0.015, 4, METAL);
}

pub fn dishwasher(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    m.b([-x + 0.02, x - 0.02], [0.0, 0.1], [-z, z - 0.08], DARK);
    m.b([-x, x], [0.1, h], [-z, z - 0.04], WHITE);
    m.b([-x, x], [h - 0.12, h], [z - 0.04, z - 0.025], DARK);
    m.b([-x + 0.008, x - 0.008], [0.11, h - 0.13], [z - 0.04, z - 0.025], METAL);
    m.b([-x * 0.6, x * 0.6], [h - 0.19, h - 0.165], [z - 0.025, z], DARK);
}

pub fn microwave(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    m.legs(w - 0.04, d - 0.06, -0.01, 0.015, 0.03, DARK);
    m.b([-x, x], [0.015, h], [-z, z - 0.025], METAL);
    m.b([-x + 0.02, x * 0.45], [0.04, h - 0.025], [z - 0.025, z - 0.012], SCREEN);
    m.b([x * 0.55, x - 0.02], [0.04, h - 0.025], [z - 0.025, z - 0.012], DARK);
    m.b([x * 0.45, x * 0.52], [0.05, h - 0.035], [z - 0.025, z], DARK);
}

pub fn bar_counter(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    m.b([-x + 0.05, x - 0.05], [0.0, h - 0.05], [-z + 0.05, 0.0], WOOD_DARK);
    m.b([-x, x], [h - 0.05, h], [-z, z], WOOD);
    m.b([-x + 0.05, x - 0.05], [0.18, 0.21], [z * 0.3, z * 0.45], METAL);
    for s in [-1.0, 0.0, 1.0] {
        let a = s * (x - 0.15);
        m.b([a - 0.015, a + 0.015], [0.18, 0.21], [0.0, z * 0.45], METAL);
    }
}

// Bathroom

pub fn bathtub(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    let t = 0.08;
    m.b([-x + 0.04, x - 0.04], [0.0, 0.15], [-z + 0.04, z - 0.04], WHITE);
    let rim = h - 0.15;
    for s in [-1.0, 1.0] {
        let zs = [s * z, s * (z - t)];
        m.b([-x, x], [0.12, rim], [zs[0].min(zs[1]), zs[0].max(zs[1])], WHITE);
        let xs = [s * x, s * (x - t)];
        m.b([xs[0].min(xs[1]), xs[0].max(xs[1])], [0.12, rim], [-z + t, z - t], WHITE);
    }
    m.b([-x + t, x - t], [0.15, rim - 0.12], [-z + t, z - t], WATER);
    m.cyl([-x + 0.04, 0.0], [rim, h], 0.02, 8, METAL);
    m.b([-x + 0.04, -x + 0.18], [h - 0.03, h], [-0.015, 0.015], METAL);
}

pub fn shower(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    m.b([-x, x], [0.0, 0.08], [-z, z], WHITE);
    // Glass on the right side, framed.
    m.b([x - 0.012, x - 0.004], [0.11, h - 0.03], [-z + 0.03, z - 0.03], GLASS);
    m.b([x - 0.02, x], [0.08, 0.11], [-z, z], METAL);
    m.b([x - 0.02, x], [h - 0.03, h], [-z, z], METAL);
    for a in [-z, z - 0.03] {
        m.b([x - 0.02, x], [0.11, h - 0.03], [a, a + 0.03], METAL);
    }
    m.cyl([-x + 0.1, -z + 0.04], [0.08, h - 0.04], 0.012, 8, METAL);
    m.b([-x + 0.08, -x + 0.12], [h - 0.07, h - 0.04], [-z + 0.04, -z + 0.25], METAL);
    m.cyl([-x + 0.1, -z + 0.25], [h - 0.11, h - 0.07], 0.09, 12, METAL);
}

pub fn toilet(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    let bowl = (d - 0.18) / 2.0;
    let cz = z - bowl;
    m.b([-x, x], [0.4, h - 0.03], [-z, -z + 0.18], WHITE);
    m.b([-x, x], [h - 0.03, h], [-z, -z + 0.19], CREAM);
    m.b([-x * 0.5, x * 0.5], [0.0, 0.4], [-z + 0.02, cz], WHITE);
    m.cone([0.0, cz], [0.0, 0.2], [x * 0.55, x * 0.5], 12, WHITE);
    m.cone([0.0, cz], [0.2, 0.4], [x * 0.5, x * 0.95], 12, WHITE);
    m.ball([0.0, 0.42, cz], [x * 0.98, 0.03, bowl], CREAM);
}

pub fn washbasin(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    let top = h - 0.15;
    m.cone([0.0, -z * 0.3], [0.0, top - 0.16], [0.12, 0.08], 12, WHITE);
    m.slant([-x * 0.45, x * 0.45, -z, z * 0.3], top - 0.16, [-x, x, -z, z], top - 0.04, WHITE);
    m.b([-x, x], [top - 0.04, top], [-z, -z + 0.12], WHITE);
    m.b([-x, x], [top - 0.04, top], [z - 0.06, z], WHITE);
    for s in [-1.0, 1.0] {
        let a = [s * x, s * (x - 0.07)];
        m.b([a[0].min(a[1]), a[0].max(a[1])], [top - 0.04, top], [-z + 0.12, z - 0.06], WHITE);
    }
    m.cyl([0.0, -z + 0.06], [top, h], 0.018, 8, METAL);
    m.b([-0.015, 0.015], [h - 0.03, h], [-z + 0.06, -z + 0.18], METAL);
}

pub fn washing_machine(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    m.b([-x, x], [0.0, h], [-z, z - 0.04], WHITE);
    let y = h * 0.42;
    let face = z - 0.04;
    m.rod(p(0.0, y, face), p(0.0, y, z - 0.01), w * 0.33, w * 0.3, 16, METAL);
    m.rod(p(0.0, y, z - 0.01), p(0.0, y, z), w * 0.22, w * 0.18, 16, SCREEN);
    m.b([-x + 0.03, -x * 0.2], [h - 0.12, h - 0.03], [face, face + 0.012], CREAM);
    m.rod(p(x * 0.5, h - 0.075, face), p(x * 0.5, h - 0.075, face + 0.025), 0.035, 0.035, 12, DARK);
}

pub fn towel_radiator(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    for s in [-1.0, 1.0] {
        m.cyl([s * (x - 0.02), -z + 0.04], [0.0, h], 0.02, 8, METAL);
    }
    for i in 0..10 {
        let y = 0.12 + (h - 0.16) * i as f32 / 9.0;
        if i != 3 && i != 7 {
            m.b([-x + 0.02, x - 0.02], [y - 0.012, y + 0.012], [-z + 0.028, -z + 0.052], METAL);
        }
    }
    // Hanging towel over the rail at the back of the radiator.
    m.b([-x * 0.65, x * 0.65], [h * 0.45, h * 0.78], [z - 0.025, z], TERRA);
    m.b([-x * 0.65, x * 0.65], [h * 0.76, h * 0.78], [-z, z - 0.025], TERRA);
}

// Electronics

pub fn tv(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    m.b([-x * 0.4, x * 0.4], [0.0, 0.02], [-z, z], DARK);
    m.b([-0.05, 0.05], [0.02, 0.15], [-0.04, -0.01], DARK);
    m.b([-x, x], [0.09, h], [-0.02, 0.02], DARK);
    m.b([-x + 0.015, x - 0.015], [0.11, h - 0.015], [0.02, 0.024], SCREEN);
}

pub fn monitor(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    m.cyl([0.0, 0.0], [0.0, 0.015], z, 12, GREY);
    m.b([-0.025, 0.025], [0.015, 0.2], [-0.035, -0.01], GREY);
    m.b([-x, x], [0.1, h], [-0.01, 0.02], DARK);
    m.b([-x + 0.012, x - 0.012], [0.125, h - 0.012], [0.02, 0.023], SCREEN);
}

pub fn laptop(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    let hinge = -z + 0.06;
    m.b([-x, x], [0.0, 0.018], [hinge, z], METAL);
    m.b([-x + 0.02, x - 0.02], [0.018, 0.02], [hinge + 0.02, z - 0.09], DARK);
    // Lid leaning back.
    m.slant([-x, x, hinge, hinge + 0.012], 0.0, [-x, x, -z, -z + 0.012], h, METAL);
    m.slant(
        [-x + 0.012, x - 0.012, hinge + 0.01, hinge + 0.015],
        0.025,
        [-x + 0.012, x - 0.012, -z + 0.013, -z + 0.018],
        h - 0.012,
        SCREEN,
    );
}

pub fn desktop_tower(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    m.legs(w - 0.02, d - 0.05, -0.005, 0.02, 0.03, GREY);
    m.b([-x, x], [0.02, h], [-z, z - 0.01], DARK);
    m.b([-x * 0.7, x * 0.7], [h - 0.09, h - 0.06], [z - 0.01, z], METAL);
    m.b([-x * 0.7, x * 0.7], [h - 0.14, h - 0.11], [z - 0.01, z], METAL);
    m.rod(p(0.0, h * 0.5, z - 0.01), p(0.0, h * 0.5, z), 0.02, 0.02, 8, BLUE_LIGHT);
}

pub fn speaker(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    m.b([-x, x], [0.0, h], [-z, z - 0.02], WOOD_DARK);
    for (y, r) in [(0.3, w * 0.38), (0.6, w * 0.3), (0.84, w * 0.13)] {
        m.rod(p(0.0, h * y, z - 0.02), p(0.0, h * y, z), r, r * 0.8, 16, DARK);
    }
}

pub fn upright_piano(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    let body = -z + 0.38;
    m.b([-x + 0.03, x - 0.03], [0.0, h - 0.04], [-z, body], DARK);
    m.b([-x, x], [h - 0.04, h], [-z, body + 0.03], DARK);
    m.b([-x + 0.03, x - 0.03], [0.65, 0.73], [body, z], DARK);
    m.b([-x + 0.1, x - 0.1], [0.73, 0.745], [z - 0.16, z - 0.01], WHITE);
    for i in 0..14 {
        if i % 7 != 2 && i % 7 != 6 {
            let a = -x + 0.1 + (w - 0.2) * (i as f32 + 0.75) / 14.5;
            m.b([a, a + 0.04], [0.745, 0.76], [z - 0.16, z - 0.07], SCREEN);
        }
    }
    for s in [-1.0, 1.0] {
        let a = s * (x - 0.065);
        m.b([a - 0.035, a + 0.035], [0.73, 0.8], [body, z], DARK);
        m.b([a - 0.025, a + 0.025], [0.0, 0.65], [z - 0.07, z - 0.02], DARK);
    }
}

// Structure

fn solid(m: &mut M, [w, h, d]: S, color: Color) {
    m.b([-w / 2.0, w / 2.0], [0.0, h], [-d / 2.0, d / 2.0], color);
}

/// Wall with a skirting board and a capping strip.
pub fn partition_wall(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    solid(m, [w - 0.002, h, d - 0.02], WHITE);
    m.b([-x, x], [0.0, 0.08], [-z, z], CREAM);
}

pub fn half_wall(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    solid(m, [w - 0.02, h - 0.04, d - 0.04], WHITE);
    m.b([-x, x], [h - 0.04, h], [-z, z], WOOD);
}

/// Column with base and capital.
pub fn square_column(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    solid(m, [w * 0.84, h, d * 0.84], WHITE);
    for y in [[0.0, 0.1], [h - 0.1, h]] {
        m.b([-x, x], y, [-z, z], CREAM);
    }
}

pub fn round_column(m: &mut M, [w, h, _]: S) {
    m.cyl([0.0, 0.0], [0.0, h], w * 0.4, 16, WHITE);
    for y in [[0.0, 0.12], [h - 0.12, h]] {
        m.cyl([0.0, 0.0], y, w / 2.0, 16, CREAM);
    }
}

pub fn ceiling_beam(m: &mut M, s: S) {
    solid(m, s, WOOD_DARK);
}

pub fn door_leaf(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    let face = d * 0.2;
    m.b([-x, x], [0.0, h], [-face, face], WOOD_LIGHT);
    for y in [[0.15, 0.95], [1.1, h - 0.15]] {
        for s in [-1.0, 1.0] {
            let a = [s * face, s * (face + 0.006)];
            m.b([-x + 0.12, x - 0.12], y, [a[0].min(a[1]), a[0].max(a[1])], WOOD);
        }
    }
    m.b([x - 0.16, x - 0.04], [1.0, 1.025], [z - 0.02, z], METAL);
    m.b([x - 0.16, x - 0.04], [1.0, 1.025], [-z, -z + 0.02], METAL);
    m.b([x - 0.065, x - 0.04], [1.0, 1.025], [-z + 0.02, z - 0.02], METAL);
}

pub fn stairs(m: &mut M, [w, h, d]: S) {
    const STEPS: usize = 12;
    let (x, z) = (w / 2.0, d / 2.0);
    let (rise, run) = (h / STEPS as f32, d / STEPS as f32);
    for i in 0..STEPS {
        // Lowest step at the front.
        let front = z - run * i as f32;
        m.b([-x, x], [0.0, rise * (i + 1) as f32], [front - run, front], if i % 2 == 0 { WOOD } else { WOOD_LIGHT });
    }
}

pub fn radiator(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    let fin = w / 12.0;
    for i in 0..12 {
        let a = -x + fin * i as f32;
        m.b([a + 0.008, a + fin - 0.008], [0.1, h], [-z, z], WHITE);
    }
    for y in [0.14, h - 0.08] {
        m.b([-x, x], [y, y + 0.04], [-z * 0.4, z * 0.4], WHITE);
    }
    for s in [-1.0, 1.0] {
        m.cyl([s * (x - 0.05), 0.0], [0.0, 0.14], 0.012, 8, METAL);
    }
}

pub fn fireplace(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    let jamb = 0.22;
    m.b([-x, x], [0.0, 0.05], [-z, z], DARK);
    for s in [-1.0, 1.0] {
        let a = [s * (x - 0.05), s * (x - 0.05 - jamb)];
        m.b([a[0].min(a[1]), a[0].max(a[1])], [0.05, h - 0.06], [-z, z - 0.08], CREAM);
    }
    let inner = x - 0.05 - jamb;
    m.b([-inner, inner], [0.75, h - 0.06], [-z, z - 0.08], CREAM);
    m.b([-inner, inner], [0.05, 0.75], [-z, -z + 0.03], SCREEN);
    m.b([-x, x], [h - 0.06, h], [-z, z - 0.04], WOOD);
    for deg in [-18.0, 18.0] {
        m.turned([0.0, 0.0], [0.05, 0.13], [inner * 1.3, 0.08], deg, WOOD_DARK);
    }
    m.cone([0.0, 0.0], [0.12, 0.45], [0.13, 0.0], 8, MUSTARD);
}

// Decor

pub fn rug(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    m.b([-x, x], [0.0, h * 0.7], [-z, z], RED);
    m.b([-x + 0.12, x - 0.12], [h * 0.7, h * 0.85], [-z + 0.12, z - 0.12], CREAM);
    m.b([-x + 0.25, x - 0.25], [h * 0.85, h], [-z + 0.25, z - 0.25], TERRA);
}

pub fn floor_mirror(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    // Leans back against a wall.
    m.slant([-x, x, z - 0.04, z], 0.0, [-x, x, -z, -z + 0.04], h, WOOD);
    let back = |t: f32| z - 0.04 - (d - 0.04) * t;
    let (a, b) = (0.03, 0.97);
    m.slant(
        [-x + 0.04, x - 0.04, back(a) + 0.04, back(a) + 0.043],
        h * a,
        [-x + 0.04, x - 0.04, back(b) + 0.04, back(b) + 0.043],
        h * b,
        GLASS,
    );
}

pub fn coat_stand(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    for deg in [0.0, 90.0] {
        m.turned([0.0, 0.0], [0.0, 0.04], [w, 0.05], deg, WOOD_DARK);
    }
    m.cyl([0.0, 0.0], [0.04, h], 0.025, 8, WOOD_DARK);
    for (tx, tz) in [(-x, 0.0), (x, 0.0), (0.0, -z), (0.0, z)] {
        m.rod(p(0.0, h - 0.2, 0.0), p(tx * 0.8, h - 0.07, tz * 0.8), 0.012, 0.012, 8, WOOD);
    }
    // A coat on one hook.
    m.slant([x * 0.25, x * 0.9, -0.1, 0.1], h - 0.95, [x * 0.55, x * 0.75, -0.04, 0.04], h - 0.1, BLUE);
}

pub fn laundry_basket(m: &mut M, [w, h, _]: S) {
    let r = w / 2.0;
    m.cone([0.0, 0.0], [0.0, h - 0.08], [r * 0.75, r * 0.95], 12, WOOD_LIGHT);
    m.cyl([0.0, 0.0], [h - 0.08, h - 0.05], r, 12, WOOD);
    m.ball([0.0, h - 0.06, 0.0], [r * 0.85, 0.06, r * 0.85], BLUE_LIGHT);
}

pub fn waste_bin(m: &mut M, [w, h, _]: S) {
    let r = w / 2.0;
    m.cone([0.0, 0.0], [0.0, h - 0.06], [r * 0.8, r * 0.95], 12, GREY);
    m.cyl([0.0, 0.0], [h - 0.06, h - 0.03], r, 12, DARK);
    m.cone([0.0, 0.0], [h - 0.03, h], [r * 0.9, r * 0.4], 12, DARK);
}

pub fn screen_divider(m: &mut M, [w, h, d]: S) {
    let t = 0.03;
    let span = w / 3.0;
    let deg = ((d - t) / span).atan().to_degrees();
    let len = span.hypot(d - t);
    for (i, turn) in [(-1.0, deg), (0.0, -deg), (1.0, deg)] {
        let at = [i * span, 0.0];
        m.turned(at, [0.12, h], [len - 0.02, t * 0.6], turn, CREAM);
        let (s, c) = turn.to_radians().sin_cos();
        for e in [-1.0, 1.0] {
            let half = e * (len / 2.0 - 0.02);
            m.turned([at[0] + half * c, -half * s], [0.0, h], [0.03, t], turn, WOOD_DARK);
        }
    }
}

pub fn aquarium(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    let base = 0.7;
    m.b([-x, x], [0.0, base], [-z, z], WOOD_DARK);
    m.b([-x + 0.02, x - 0.02], [base, base + 0.05], [-z + 0.02, z - 0.02], CREAM);
    m.b([-x + 0.02, x - 0.02], [base + 0.05, h - 0.09], [-z + 0.02, z - 0.02], WATER);
    for cx in [-x + 0.02, x - 0.02] {
        for cz in [-z + 0.02, z - 0.02] {
            m.b([cx - 0.008, cx + 0.008], [base, h - 0.04], [cz - 0.008, cz + 0.008], DARK);
        }
    }
    m.b([-x, x], [h - 0.04, h], [-z, z], DARK);
}

pub fn pet_bed(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    m.b([-x, x], [0.0, h * 0.3], [-z, z], BLUE);
    m.b([-x, x], [h * 0.3, h], [-z, -z + 0.1], BLUE);
    for s in [-1.0, 1.0] {
        let a = [s * x, s * (x - 0.1)];
        m.b([a[0].min(a[1]), a[0].max(a[1])], [h * 0.3, h * 0.8], [-z + 0.1, z], BLUE);
    }
    m.ball([0.0, h * 0.38, 0.04], [x - 0.11, h * 0.18, z - 0.13], CREAM);
}

pub fn bicycle(m: &mut M, [w, h, d]: S) {
    let x = w / 2.0;
    let r = 0.33;
    let (rear, front) = (p(-x + r, r, 0.0), p(x - r, r, 0.0));
    for c in [rear, front] {
        // Tyre as a ring of rods.
        let at = |i: usize| {
            let (s, co) = (i as f32 * std::f32::consts::TAU / 12.0).sin_cos();
            c + p(co, s, 0.0) * (r - 0.018)
        };
        for i in 0..12 {
            m.rod(at(i), at(i + 1), 0.018, 0.018, 4, DARK);
        }
        for i in 0..2 {
            m.rod(at(i * 3), at(i * 3 + 6), 0.004, 0.004, 4, METAL);
        }
    }
    let crank = p(-0.08, 0.3, 0.0);
    let seat = p(-0.22, 0.78, 0.0);
    let head = p(x - r - 0.17, 0.78, 0.0);
    for (a, b) in [(rear, crank), (rear, seat), (crank, seat), (seat, head), (crank, head), (head, front)] {
        m.rod(a, b, 0.022, 0.022, 4, RED);
    }
    m.rod(seat, p(-0.25, 0.88, 0.0), 0.012, 0.012, 4, METAL);
    m.b([-0.37, -0.17], [0.87, 0.91], [-0.06, 0.06], DARK);
    m.rod(head, p(head.x - 0.04, h - 0.02, 0.0), 0.015, 0.015, 4, METAL);
    m.b([head.x - 0.07, head.x - 0.02], [h - 0.04, h], [-d / 2.0, d / 2.0], DARK);
    m.rod(p(crank.x, crank.y, -0.09), p(crank.x, crank.y, 0.09), 0.05, 0.05, 6, METAL);
}

pub fn exercise_mat(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    m.b([-x, x - 0.1], [0.0, h * 0.2], [-z, z], SAGE);
    // Rolled end.
    m.rod(p(x - h / 2.0 - 0.02, h / 2.0, -z), p(x - h / 2.0 - 0.02, h / 2.0, z), h / 2.0, h / 2.0, 12, SAGE);
    m.b([x - 0.12, x], [0.0, h * 0.2], [-z, z], SAGE);
}

pub fn treadmill(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    m.b([-x, x], [0.0, 0.18], [-z + 0.1, z], GREY);
    m.b([-x + 0.1, x - 0.1], [0.18, 0.2], [-z + 0.4, z - 0.05], DARK);
    m.b([-x, x], [0.0, 0.25], [-z, -z + 0.4], DARK);
    for s in [-1.0, 1.0] {
        let a = s * (x - 0.04);
        m.rod(p(a, 0.2, -z + 0.3), p(a, h - 0.12, -z + 0.12), 0.03, 0.03, 8, METAL);
        m.rod(p(a, h - 0.3, -z + 0.16), p(a, h - 0.3, -z + 0.75), 0.022, 0.022, 8, DARK);
    }
    m.slant([-x, x, -z + 0.08, -z + 0.2], h - 0.18, [-x, x, -z, -z + 0.08], h, DARK);
}
