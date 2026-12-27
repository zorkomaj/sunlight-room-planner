//! The catalogue's preview pictures: one sprite sheet per source, a square cell per model.

use std::error::Error;
use std::fs;
use std::path::Path;

use glam::Vec3;
use serde_json::{Value, json};
use sunroom_scene::Mesh;

use crate::{content_hash, sheet};

const COLUMNS: usize = 10;
/// A sheet larger than this is drawn again with smaller cells.
const MAX_BYTES: usize = 1_200_000;
/// Pixels rendered per pixel written, each way.
const SUPER: usize = 2;

/// Writes `<id>.thumbs.png` with one cell per model, in order, and returns its index entry.
pub fn write(out: &Path, id: &str, models: &[(Mesh, [f32; 3])]) -> Result<Value, Box<dyn Error>> {
    let file = format!("{id}.thumbs.png");
    let mut cell = 80;
    let mut bytes = encode(models, cell)?;
    if bytes.len() > MAX_BYTES {
        cell = 64;
        bytes = encode(models, cell)?;
    }
    fs::write(out.join(&file), &bytes)?;
    println!("{file}: {} cells of {cell} px, {} bytes", models.len(), bytes.len());
    Ok(json!({ "file": file, "cell": cell, "cols": COLUMNS, "hash": content_hash(&bytes) }))
}

fn encode(models: &[(Mesh, [f32; 3])], cell: usize) -> Result<Vec<u8>, Box<dyn Error>> {
    let (width, height) = (COLUMNS * cell, models.len().div_ceil(COLUMNS).max(1) * cell);
    let mut image = vec![[0u8; 4]; width * height];
    let side = cell * SUPER;
    for (i, (mesh, size)) in models.iter().enumerate() {
        let big = sheet::rasterise(mesh, Vec3::from_array(*size), side, (side - 8 * SUPER) as f32);
        for y in 0..cell {
            for x in 0..cell {
                // Averaged over the covered samples only, so that edges keep their colour.
                let (mut sum, mut covered) = ([0u32; 3], 0);
                for (dx, dy) in (0..SUPER).flat_map(|dy| (0..SUPER).map(move |dx| (dx, dy))) {
                    if let Some(c) = big[(y * SUPER + dy) * side + x * SUPER + dx] {
                        sum = std::array::from_fn(|k| sum[k] + u32::from(c[k]));
                        covered += 1;
                    }
                }
                if covered > 0 {
                    let [r, g, b] = sum.map(|v| (v / covered) as u8);
                    let alpha = (covered * 255 / (SUPER * SUPER) as u32) as u8;
                    image[(i / COLUMNS * cell + y) * width + i % COLUMNS * cell + x] = [r, g, b, alpha];
                }
            }
        }
    }
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::High);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(image.as_flattened())?;
    writer.finish()?;
    Ok(bytes)
}
