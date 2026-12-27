//! Turns 3D model files held in memory into the planner's [`Mesh`](sunroom_scene::Mesh).
//!
//! Triangle colours are display-ready sRGB (never linearised).

pub mod baked;
mod gltf_file;
mod obj;
mod stl;
#[cfg(test)]
mod tests;

pub use baked::{decode_mesh, encode_mesh};
use glam::{DVec3, Vec3};
use sunroom_scene::{Mesh, TAG_OBJECT};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Glb,
    Gltf,
    Obj,
    Stl,
}

/// Extra files that belong to the main file, by (lowercased) file name:
/// .mtl for OBJ, .bin and images for .gltf, a .png atlas.
pub struct Extras<'a> {
    pub files: &'a [(String, Vec<u8>)],
}

impl<'a> Extras<'a> {
    /// Looks a referenced path up by its file name, ignoring case and folders.
    fn find(&self, path: &str) -> Option<&'a [u8]> {
        let wanted = base_name(path);
        self.files.iter().find(|(n, _)| base_name(n) == wanted).map(|(_, b)| b.as_slice())
    }
}

fn base_name(path: &str) -> String {
    path.rsplit(['/', '\\']).next().unwrap_or(path).to_lowercase()
}

#[derive(Debug)]
pub struct Imported {
    /// Normalised to the unit box: x and z in [-0.5, 0.5], y in [0, 1].
    pub mesh: Mesh,
    /// Suggested real size in metres.
    pub size: [f32; 3],
    /// Bounding-box extents in the file's own units (after any up-axis rotation).
    pub source_size: [f32; 3],
    pub triangles: usize,
    pub warnings: Vec<String>,
}

pub const MAX_TRIANGLES: usize = 300_000;

#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    /// Treat the file as Z-up and rotate it to Y-up.
    pub up_axis_z: bool,
    /// Metres per file unit; `None` guesses.
    pub unit_scale: Option<f32>,
}

/// Format by extension, falling back to the file's first bytes.
pub fn detect_format(file_name: &str, bytes: &[u8]) -> Option<Format> {
    let name = base_name(file_name);
    match name.rsplit_once('.').map(|(_, ext)| ext) {
        Some("glb") => return Some(Format::Glb),
        Some("gltf") => return Some(Format::Gltf),
        Some("obj") => return Some(Format::Obj),
        Some("stl") => return Some(Format::Stl),
        _ => {}
    }
    if bytes.starts_with(b"glTF") {
        return Some(Format::Glb);
    }
    if bytes.starts_with(b"solid") || is_binary_stl(bytes) {
        return Some(Format::Stl);
    }
    let text = String::from_utf8_lossy(&bytes[..bytes.len().min(64 * 1024)]);
    if text.trim_start().starts_with('{') && text.contains("\"asset\"") {
        return Some(Format::Gltf);
    }
    let has = |prefix| text.lines().any(|l| l.trim_start().starts_with(prefix));
    (has("v ") && has("f ")).then_some(Format::Obj)
}

fn is_binary_stl(bytes: &[u8]) -> bool {
    bytes.get(80..84).is_some_and(|c| {
        let n = u32::from_le_bytes([c[0], c[1], c[2], c[3]]);
        bytes.len() as u64 == 84 + 50 * u64::from(n)
    })
}

/// Imports a model with default options. `Err` is a message fit to show the user.
pub fn import(file_name: &str, bytes: &[u8], extras: &Extras) -> Result<Imported, String> {
    import_with(file_name, bytes, extras, &Options::default())
}

pub fn import_with(
    file_name: &str,
    bytes: &[u8],
    extras: &Extras,
    options: &Options,
) -> Result<Imported, String> {
    if bytes.is_empty() {
        return Err("The file is empty".into());
    }
    let format = detect_format(file_name, bytes)
        .ok_or("Unrecognised file type: use GLB, glTF, OBJ or STL")?;
    let mut soup = Soup::default();
    match format {
        Format::Glb | Format::Gltf => gltf_file::load(bytes, extras, &mut soup)?,
        Format::Obj => obj::load(bytes, extras, &mut soup)?,
        Format::Stl => stl::load(bytes, &mut soup)?,
    }
    soup.finish(options)
}

/// Unindexed triangles collected by the format loaders.
#[derive(Default)]
struct Soup {
    positions: Vec<Vec3>,
    colors: Vec<[f32; 3]>,
    /// Usable triangles seen, including those past the limit.
    count: usize,
    warnings: Vec<String>,
}

impl Soup {
    fn full(&self) -> bool {
        self.count > MAX_TRIANGLES
    }

    /// Adds a triangle unless it is degenerate or not finite.
    fn push(&mut self, tri: [Vec3; 3], color: [f32; 3]) {
        if !tri.iter().all(|p| p.is_finite()) {
            return;
        }
        let [a, b, c] = tri.map(|p| DVec3::new(p.x.into(), p.y.into(), p.z.into()));
        if (b - a).cross(c - a) == DVec3::ZERO {
            return;
        }
        self.count += 1;
        if !self.full() {
            self.positions.extend(tri);
            self.colors.push(color.map(|v| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 }));
        }
    }

    fn warn(&mut self, message: impl Into<String>) {
        let message = message.into();
        if !self.warnings.contains(&message) {
            self.warnings.push(message);
        }
    }

    fn finish(mut self, options: &Options) -> Result<Imported, String> {
        if self.count == 0 {
            return Err("No usable triangles found in the file".into());
        }
        if self.full() {
            return Err(format!(
                "The model has {} triangles; the limit is {MAX_TRIANGLES}",
                self.count
            ));
        }
        if options.up_axis_z {
            for p in &mut self.positions {
                *p = Vec3::new(p.x, p.z, -p.y);
            }
        }
        let first = self.positions[0];
        let (min, max) = self
            .positions
            .iter()
            .fold((first, first), |(lo, hi), &p| (lo.min(p), hi.max(p)));
        let extent = max - min;
        let largest = extent.max_element();
        if !largest.is_finite() || largest <= 0.0 {
            return Err("The model's dimensions are not usable".into());
        }
        // Flat models get a small thickness so they can still be scaled.
        let safe = extent.max(Vec3::splat(largest * 1e-3));
        let centre = min * 0.5 + max * 0.5;
        let origin = Vec3::new(centre.x, min.y, centre.z);
        for p in &mut self.positions {
            *p = (*p - origin) / safe;
        }
        let scale = match options.unit_scale {
            Some(s) if s.is_finite() && s > 0.0 => s,
            Some(_) => return Err("The unit scale must be a positive number".into()),
            None => {
                let (scale, warning) = guess_scale(largest);
                if let Some(w) = warning {
                    self.warn(w);
                }
                scale
            }
        };
        let triangles = self.colors.len();
        Ok(Imported {
            size: (safe * scale).to_array(),
            source_size: extent.to_array(),
            triangles,
            mesh: Mesh {
                indices: (0..self.positions.len() as u32).collect(),
                positions: self.positions,
                tri_colors: self.colors,
                tri_tags: vec![TAG_OBJECT; triangles],
            },
            warnings: self.warnings,
        })
    }
}

/// Metres per file unit for a model whose largest extent is `largest`.
fn guess_scale(largest: f32) -> (f32, Option<String>) {
    let fits = |s: f32| (0.05..=8.0).contains(&(largest * s));
    if fits(1.0) {
        return (1.0, None);
    }
    let candidates: &[(f32, &str)] = if largest > 8.0 {
        &[(0.01, "centimetres"), (0.001, "millimetres"), (0.0254, "inches")]
    } else {
        &[(100.0, "enlarged 100 times"), (1000.0, "enlarged 1000 times")]
    };
    match candidates.iter().find(|(s, _)| fits(*s)) {
        Some(&(s, unit)) if largest > 8.0 => (s, Some(format!("Assumed the file is in {unit}"))),
        Some(&(s, change)) => (s, Some(format!("Very small model: {change}"))),
        None => (1.0 / largest, Some("Unknown units: scaled so the longest side is 1 m".into())),
    }
}
