//! Compact binary form of an imported mesh, used for the bundled models.
//!
//! Little endian: `b"SRM1"`, u32 triangle count, then per triangle 9 x u16
//! (three corners, x and z quantised from [-0.5, 0.5], y from [0, 1]) and 3 x u8 RGB.

use glam::Vec3;
use sunroom_scene::{Mesh, TAG_OBJECT};

const MAGIC: &[u8; 4] = b"SRM1";
const HEADER: usize = 8;
const TRIANGLE: usize = 9 * 2 + 3;
/// Added to a position to bring the unit box to [0, 1].
const SHIFT: Vec3 = Vec3::new(0.5, 0.0, 0.5);

/// Bakes a mesh that is normalised to the unit box. Triangles with a bad index are left out.
pub fn encode_mesh(mesh: &Mesh) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER + mesh.indices.len() / 3 * TRIANGLE);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&[0; 4]);
    let mut count = 0u32;
    for (i, tri) in mesh.indices.as_chunks::<3>().0.iter().enumerate() {
        let corner = |k: usize| mesh.positions.get(tri[k] as usize);
        let (Some(&a), Some(&b), Some(&c)) = (corner(0), corner(1), corner(2)) else {
            continue;
        };
        for p in [a, b, c] {
            for v in (p + SHIFT).to_array() {
                out.extend(((v.clamp(0.0, 1.0) * 65535.0).round() as u16).to_le_bytes());
            }
        }
        let color = mesh.tri_colors.get(i).copied().unwrap_or([1.0; 3]);
        out.extend(color.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8));
        count += 1;
    }
    out[4..HEADER].copy_from_slice(&count.to_le_bytes());
    out
}

/// Inverse of [`encode_mesh`]: unindexed triangles tagged as object.
pub fn decode_mesh(bytes: &[u8]) -> Result<Mesh, String> {
    if bytes.len() < HEADER || !bytes.starts_with(MAGIC) {
        return Err("Not a baked mesh".into());
    }
    let count = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    let (triangles, rest) = bytes[HEADER..].as_chunks::<TRIANGLE>();
    if !rest.is_empty() || triangles.len() != count {
        return Err("The baked mesh is cut short or has extra data".into());
    }
    let mut mesh = Mesh {
        positions: Vec::with_capacity(count * 3),
        indices: Vec::new(),
        tri_colors: Vec::with_capacity(count),
        tri_tags: vec![TAG_OBJECT; count],
    };
    for t in triangles {
        for corner in t[..18].as_chunks::<6>().0 {
            let v = |i: usize| f32::from(u16::from_le_bytes([corner[i], corner[i + 1]])) / 65535.0;
            mesh.positions.push(Vec3::new(v(0), v(2), v(4)) - SHIFT);
        }
        mesh.tri_colors.push([t[18], t[19], t[20]].map(|c| f32::from(c) / 255.0));
    }
    mesh.indices = (0..mesh.positions.len() as u32).collect();
    Ok(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_bad_input() {
        let mesh = Mesh {
            positions: vec![Vec3::new(-0.5, 0.0, 0.5), Vec3::new(0.5, 0.25, -0.5), Vec3::new(0.1, 1.0, 0.2)],
            indices: vec![0, 1, 2],
            tri_colors: vec![[0.9, 0.5, 0.1]],
            tri_tags: vec![TAG_OBJECT],
        };
        let bytes = encode_mesh(&mesh);
        let back = decode_mesh(&bytes).unwrap();
        assert_eq!(back.indices, [0, 1, 2]);
        assert_eq!(back.tri_tags, [TAG_OBJECT]);
        for (a, b) in mesh.positions.iter().zip(&back.positions) {
            assert!(a.abs_diff_eq(*b, 1.0 / 65535.0), "{a} {b}");
        }
        for (a, b) in mesh.tri_colors[0].iter().zip(back.tri_colors[0]) {
            assert!((a - b).abs() <= 1.0 / 255.0);
        }
        for end in 0..bytes.len() {
            assert!(decode_mesh(&bytes[..end]).is_err());
        }
        assert!(decode_mesh(b"garbage that is long enough").is_err());
        assert!(decode_mesh(b"SRM1\xff\xff\xff\xff").is_err());
    }
}
