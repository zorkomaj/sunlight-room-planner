//! Basic shapes, tables, seating, beds and storage.
//! Each model fills x in [-w/2, w/2], y in [0, h], z in [-d/2, d/2]; the front is +z.

use crate::builder::*;

type S = [f32; 3];

// Basic shapes

pub fn cube(m: &mut M, [w, h, d]: S) {
    m.b([-w / 2.0, w / 2.0], [0.0, h], [-d / 2.0, d / 2.0], CREAM);
}

pub fn cylinder(m: &mut M, [w, h, _]: S) {
    m.cyl([0.0, 0.0], [0.0, h], w / 2.0, 16, CREAM);
}

pub fn sphere(m: &mut M, [w, h, d]: S) {
    m.ball([0.0, h / 2.0, 0.0], [w / 2.0, h / 2.0, d / 2.0], CREAM);
}

pub fn wedge(m: &mut M, [w, h, d]: S) {
    m.extrude_x([-w / 2.0, w / 2.0], &[(-d / 2.0, 0.0), (d / 2.0, 0.0), (-d / 2.0, h)], CREAM);
}

// Tables and desks

/// Top slab on four legs.
fn table(m: &mut M, [w, h, d]: S, top: f32, leg: f32, color: Color) {
    m.b([-w / 2.0, w / 2.0], [h - top, h], [-d / 2.0, d / 2.0], color);
    m.legs(w - 0.08, d - 0.08, 0.0, h - top, leg, WOOD_DARK);
}

pub fn office_desk(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    m.b([-x, x], [h - 0.03, h], [-z, z], WOOD_LIGHT);
    for s in [-1.0, 1.0] {
        let c = s * (x - 0.02);
        m.b([c - 0.02, c + 0.02], [0.0, h - 0.03], [-z + 0.04, z - 0.04], WHITE);
    }
    m.b([x - 0.45, x - 0.04], [0.15, h - 0.03], [-z + 0.04, z - 0.04], WHITE);
    m.b([-x + 0.04, x - 0.45], [0.35, h - 0.1], [-z + 0.04, -z + 0.06], GREY);
}

pub fn standing_desk(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    m.b([-x, x], [h - 0.04, h], [-z, z], WOOD);
    for s in [-1.0, 1.0] {
        let c = s * (x - 0.15);
        m.b([c - 0.04, c + 0.04], [0.04, h - 0.04], [-0.03, 0.03], METAL);
        m.b([c - 0.05, c + 0.05], [0.0, 0.04], [-z, z], DARK);
    }
    m.b([-x + 0.15, x - 0.15], [h - 0.1, h - 0.04], [-0.02, 0.02], DARK);
}

pub fn corner_desk(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    m.b([-x, x], [h - 0.03, h], [-z, -z + 0.65], WOOD_LIGHT);
    m.b([-x, -x + 0.65], [h - 0.03, h], [-z + 0.65, z], WOOD_LIGHT);
    for [px, pz] in [[-x, -z], [x - 0.06, -z], [x - 0.06, -z + 0.59], [-x, z - 0.06], [-x + 0.59, z - 0.06]] {
        m.b([px, px + 0.06], [0.0, h - 0.03], [pz, pz + 0.06], DARK);
    }
}

pub fn dining_table(m: &mut M, s: S) {
    table(m, s, 0.04, 0.07, WOOD);
}

pub fn round_table(m: &mut M, [w, h, _]: S) {
    m.cyl([0.0, 0.0], [h - 0.04, h], w / 2.0, 16, WOOD);
    m.cone([0.0, 0.0], [0.03, h - 0.04], [0.08, 0.05], 8, WOOD_DARK);
    m.cyl([0.0, 0.0], [0.0, 0.03], w * 0.28, 12, WOOD_DARK);
}

pub fn coffee_table(m: &mut M, [w, h, d]: S) {
    table(m, [w, h, d], 0.05, 0.05, WOOD);
    m.b([-w / 2.0 + 0.06, w / 2.0 - 0.06], [0.14, 0.16], [-d / 2.0 + 0.06, d / 2.0 - 0.06], WOOD_LIGHT);
}

pub fn side_table(m: &mut M, [w, h, _]: S) {
    m.cyl([0.0, 0.0], [h - 0.03, h], w / 2.0, 12, WOOD_LIGHT);
    for i in 0..3 {
        let (s, c) = (i as f32 * 2.094).sin_cos();
        m.rod(p(s * w * 0.42, 0.0, c * w * 0.42), p(s * 0.08, h - 0.02, c * 0.08), 0.012, 0.02, 8, WOOD_DARK);
    }
}

pub fn console_table(m: &mut M, [w, h, d]: S) {
    table(m, [w, h, d], 0.03, 0.04, WOOD_DARK);
    m.b([-w / 2.0 + 0.06, w / 2.0 - 0.06], [h - 0.15, h - 0.03], [-d / 2.0 + 0.05, d / 2.0 - 0.05], WOOD);
}

pub fn workbench(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    let top = h - 0.55;
    m.b([-x, x], [top - 0.07, top], [-z, z], WOOD);
    m.legs(w - 0.1, d - 0.1, 0.0, top - 0.07, 0.08, DARK);
    m.b([-x + 0.08, x - 0.08], [0.2, 0.24], [-z + 0.08, z - 0.08], GREY);
    // Tool board at the back.
    m.b([-x, x], [top, h], [-z, -z + 0.03], WOOD_LIGHT);
    m.b([-x + 0.1, x * 0.2], [h - 0.15, h - 0.11], [-z + 0.03, -z + 0.08], RED);
    m.b([x * 0.4, x - 0.1], [h - 0.4, h - 0.1], [-z + 0.03, -z + 0.06], METAL);
}

pub fn picnic_table(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    m.b([-x, x], [h - 0.05, h], [-0.38, 0.38], WOOD);
    for s in [-1.0, 1.0] {
        m.b([-x, x], [0.42, 0.46], [s * (z - 0.25), s * z].map_sorted(), WOOD);
        let px = s * (x - 0.2);
        m.b([px - 0.04, px + 0.04], [0.36, 0.42], [-z + 0.05, z - 0.05], WOOD_DARK);
        for t in [-1.0, 1.0] {
            m.rod(p(px, 0.02, t * 0.55), p(px, h - 0.05, t * 0.22), 0.04, 0.04, 8, WOOD_DARK);
        }
    }
}

/// Orders a pair of bounds built from a mirrored side.
trait Sorted {
    fn map_sorted(self) -> Self;
}

impl Sorted for [f32; 2] {
    fn map_sorted(self) -> Self {
        [self[0].min(self[1]), self[0].max(self[1])]
    }
}

// Seating

pub fn dining_chair(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    m.legs(w, d, 0.0, 0.43, 0.04, WOOD_DARK);
    m.b([-x, x], [0.43, 0.47], [-z, z], WOOD);
    for s in [-1.0, 1.0] {
        m.b([s * x, s * (x - 0.04)].map_sorted(), [0.47, h], [-z, -z + 0.04], WOOD_DARK);
    }
    m.b([-x + 0.04, x - 0.04], [h - 0.18, h - 0.02], [-z + 0.005, -z + 0.03], WOOD);
}

pub fn office_chair(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    for deg in [0.0, 60.0, 120.0] {
        m.turned([0.0, 0.0], [0.05, 0.09], [w * 0.98, 0.05], deg, DARK);
    }
    for i in 0..6 {
        let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
        m.cyl([c * x * 0.9, s * x * 0.9], [0.0, 0.06], 0.03, 8, DARK);
    }
    m.cyl([0.0, 0.0], [0.08, 0.44], 0.035, 8, METAL);
    m.b([-x * 0.8, x * 0.8], [0.44, 0.52], [-z * 0.7, z * 0.85], BLUE);
    m.slant([-x * 0.7, x * 0.7, -z * 0.82, -z * 0.66], 0.6, [-x * 0.6, x * 0.6, -z, -z * 0.84], h, BLUE);
    m.b([-0.04, 0.04], [0.46, 0.66], [-z * 0.8, -z * 0.7], DARK);
    for s in [-1.0, 1.0] {
        m.b([s * x * 0.82, s * x * 0.96].map_sorted(), [0.66, 0.70], [-z * 0.4, z * 0.45], DARK);
        m.b([s * x * 0.82, s * x * 0.9].map_sorted(), [0.48, 0.66], [-0.03, 0.03], DARK);
    }
}

/// Upholstered seat with back, arms and `seats` cushions.
fn sofa(m: &mut M, [w, h, d]: S, seats: usize, color: Color, cushion: Color) {
    let (x, z) = (w / 2.0, d / 2.0);
    let arm = 0.18;
    m.legs(w - 0.04, d - 0.04, 0.0, 0.08, 0.06, WOOD_DARK);
    m.b([-x + arm, x - arm], [0.08, 0.3], [-z + 0.1, z], color);
    for s in [-1.0, 1.0] {
        m.b([s * x, s * (x - arm)].map_sorted(), [0.08, 0.62], [-z, z], color);
    }
    let back = [-x + arm, x - arm, -z, -z + 0.25];
    m.slant(back, 0.08, [back[0], back[1], -z, -z + 0.14], h, color);
    let each = (w - 2.0 * arm) / seats as f32;
    for i in 0..seats {
        let x0 = -x + arm + each * i as f32;
        m.b([x0 + 0.01, x0 + each - 0.01], [0.3, 0.45], [-z + 0.2, z - 0.02], cushion);
        m.slant(
            [x0 + 0.02, x0 + each - 0.02, -z + 0.21, -z + 0.38],
            0.45,
            [x0 + 0.04, x0 + each - 0.04, -z + 0.14, -z + 0.27],
            h - 0.04,
            cushion,
        );
    }
}

pub fn armchair(m: &mut M, s: S) {
    sofa(m, s, 1, TERRA, MUSTARD);
}

pub fn sofa_two(m: &mut M, s: S) {
    sofa(m, s, 2, SAGE, SAGE);
}

pub fn sofa_three(m: &mut M, s: S) {
    sofa(m, s, 3, BLUE, BLUE_LIGHT);
}

pub fn corner_sofa(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    let depth = 0.95;
    m.b([-x, x], [0.05, 0.3], [-z, -z + depth], GREY);
    m.b([-x, -x + depth], [0.05, 0.3], [-z + depth, z], GREY);
    m.legs(w, depth, -z + depth / 2.0, 0.05, 0.06, DARK);
    m.b([-x, -x + 0.06], [0.0, 0.05], [z - 0.06, z], DARK);
    m.b([-x, x], [0.3, h], [-z, -z + 0.22], GREY);
    m.b([-x, -x + 0.22], [0.3, h], [-z + 0.22, z], GREY);
    m.b([x - 0.18, x], [0.3, 0.62], [-z + 0.22, -z + depth], GREY);
    m.b([-x + 0.22, -x + depth], [0.3, 0.62], [z - 0.18, z], GREY);
    let run = (w - depth - 0.18) / 2.0;
    for i in 0..2 {
        let a = -x + depth + run * i as f32;
        m.b([a + 0.01, a + run - 0.01], [0.3, 0.45], [-z + 0.22, -z + depth], CREAM);
    }
    m.b([-x + 0.22, -x + depth - 0.01], [0.3, 0.45], [-z + 0.22, -z + depth], CREAM);
    m.b([-x + 0.22, -x + depth], [0.3, 0.45], [-z + depth + 0.02, z - 0.18], CREAM);
}

pub fn stool(m: &mut M, [w, h, d]: S) {
    m.cyl([0.0, 0.0], [h - 0.05, h], w / 2.0, 12, WOOD);
    m.legs(w * 0.8, d * 0.8, 0.0, h - 0.05, 0.035, WOOD_DARK);
}

pub fn bar_stool(m: &mut M, [w, h, _]: S) {
    m.cyl([0.0, 0.0], [h - 0.08, h], w * 0.45, 12, RED);
    m.cyl([0.0, 0.0], [0.03, h - 0.08], 0.035, 8, METAL);
    m.cyl([0.0, 0.0], [0.0, 0.03], w / 2.0, 16, METAL);
    m.cyl([0.0, 0.0], [0.28, 0.31], w * 0.36, 12, METAL);
}

pub fn bench(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    for s in [-1.0, 0.0, 1.0] {
        let c = s * (d / 3.0);
        m.b([-x, x], [h - 0.05, h], [c - z / 3.0 + 0.008, c + z / 3.0 - 0.008], WOOD_LIGHT);
    }
    for s in [-1.0, 1.0] {
        m.b([s * (x - 0.15), s * (x - 0.09)].map_sorted(), [0.0, h - 0.05], [-z + 0.02, z - 0.02], DARK);
    }
}

pub fn bean_bag(m: &mut M, [w, h, d]: S) {
    m.ball([0.0, h * 0.32, 0.0], [w / 2.0, h * 0.32, d / 2.0], MUSTARD);
    m.ball([0.0, h * 0.62, -d * 0.18], [w * 0.34, h * 0.38, d * 0.26], MUSTARD);
}

pub fn footstool(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    m.legs(w - 0.06, d - 0.06, 0.0, 0.12, 0.045, WOOD_DARK);
    m.b([-x, x], [0.12, h - 0.08], [-z, z], TERRA);
    m.slant([-x, x, -z, z], h - 0.08, [-x + 0.06, x - 0.06, -z + 0.06, z - 0.06], h, TERRA);
}

// Beds

/// Mattress, duvet and pillows lying between z0 (head) and z1 (foot), base at `y`.
fn bedding(m: &mut M, x: f32, [z0, z1]: [f32; 2], y: f32, pillows: usize, color: Color) {
    m.b([-x, x], [y, y + 0.2], [z0, z1], WHITE);
    m.b([-x - 0.005, x + 0.005], [y + 0.12, y + 0.23], [z0 + 0.6, z1 + 0.005], color);
    let each = 2.0 * x / pillows as f32;
    for i in 0..pillows {
        let a = -x + each * i as f32;
        m.slant(
            [a + 0.07, a + each - 0.07, z0 + 0.08, z0 + 0.48],
            y + 0.2,
            [a + 0.12, a + each - 0.12, z0 + 0.13, z0 + 0.43],
            y + 0.32,
            CREAM,
        );
    }
}

fn bed(m: &mut M, [w, h, d]: S, pillows: usize, color: Color) {
    let (x, z) = (w / 2.0, d / 2.0);
    m.b([-x, x], [0.0, h], [-z, -z + 0.07], WOOD);
    m.legs(w, d - 0.07, 0.035, 0.1, 0.07, WOOD_DARK);
    m.b([-x, x], [0.1, 0.3], [-z + 0.07, z], WOOD);
    bedding(m, x - 0.03, [-z + 0.07, z - 0.03], 0.3, pillows, color);
}

pub fn single_bed(m: &mut M, s: S) {
    bed(m, s, 1, BLUE_LIGHT);
}

pub fn double_bed(m: &mut M, s: S) {
    bed(m, s, 2, SAGE);
}

pub fn king_bed(m: &mut M, s: S) {
    bed(m, s, 2, TERRA);
}

pub fn bunk_bed(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    m.legs(w, d, 0.0, h, 0.07, WOOD);
    for (y, color) in [(0.2, BLUE_LIGHT), (1.15, MUSTARD)] {
        m.b([-x + 0.02, x - 0.02], [y, y + 0.12], [-z + 0.02, z - 0.02], WOOD);
        bedding(m, x - 0.07, [-z + 0.07, z - 0.07], y + 0.08, 1, color);
    }
    for s in [-1.0, 1.0] {
        m.b([-x + 0.07, x - 0.07], [h - 0.1, h - 0.04], [s * z, s * (z - 0.03)].map_sorted(), WOOD);
    }
    m.b([-x, -x + 0.03], [h - 0.1, h - 0.04], [-z + 0.07, z - 0.07], WOOD);
    m.b([x - 0.03, x], [h - 0.1, h - 0.04], [-z + 0.07, z - 0.55], WOOD);
    // Ladder near the foot.
    for i in 1..6 {
        let y = i as f32 * 0.22;
        m.b([x - 0.03, x], [y, y + 0.03], [z - 0.45, z - 0.07], WOOD_DARK);
    }
    m.b([x - 0.04, x], [0.0, h - 0.04], [z - 0.49, z - 0.45], WOOD_DARK);
}

pub fn cot(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    m.legs(w, d, 0.0, h, 0.05, WHITE);
    m.b([-x + 0.02, x - 0.02], [0.3, 0.36], [-z + 0.02, z - 0.02], WHITE);
    m.b([-x + 0.05, x - 0.05], [0.36, 0.46], [-z + 0.05, z - 0.05], BLUE_LIGHT);
    for y in [h - 0.09, 0.3] {
        for s in [-1.0, 1.0] {
            m.b([s * x, s * (x - 0.03)].map_sorted(), [y, y + 0.05], [-z + 0.05, z - 0.05], WHITE);
            m.b([-x + 0.05, x - 0.05], [y, y + 0.05], [s * z, s * (z - 0.03)].map_sorted(), WHITE);
        }
    }
    for i in 1..10 {
        let c = -z + d * i as f32 / 10.0;
        for s in [-1.0, 1.0] {
            m.b([s * (x - 0.008), s * (x - 0.024)].map_sorted(), [0.35, h - 0.09], [c - 0.01, c + 0.01], WHITE);
        }
    }
    for i in 1..5 {
        let c = -x + w * i as f32 / 5.0;
        for s in [-1.0, 1.0] {
            m.b([c - 0.01, c + 0.01], [0.35, h - 0.09], [s * (z - 0.008), s * (z - 0.024)].map_sorted(), WHITE);
        }
    }
}

// Storage

/// Carcass with drawer or door fronts in a cols x rows grid, on a plinth of height `base`.
pub fn fronts(m: &mut M, [w, h, d]: S, base: f32, [cols, rows]: [usize; 2], body: Color, front: Color) {
    let (x, z) = (w / 2.0, d / 2.0);
    if base > 0.0 {
        m.b([-x + 0.03, x - 0.03], [0.0, base], [-z + 0.03, z - 0.05], DARK);
    }
    m.b([-x, x], [base, h], [-z, z - 0.03], body);
    let (cw, rh) = (w / cols as f32, (h - base) / rows as f32);
    for i in 0..cols {
        for j in 0..rows {
            let (a, b) = (-x + cw * i as f32, base + rh * j as f32);
            m.b([a + 0.008, a + cw - 0.008], [b + 0.008, b + rh - 0.008], [z - 0.03, z - 0.012], front);
            // Handles: bars on drawers, sticks by the meeting edge on doors.
            if rh > cw {
                let hx = if i % 2 == 0 { a + cw - 0.05 } else { a + 0.035 };
                m.b([hx, hx + 0.015], [b + rh * 0.42, b + rh * 0.58], [z - 0.012, z], METAL);
            } else {
                m.b([a + cw * 0.35, a + cw * 0.65], [b + rh * 0.62, b + rh * 0.62 + 0.015], [z - 0.012, z], METAL);
            }
        }
    }
}

/// Open shelving with a back panel and rows of books.
fn shelving(m: &mut M, [w, h, d]: S, shelves: usize) {
    let (x, z) = (w / 2.0, d / 2.0);
    for s in [-1.0, 1.0] {
        m.b([s * x, s * (x - 0.025)].map_sorted(), [0.0, h], [-z, z], WOOD);
    }
    m.b([-x + 0.025, x - 0.025], [0.0, h], [-z, -z + 0.015], WOOD_LIGHT);
    let gap = (h - 0.03) / shelves as f32;
    let colors = [RED, BLUE, SAGE, MUSTARD, CREAM, TERRA];
    for i in 0..=shelves {
        let y = gap * i as f32;
        m.b([-x + 0.025, x - 0.025], [y, y + 0.03], [-z + 0.015, z], WOOD);
        if i < shelves {
            let mut a = -x + 0.04 + 0.07 * (i % 3) as f32;
            for k in 0..3 {
                let bw = w * (0.09 + 0.04 * ((i + k) % 3) as f32);
                let bh = gap * (0.55 + 0.1 * ((i + 2 * k) % 3) as f32);
                m.b([a, a + bw], [y + 0.03, y + 0.03 + bh], [-z + 0.04, z - 0.05], colors[(i + k * 2) % 6]);
                a += bw + w * 0.05;
            }
        }
    }
}

pub fn bookshelf_tall(m: &mut M, s: S) {
    shelving(m, s, 5);
}

pub fn bookshelf_low(m: &mut M, s: S) {
    shelving(m, s, 2);
}

pub fn wardrobe(m: &mut M, s: S) {
    fronts(m, s, 0.08, [2, 1], WOOD_LIGHT, WHITE);
}

pub fn chest_of_drawers(m: &mut M, s: S) {
    fronts(m, s, 0.08, [1, 4], WOOD, WOOD_LIGHT);
}

pub fn nightstand(m: &mut M, [w, h, d]: S) {
    m.legs(w - 0.04, d - 0.04, 0.0, 0.15, 0.035, WOOD_DARK);
    let (x, z) = (w / 2.0, d / 2.0);
    m.b([-x, x], [0.15, h], [-z, z - 0.02], WOOD);
    m.b([-x + 0.02, x - 0.02], [h - 0.18, h - 0.03], [z - 0.02, z - 0.008], WOOD_LIGHT);
    m.b([-0.04, 0.04], [h - 0.11, h - 0.09], [z - 0.008, z], METAL);
}

pub fn sideboard(m: &mut M, [w, h, d]: S) {
    let leg = 0.18;
    m.legs(w - 0.1, d - 0.1, 0.0, leg, 0.04, WOOD_DARK);
    let (x, z) = (w / 2.0, d / 2.0);
    m.b([-x, x], [leg, h], [-z, z - 0.02], WOOD);
    for i in 0..4 {
        let a = -x + w / 4.0 * i as f32;
        m.b([a + 0.01, a + w / 4.0 - 0.01], [leg + 0.02, h - 0.03], [z - 0.02, z - 0.008], WOOD_LIGHT);
        m.b([a + w / 8.0 - 0.01, a + w / 8.0 + 0.01], [h - 0.16, h - 0.1], [z - 0.008, z], METAL);
    }
}

pub fn tv_stand(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    m.legs(w - 0.1, d - 0.08, 0.0, 0.1, 0.04, DARK);
    m.b([-x, x], [h - 0.03, h], [-z, z], WOOD);
    m.b([-x, x], [0.1, 0.13], [-z, z], WOOD);
    for a in [-x, -x / 3.0 - 0.015, x / 3.0 - 0.015, x - 0.03] {
        m.b([a, a + 0.03], [0.13, h - 0.03], [-z, z], WOOD);
    }
    m.b([-x + 0.03, -x / 3.0 - 0.015], [0.13, h - 0.03], [z - 0.03, z - 0.01], WHITE);
    m.b([x / 3.0 + 0.015, x - 0.03], [0.13, h - 0.03], [z - 0.03, z - 0.01], WHITE);
}

pub fn wall_shelf(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    let top = h * 0.75;
    m.b([-x, x], [top - 0.035, top], [-z, z], WOOD_LIGHT);
    for s in [-1.0, 1.0] {
        let a = [s * (x - 0.12), s * (x - 0.1)].map_sorted();
        m.extrude_x(a, &[(-z, 0.0), (-z, top - 0.035), (z * 0.6, top - 0.035)], DARK);
    }
    m.b([-x * 0.5, -x * 0.2], [top, h], [-z + 0.03, z - 0.05], BLUE);
    m.cone([x * 0.45, 0.0], [top, h - 0.01], [0.05, 0.07], 8, TERRA);
}

pub fn shoe_rack(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    for s in [-1.0, 1.0] {
        m.b([s * x, s * (x - 0.025)].map_sorted(), [0.0, h], [-z, z], WOOD_DARK);
    }
    for (i, y) in [0.08, h / 2.0, h - 0.05].into_iter().enumerate() {
        for c in [-z * 0.6, 0.0, z * 0.6] {
            m.b([-x + 0.025, x - 0.025], [y, y + 0.02], [c - 0.03, c + 0.03], WOOD_LIGHT);
        }
        if i < 2 {
            for k in 0..2 {
                let a = -x + 0.08 + 0.13 * k as f32 + 0.25 * i as f32;
                m.slant([a, a + 0.1, -z + 0.03, z - 0.03], y + 0.02, [a, a + 0.1, -z + 0.03, 0.0], y + 0.11, DARK);
            }
        }
    }
}

pub fn filing_cabinet(m: &mut M, s: S) {
    fronts(m, s, 0.03, [1, 3], GREY, METAL);
}

pub fn storage_box(m: &mut M, [w, h, d]: S) {
    let (x, z) = (w / 2.0, d / 2.0);
    m.slant([-x + 0.04, x - 0.04, -z + 0.04, z - 0.04], 0.0, [-x + 0.015, x - 0.015, -z + 0.015, z - 0.015], h - 0.05, SAGE);
    m.b([-x, x], [h - 0.05, h], [-z, z], CREAM);
}
