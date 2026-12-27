//! Wavefront OBJ with an optional MTL. Textures are ignored; `Kd` is used as written.

use std::cell::Cell;
use std::collections::HashMap;
use std::path::Path;

use glam::Vec3;

use crate::{Extras, Soup};

const COLOR: [f32; 3] = [0.75, 0.75, 0.75];

pub(crate) fn load(bytes: &[u8], extras: &Extras, soup: &mut Soup) -> Result<(), String> {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_start_matches('\u{feff}');
    let mut mtl_files = extras.files.iter().filter(|(n, _)| n.to_lowercase().ends_with(".mtl"));
    // A lone .mtl is used even if its name differs from the one the OBJ asks for.
    let only_mtl = match (mtl_files.next(), mtl_files.next()) {
        (Some((_, b)), None) => Some(b.as_slice()),
        _ => None,
    };
    let missing = Cell::new(false);
    let options = tobj::LoadOptions {
        single_index: true,
        triangulate: true,
        ignore_points: true,
        ignore_lines: true,
    };
    let material_loader = |path: &Path| match extras.find(&path.to_string_lossy()).or(only_mtl) {
        Some(mut mtl) => tobj::load_mtl_buf(&mut mtl),
        None => {
            missing.set(true);
            Ok((Vec::new(), HashMap::new()))
        }
    };
    let (models, materials) = tobj::load_obj_buf(&mut text.as_bytes(), &options, material_loader)
        .map_err(|e| format!("Could not read the OBJ file: {e}"))?;
    let materials = materials.unwrap_or_else(|_| {
        soup.warn("The material file (.mtl) could not be read: default colour used");
        Vec::new()
    });
    if missing.get() || materials.is_empty() {
        soup.warn("No material file (.mtl) found: default colour used");
    }
    for model in models {
        let mesh = model.mesh;
        let color = mesh
            .material_id
            .and_then(|i| materials.get(i))
            .and_then(|m| m.diffuse)
            .unwrap_or(COLOR);
        for tri in mesh.indices.as_chunks::<3>().0 {
            let point = |i: u32| {
                let p = mesh.positions.get(i as usize * 3..i as usize * 3 + 3)?;
                Some(Vec3::new(p[0], p[1], p[2]))
            };
            if let (Some(a), Some(b), Some(c)) = (point(tri[0]), point(tri[1]), point(tri[2])) {
                soup.push([a, b, c], color);
            }
        }
    }
    Ok(())
}
