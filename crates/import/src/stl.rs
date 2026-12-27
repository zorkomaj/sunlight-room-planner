//! Binary and ASCII STL.

use std::io::Cursor;

use glam::Vec3;

use crate::Soup;

const COLOR: [f32; 3] = [0.75, 0.75, 0.75];

pub(crate) fn load(bytes: &[u8], soup: &mut Soup) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("Could not read the STL file: {e}");
    let mut cursor = Cursor::new(bytes);
    for triangle in stl_io::create_stl_reader(&mut cursor).map_err(fail)? {
        let v = triangle.map_err(fail)?.vertices;
        soup.push(v.map(|p| Vec3::from_array(p.0)), COLOR);
    }
    Ok(())
}
