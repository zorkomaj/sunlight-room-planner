//! Contact sheets: a small flat-shading rasteriser, so colours and shapes can be checked by eye.

use std::error::Error;
use std::fs;
use std::io::BufWriter;
use std::path::Path;

use glam::{Mat3, Vec3};
use sunroom_scene::Mesh;

const COLUMNS: usize = 6;
const ROWS: usize = 5;
const CELL: usize = 240;
/// Height kept free under each picture for the two text lines.
const TEXT: usize = 40;
const WIDTH: usize = COLUMNS * CELL;
const HEIGHT: usize = ROWS * CELL;

pub fn write(dir: &Path, id: &str, models: &[(Mesh, &str, [f32; 3])]) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(dir)?;
    for (page, chunk) in models.chunks(COLUMNS * ROWS).enumerate() {
        let mut image = vec![[200u8, 208, 216]; WIDTH * HEIGHT];
        for (i, (mesh, label, size)) in chunk.iter().enumerate() {
            let (x, y) = (i % COLUMNS * CELL, i / COLUMNS * CELL);
            draw(&mut image, x, y, mesh, Vec3::from_array(*size));
            text(&mut image, x, y + CELL - TEXT + 4, label);
            let size = format!("{:.2} x {:.2} x {:.2} M", size[0], size[1], size[2]);
            text(&mut image, x, y + CELL - TEXT + 22, &size);
            for k in 0..CELL {
                image[y * WIDTH + x + k] = [120; 3];
                image[(y + k) * WIDTH + x] = [120; 3];
            }
        }
        let file = BufWriter::new(fs::File::create(dir.join(format!("{id}-{}.png", page + 1)))?);
        let mut encoder = png::Encoder::new(file, WIDTH as u32, HEIGHT as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header()?.write_image_data(image.as_flattened())?;
    }
    Ok(())
}

/// Draws one model, fitted to the cell at (left, top).
fn draw(image: &mut [[u8; 3]], left: usize, top: usize, mesh: &Mesh, size: Vec3) {
    let side = CELL - TEXT;
    let picture = rasterise(mesh, size, side, (side - 12) as f32);
    for (i, c) in picture.iter().enumerate() {
        if let Some(c) = c {
            image[(top + i / side) * WIDTH + left + (CELL - side) / 2 + i % side] = *c;
        }
    }
}

/// A square picture `side` pixels wide of one model, its larger extent `room` pixels, flat
/// shaded and seen from above its +X +Z corner (front right). None is background.
pub fn rasterise(mesh: &Mesh, size: Vec3, side: usize, room: f32) -> Vec<Option<[u8; 3]>> {
    let view = Mat3::from_rotation_x(30f32.to_radians()) * Mat3::from_rotation_y((-35f32).to_radians());
    let points: Vec<Vec3> = mesh.positions.iter().map(|&p| view * (p * size)).collect();
    let points: Vec<Vec3> = mesh.indices.iter().map(|&i| points[i as usize]).collect();
    let (lo, hi) = points
        .iter()
        .fold((Vec3::MAX, Vec3::MIN), |(lo, hi), &p| (lo.min(p), hi.max(p)));
    let scale = room / (hi - lo).truncate().max_element().max(1e-6);
    let middle = (lo + hi) / 2.0;
    let centre = side as f32 / 2.0;
    let light = Vec3::new(0.3, 0.8, 0.55).normalize();
    let mut depth = vec![f32::MIN; side * side];
    let mut image = vec![None; side * side];
    for (i, tri) in points.as_chunks::<3>().0.iter().enumerate() {
        let mut normal = (tri[1] - tri[0]).cross(tri[2] - tri[0]).normalize_or_zero();
        // Both sides show, as in the app.
        if normal.z < 0.0 {
            normal = -normal;
        }
        let shade = 0.45 + 0.6 * normal.dot(light).max(0.0);
        let color = mesh.tri_colors[i].map(|c| (c * shade * 255.0).min(255.0) as u8);
        let [a, b, c] = tri.map(|p| {
            let p = p - middle;
            Vec3::new(centre + p.x * scale, centre - p.y * scale, p.z)
        });
        let edge = |p: Vec3, q: Vec3, x: f32, y: f32| (q.x - p.x) * (y - p.y) - (q.y - p.y) * (x - p.x);
        let area = edge(a, b, c.x, c.y);
        if area == 0.0 {
            continue;
        }
        let (min, max) = (a.min(b).min(c), a.max(b).max(c));
        for y in min.y.max(0.0) as usize..=(max.y as usize).min(side - 1) {
            for x in min.x.max(0.0) as usize..=(max.x as usize).min(side - 1) {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let w = [edge(b, c, px, py) / area, edge(c, a, px, py) / area, edge(a, b, px, py) / area];
                if w.iter().any(|&v| v < -1e-4) {
                    continue;
                }
                let z = w[0] * a.z + w[1] * b.z + w[2] * c.z;
                let at = y * side + x;
                if z > depth[at] {
                    depth[at] = z;
                    image[at] = Some(color);
                }
            }
        }
    }
    image
}

/// 5 x 7 glyphs, one byte per row, for what labels and sizes use.
const FONT: &[(char, [u8; 7])] = &[
    ('A', [14, 17, 17, 31, 17, 17, 17]), ('B', [30, 17, 17, 30, 17, 17, 30]), ('C', [14, 17, 16, 16, 16, 17, 14]),
    ('D', [30, 17, 17, 17, 17, 17, 30]), ('E', [31, 16, 16, 30, 16, 16, 31]), ('F', [31, 16, 16, 30, 16, 16, 16]),
    ('G', [14, 17, 16, 23, 17, 17, 15]), ('H', [17, 17, 17, 31, 17, 17, 17]), ('I', [14, 4, 4, 4, 4, 4, 14]),
    ('J', [7, 2, 2, 2, 2, 18, 12]), ('K', [17, 18, 20, 24, 20, 18, 17]), ('L', [16, 16, 16, 16, 16, 16, 31]),
    ('M', [17, 27, 21, 21, 17, 17, 17]), ('N', [17, 25, 21, 19, 17, 17, 17]), ('O', [14, 17, 17, 17, 17, 17, 14]),
    ('P', [30, 17, 17, 30, 16, 16, 16]), ('Q', [14, 17, 17, 17, 21, 18, 13]), ('R', [30, 17, 17, 30, 20, 18, 17]),
    ('S', [15, 16, 16, 14, 1, 1, 30]), ('T', [31, 4, 4, 4, 4, 4, 4]), ('U', [17, 17, 17, 17, 17, 17, 14]),
    ('V', [17, 17, 17, 17, 17, 10, 4]), ('W', [17, 17, 17, 21, 21, 21, 10]), ('X', [17, 17, 10, 4, 10, 17, 17]),
    ('Y', [17, 17, 10, 4, 4, 4, 4]), ('Z', [31, 1, 2, 4, 8, 16, 31]), ('0', [14, 17, 19, 21, 25, 17, 14]),
    ('1', [4, 12, 4, 4, 4, 4, 14]), ('2', [14, 17, 1, 2, 4, 8, 31]), ('3', [31, 2, 4, 2, 1, 17, 14]),
    ('4', [2, 6, 10, 18, 31, 2, 2]), ('5', [31, 16, 30, 1, 1, 17, 14]), ('6', [6, 8, 16, 30, 17, 17, 14]),
    ('7', [31, 1, 2, 4, 8, 8, 8]), ('8', [14, 17, 17, 14, 17, 17, 14]), ('9', [14, 17, 17, 15, 1, 2, 12]),
    ('.', [0, 0, 0, 0, 0, 12, 12]), (',', [0, 0, 0, 0, 12, 4, 8]), ('-', [0, 0, 0, 31, 0, 0, 0]),
    ('(', [2, 4, 8, 8, 8, 4, 2]), (')', [8, 4, 2, 2, 2, 4, 8]),
];

/// One line of text centred in the cell starting at `left`.
fn text(image: &mut [[u8; 3]], left: usize, top: usize, line: &str) {
    // Twice the size where it fits.
    let zoom = if line.len() * 12 <= CELL { 2 } else { 1 };
    let width = (line.len() * 6 * zoom).min(CELL);
    let start = left + (CELL - width) / 2;
    for (i, c) in line.chars().take(CELL / (6 * zoom)).enumerate() {
        let Some((_, rows)) = FONT.iter().find(|(g, _)| *g == c.to_ascii_uppercase()) else {
            continue;
        };
        for y in 0..7 * zoom {
            for x in 0..5 * zoom {
                if rows[y / zoom] & (16 >> (x / zoom)) != 0 {
                    image[(top + y) * WIDTH + start + i * 6 * zoom + x] = [20; 3];
                }
            }
        }
    }
}
