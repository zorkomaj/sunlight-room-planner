//! glTF 2.0 (.gltf and .glb).
//!
//! `baseColorFactor` and `COLOR_0` are linear in glTF, so their product is converted
//! to sRGB; texture texels are already sRGB and are multiplied by that result.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::io::Cursor;

use base64::Engine;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use glam::{Mat3, Mat4, Vec2, Vec3};
use gltf::accessor::{DataType, Dimensions};
use gltf::mesh::Mode;

use crate::{Extras, Soup};

const BASE64: GeneralPurpose = GeneralPurpose::new(
    &base64::alphabet::STANDARD,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

/// Largest texture that is decoded, in pixels.
const MAX_TEXELS: u64 = 4096 * 4096;
/// Decoded texture bytes allowed per import.
const MAX_TEXTURE_BYTES: usize = 64 * 1024 * 1024;

struct Texture {
    width: usize,
    height: usize,
    channels: usize,
    data: Vec<u8>,
}

impl Texture {
    /// Decodes a PNG, charging its size to `budget`. An image that does not fit
    /// empties the budget, so nothing further is decoded.
    fn decode(bytes: &[u8], budget: &mut usize) -> Option<Self> {
        let mut decoder = png::Decoder::new(Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().ok()?;
        let (w, h) = (reader.info().width, reader.info().height);
        if w == 0 || h == 0 || u64::from(w) * u64::from(h) > MAX_TEXELS {
            return None;
        }
        let len = reader.output_buffer_size()?;
        let Some(left) = budget.checked_sub(len) else {
            *budget = 0;
            return None;
        };
        *budget = left;
        let mut data = vec![0; len];
        let info = reader.next_frame(&mut data).ok()?;
        let channels = info.color_type.samples();
        Some(Self { width: w as usize, height: h as usize, channels, data })
    }

    /// Nearest texel, with repeat wrapping.
    fn sample(&self, uv: Vec2) -> Option<[f32; 3]> {
        if !uv.is_finite() {
            return None;
        }
        let texel = |t: f32, n: usize| ((t.rem_euclid(1.0) * n as f32) as usize).min(n - 1);
        let i = (texel(uv.y, self.height) * self.width + texel(uv.x, self.width)) * self.channels;
        let p = self.data.get(i..i + self.channels)?;
        let rgb = if self.channels < 3 { [p[0]; 3] } else { [p[0], p[1], p[2]] };
        Some(rgb.map(|v| f32::from(v) / 255.0))
    }
}

fn to_srgb(v: f32) -> f32 {
    if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        if b[i] == b'%'
            && let (Some(h), Some(l)) =
                (b.get(i + 1).and_then(|&c| hex(c)), b.get(i + 2).and_then(|&c| hex(c)))
        {
            out.push((h * 16 + l) as u8);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Bytes behind a `data:` URI or an extra file.
fn resolve_uri<'a>(uri: &str, extras: &Extras<'a>) -> Result<Cow<'a, [u8]>, String> {
    if let Some(rest) = uri.strip_prefix("data:") {
        let data = rest.split_once(";base64,").ok_or("Unsupported data URI in the glTF file")?.1;
        let bytes = BASE64.decode(data).map_err(|_| "Broken embedded data in the glTF file")?;
        return Ok(Cow::Owned(bytes));
    }
    let name = percent_decode(uri);
    match extras.find(&name) {
        Some(bytes) => Ok(Cow::Borrowed(bytes)),
        None => Err(format!("Missing file \"{name}\": add it together with the .gltf file")),
    }
}

/// Rejects out-of-range references and cyclic node hierarchies. The `gltf` validator
/// indexes some arrays before checking them, which would panic.
fn check_indices(root: &gltf::json::Root) -> Result<(), String> {
    fn index<T>(i: Option<gltf::json::Index<T>>, len: usize) -> Result<(), String> {
        match i {
            Some(i) if i.value() >= len => {
                Err("The glTF file refers to data that does not exist".into())
            }
            _ => Ok(()),
        }
    }
    let accessors = root.accessors.len();
    let views = root.buffer_views.len();
    for p in root.meshes.iter().flat_map(|m| &m.primitives) {
        for &a in p.attributes.values() {
            index(Some(a), accessors)?;
        }
        index(p.indices, accessors)?;
        index(p.material, root.materials.len())?;
        for t in p.targets.iter().flatten() {
            for a in [t.positions, t.normals, t.tangents] {
                index(a, accessors)?;
            }
        }
    }
    for a in &root.accessors {
        index(a.buffer_view, views)?;
        if let Some(sparse) = &a.sparse {
            index(Some(sparse.indices.buffer_view), views)?;
            index(Some(sparse.values.buffer_view), views)?;
        }
    }
    for view in &root.buffer_views {
        index(Some(view.buffer), root.buffers.len())?;
    }
    for material in &root.materials {
        let pbr = &material.pbr_metallic_roughness;
        for i in [
            pbr.base_color_texture.as_ref().map(|t| t.index),
            pbr.metallic_roughness_texture.as_ref().map(|t| t.index),
            material.normal_texture.as_ref().map(|t| t.index),
            material.occlusion_texture.as_ref().map(|t| t.index),
            material.emissive_texture.as_ref().map(|t| t.index),
        ] {
            index(i, root.textures.len())?;
        }
    }
    for texture in &root.textures {
        // `u32::MAX` stands for a texture without a source.
        if texture.source.value() != u32::MAX as usize {
            index(Some(texture.source), root.images.len())?;
        }
    }
    for image in &root.images {
        index(image.buffer_view, views)?;
    }
    index(root.scene, root.scenes.len())?;
    for &n in root.scenes.iter().flat_map(|s| &s.nodes) {
        index(Some(n), root.nodes.len())?;
    }
    for node in &root.nodes {
        index(node.mesh, root.meshes.len())?;
        for &child in node.children.iter().flatten() {
            index(Some(child), root.nodes.len())?;
        }
    }

    // Depth-first without recursion: meeting a node still on the path is a loop.
    const NEW: u8 = 0;
    const OPEN: u8 = 1;
    const DONE: u8 = 2;
    let mut state = vec![NEW; root.nodes.len()];
    for start in 0..root.nodes.len() {
        let mut stack = vec![(start, false)];
        while let Some((n, leaving)) = stack.pop() {
            if leaving {
                state[n] = DONE;
            } else if state[n] == OPEN {
                return Err("The glTF file's node hierarchy contains a loop".into());
            } else if state[n] == NEW {
                state[n] = OPEN;
                stack.push((n, true));
                stack.extend(root.nodes[n].children.iter().flatten().map(|c| (c.value(), false)));
            }
        }
    }
    Ok(())
}

/// Parses and validates, turning unsupported required extensions into messages.
fn parse(bytes: &[u8], soup: &mut Soup) -> Result<gltf::Gltf, String> {
    let fail = |e: gltf::Error| {
        let text: String = e.to_string().chars().take(200).collect();
        format!("Could not read the glTF file: {text}")
    };
    // The GLB reader assumes the declared length covers at least the header.
    if bytes.starts_with(b"glTF")
        && bytes.get(8..12).is_none_or(|l| u32::from_le_bytes([l[0], l[1], l[2], l[3]]) < 12)
    {
        return Err("Could not read the glTF file: broken GLB header".into());
    }
    let gltf::Gltf { document, blob } =
        gltf::Gltf::from_slice_without_validation(bytes).map_err(fail)?;
    let mut root = document.into_json();
    for name in std::mem::take(&mut root.extensions_required) {
        if name.contains("draco") {
            return Err("Compressed with Draco, which is not supported: \
                        export the model again without compression"
                .into());
        }
        if name.contains("meshopt") {
            return Err("Compressed with meshopt, which is not supported: \
                        export the model again without compression"
                .into());
        }
        if name != "KHR_mesh_quantization" {
            soup.warn(format!("The file requires {name}, which is ignored"));
        }
    }
    if root.extensions_used.iter().any(|n| n == "KHR_texture_transform") {
        soup.warn("Texture transforms are ignored: some colours may be wrong");
    }
    check_indices(&root)?;
    let document = gltf::Document::from_json(root).map_err(fail)?;
    Ok(gltf::Gltf { document, blob })
}

/// Reads up to four components per element, bounds-checked.
fn read_accessor(a: &gltf::Accessor, buffers: &[Cow<[u8]>]) -> Result<Vec<[f32; 4]>, String> {
    let bad = || "The glTF file has mesh data that points outside its buffers".to_string();
    if a.sparse().is_some() {
        return Err("Sparse glTF accessors are not supported".into());
    }
    let components = match a.dimensions() {
        Dimensions::Scalar => 1,
        Dimensions::Vec2 => 2,
        Dimensions::Vec3 => 3,
        Dimensions::Vec4 => 4,
        _ => return Err(bad()),
    };
    let width = a.data_type().size();
    let size = width * components;
    let count = a.count();
    if count == 0 {
        return Ok(Vec::new());
    }
    let view = a.view().ok_or_else(bad)?;
    let stride = view.stride().unwrap_or(size);
    let data = view
        .offset()
        .checked_add(view.length())
        .and_then(|end| buffers.get(view.buffer().index())?.get(view.offset()..end))
        .ok_or_else(bad)?;
    let end = (count - 1)
        .checked_mul(stride)
        .and_then(|n| n.checked_add(a.offset())?.checked_add(size))
        .ok_or_else(bad)?;
    if stride < size || end > data.len() {
        return Err(bad());
    }
    let normalized = a.normalized();
    let value = |b: &[u8]| -> f32 {
        let (raw, max) = match a.data_type() {
            DataType::I8 => (f32::from(b[0] as i8), 127.0),
            DataType::U8 => (f32::from(b[0]), 255.0),
            DataType::I16 => (f32::from(i16::from_le_bytes([b[0], b[1]])), 32767.0),
            DataType::U16 => (f32::from(u16::from_le_bytes([b[0], b[1]])), 65535.0),
            DataType::U32 => (u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32, 1.0),
            DataType::F32 => (f32::from_le_bytes([b[0], b[1], b[2], b[3]]), 1.0),
        };
        if normalized { (raw / max).max(-1.0) } else { raw }
    };
    Ok((0..count)
        .map(|i| {
            let at = a.offset() + i * stride;
            let mut out = [0.0, 0.0, 0.0, 1.0];
            for (c, slot) in out.iter_mut().enumerate().take(components) {
                *slot = value(&data[at + c * width..]);
            }
            out
        })
        .collect())
}

/// Indices read as integers, so large values stay exact.
fn read_indices(a: &gltf::Accessor, buffers: &[Cow<[u8]>]) -> Result<Vec<u32>, String> {
    if a.data_type() != DataType::U32 {
        return Ok(read_accessor(a, buffers)?.iter().map(|v| v[0] as u32).collect());
    }
    // Validate the range with the shared reader, then decode without going through f32.
    let len = read_accessor(a, buffers)?.len();
    let Some(view) = a.view().filter(|_| len > 0) else {
        return Ok(Vec::new());
    };
    let data = &buffers[view.buffer().index()][view.offset()..];
    let stride = view.stride().unwrap_or(4);
    Ok((0..len)
        .map(|i| {
            let at = a.offset() + i * stride;
            u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
        })
        .collect())
}

struct Loader<'a, 'e> {
    buffers: Vec<Cow<'a, [u8]>>,
    extras: &'a Extras<'e>,
    /// Decoded textures by image index; `None` if unusable.
    textures: HashMap<usize, Option<Texture>>,
    /// Decoded texture bytes still allowed.
    texture_budget: usize,
}

impl Loader<'_, '_> {
    fn texture(&mut self, image: gltf::Image, soup: &mut Soup) -> Option<&Texture> {
        let (buffers, extras) = (&self.buffers, self.extras);
        let budget = &mut self.texture_budget;
        self.textures
            .entry(image.index())
            .or_insert_with(|| {
                let bytes = match image.source() {
                    gltf::image::Source::View { view, .. } => view
                        .offset()
                        .checked_add(view.length())
                        .and_then(|end| buffers.get(view.buffer().index())?.get(view.offset()..end))
                        .map(Cow::Borrowed),
                    gltf::image::Source::Uri { uri, .. } => resolve_uri(uri, extras).ok(),
                };
                let texture = bytes.and_then(|b| Texture::decode(&b, budget));
                if texture.is_none() && *budget == 0 {
                    soup.warn("Textures are too large in total: plain material colours used for some");
                } else if texture.is_none() {
                    soup.warn("Some textures are missing or not PNG: plain material colours used");
                }
                texture
            })
            .as_ref()
    }

    fn primitive(
        &mut self,
        primitive: &gltf::Primitive,
        world: Mat4,
        soup: &mut Soup,
    ) -> Result<(), String> {
        let mode = primitive.mode();
        if !matches!(mode, Mode::Triangles | Mode::TriangleStrip | Mode::TriangleFan) {
            soup.warn("Points and lines were skipped");
            return Ok(());
        }
        let Some(position) = primitive.get(&gltf::Semantic::Positions) else {
            return Ok(());
        };
        let used = primitive.indices().map_or(position.count(), |a| a.count());
        let triangles = match mode {
            Mode::Triangles => used / 3,
            _ => used.saturating_sub(2),
        };
        // Past the limit only the count is needed for the error message.
        if soup.full() {
            soup.count = soup.count.saturating_add(triangles);
            return Ok(());
        }

        let positions = read_accessor(&position, &self.buffers)?;
        let indices = match primitive.indices() {
            Some(a) => read_indices(&a, &self.buffers)?,
            None => (0..positions.len() as u32).collect(),
        };
        let vertex_colors = match primitive.get(&gltf::Semantic::Colors(0)) {
            Some(a) => Some(read_accessor(&a, &self.buffers)?),
            None => None,
        };
        let material = primitive.material().pbr_metallic_roughness();
        let factor = material.base_color_factor();
        let mut uvs = Vec::new();
        let mut texture = None;
        if let Some(info) = material.base_color_texture()
            && let Some(a) = primitive.get(&gltf::Semantic::TexCoords(info.tex_coord()))
            && let Some(image) = info.texture().source()
        {
            uvs = read_accessor(&a, &self.buffers)?;
            texture = self.texture(image, soup);
        } else if material.base_color_texture().is_some() {
            soup.warn("Some textures could not be applied: plain material colours used");
        }

        // A mirrored transform turns triangles inside out.
        let mirrored = Mat3::from_mat4(world).determinant() < 0.0;
        for i in 0..triangles {
            let mut corner = match mode {
                Mode::Triangles => [3 * i, 3 * i + 1, 3 * i + 2],
                Mode::TriangleStrip => [i, i + 1 + i % 2, i + 2 - i % 2],
                _ => [0, i + 1, i + 2],
            }
            .map(|k| indices.get(k).map_or(usize::MAX, |&v| v as usize));
            if mirrored {
                corner.swap(1, 2);
            }
            let [Some(a), Some(b), Some(c)] = corner.map(|v| positions.get(v)) else {
                return Err("The glTF file has out-of-range vertex indices".into());
            };
            let tri = [a, b, c].map(|p| world.transform_point3(Vec3::new(p[0], p[1], p[2])));

            let mut linear = [factor[0], factor[1], factor[2]];
            if let Some(colors) = &vertex_colors {
                for (channel, value) in linear.iter_mut().enumerate() {
                    let sum: f32 =
                        corner.iter().map(|&v| colors.get(v).map_or(1.0, |c| c[channel])).sum();
                    *value *= sum / 3.0;
                }
            }
            let mut color = linear.map(to_srgb);
            if let Some(texture) = texture {
                let sum: Vec2 = corner
                    .iter()
                    .filter_map(|&v| uvs.get(v))
                    .map(|uv| Vec2::new(uv[0], uv[1]))
                    .sum();
                if let Some(texel) = texture.sample(sum / 3.0) {
                    color = [color[0] * texel[0], color[1] * texel[1], color[2] * texel[2]];
                }
            }
            soup.push(tri, color);
        }
        Ok(())
    }
}

pub(crate) fn load(bytes: &[u8], extras: &Extras, soup: &mut Soup) -> Result<(), String> {
    let gltf = parse(bytes, soup)?;
    let mut buffers = Vec::new();
    for buffer in gltf.buffers() {
        let data = match buffer.source() {
            gltf::buffer::Source::Bin => Cow::Borrowed(
                gltf.blob.as_deref().ok_or("The GLB file is missing its binary data")?,
            ),
            gltf::buffer::Source::Uri(uri) => resolve_uri(uri, extras)?,
        };
        if data.len() < buffer.length() {
            return Err("The glTF file's binary data is cut short".into());
        }
        buffers.push(data);
    }
    let mut loader = Loader { buffers, extras, textures: HashMap::new(), texture_budget: MAX_TEXTURE_BYTES };

    let roots: Vec<gltf::Node> = match gltf.default_scene().or_else(|| gltf.scenes().next()) {
        Some(scene) => scene.nodes().collect(),
        None => {
            let children: HashSet<usize> =
                gltf.nodes().flat_map(|n| n.children().map(|c| c.index())).collect();
            gltf.nodes().filter(|n| !children.contains(&n.index())).collect()
        }
    };
    let mut stack: Vec<(gltf::Node, Mat4)> =
        roots.into_iter().map(|n| (n, Mat4::IDENTITY)).collect();
    // glTF nodes form a tree; visiting each once also stops broken cyclic files.
    let mut visited = HashSet::new();
    while let Some((node, parent)) = stack.pop() {
        if !visited.insert(node.index()) {
            continue;
        }
        let world = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        if let Some(mesh) = node.mesh() {
            for primitive in mesh.primitives() {
                loader.primitive(&primitive, world, soup)?;
            }
        }
        stack.extend(node.children().map(|c| (c, world)));
    }
    Ok(())
}
