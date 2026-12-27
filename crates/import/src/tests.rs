use base64::Engine;
use glam::Vec3;

use super::*;

const NONE: Extras = Extras { files: &[] };

fn normal(mesh: &Mesh, t: usize) -> Vec3 {
    let [a, b, c] = [0, 1, 2].map(|k| mesh.positions[mesh.indices[t * 3 + k] as usize]);
    (b - a).cross(c - a).normalize()
}

fn bounds(mesh: &Mesh) -> (Vec3, Vec3) {
    mesh.positions.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), &p| (l.min(p), h.max(p)))
}

fn cube_obj(s: f32) -> String {
    let mut obj = String::from("mtllib cube.mtl\n");
    for y in [0.0, 2.0] {
        for (x, z) in [(0.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0)] {
            obj += &format!("v {} {} {}\n", x * s, y * s, z * s);
        }
    }
    // Top is red, the other five faces blue.
    obj + "usemtl red\nf 5 8 7 6\nusemtl blue\nf 1 2 3 4\nf 4 3 7 8\nf 2 1 5 6\nf 3 2 6 7\nf 1 4 8 5\n"
}

#[test]
fn obj_cube_with_materials() {
    let mtl = b"newmtl red\nKd 1 0 0\nnewmtl blue\nKd 0 0 1\n".to_vec();
    let files = [("cube.mtl".to_string(), mtl)];
    let extras = Extras { files: &files };
    let cube = import("cube.obj", cube_obj(1.0).as_bytes(), &extras).unwrap();
    assert_eq!(cube.triangles, 12);
    assert!(cube.warnings.is_empty(), "{:?}", cube.warnings);
    for t in 0..12 {
        let top = normal(&cube.mesh, t).y > 0.9;
        let expected = if top { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] };
        assert_eq!(cube.mesh.tri_colors[t], expected);
    }
    assert_eq!(bounds(&cube.mesh), (Vec3::new(-0.5, 0.0, -0.5), Vec3::new(0.5, 1.0, 0.5)));
    assert_eq!(cube.size, [2.0; 3]);
    let big = import("cube.obj", cube_obj(100.0).as_bytes(), &extras).unwrap();
    assert_eq!(big.source_size, [200.0; 3]);
    assert!(big.size.iter().all(|v| (v - 2.0).abs() < 1e-5));
    assert!(big.warnings.iter().any(|w| w.contains("centimetres")));
}

#[test]
fn stl_ascii_and_binary() {
    let (o, x, y, z) = (Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z);
    let faces = [[o, y, x], [o, x, z], [o, z, y], [x, y, z]];
    let mut ascii = String::from("solid t\n");
    let mut binary = vec![0u8; 80];
    binary.extend(4u32.to_le_bytes());
    for face in faces {
        ascii += "facet normal 0 0 0\nouter loop\n";
        binary.extend([0u8; 12]);
        for p in face {
            ascii += &format!("vertex {} {} {}\n", p.x, p.y, p.z);
            binary.extend(p.to_array().iter().flat_map(|v| v.to_le_bytes()));
        }
        ascii += "endloop\nendfacet\n";
        binary.extend([0u8; 2]);
    }
    ascii += "endsolid t\n";
    for bytes in [ascii.as_bytes(), binary.as_slice()] {
        assert_eq!(import("t.stl", bytes, &NONE).unwrap().triangles, 4);
    }
}

fn gltf_json(buffer_uri: &str, required: &str) -> String {
    format!(
        r#"{{"asset":{{"version":"2.0"}},{required}
"scene":0,"scenes":[{{"nodes":[0,1]}}],
"nodes":[{{"mesh":0}},{{"mesh":0,"translation":[3,0,0],"scale":[-1,1,1]}}],
"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"material":0}}]}}],
"materials":[{{"pbrMetallicRoughness":{{"baseColorFactor":[1,0,0.2,1]}}}}],
"accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}}],
"bufferViews":[{{"buffer":0,"byteLength":36}}],
"buffers":[{{{buffer_uri}"byteLength":36}}]}}"#
    )
}

#[test]
fn gltf_and_glb() {
    let data: Vec<u8> = [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let b64 = base64::engine::general_purpose::STANDARD.encode(&data);
    let uri = format!(r#""uri":"data:application/octet-stream;base64,{b64}","#);
    let a = import("m.gltf", gltf_json(&uri, "").as_bytes(), &NONE).unwrap();
    assert_eq!(a.triangles, 2);
    // Originals span x 0..1; the mirrored copy spans 2..3.
    assert_eq!(a.source_size, [3.0, 1.0, 0.0]);
    // Without the winding flip the mirrored triangle would face -Z.
    for t in 0..2 {
        assert!(normal(&a.mesh, t).z > 0.9);
    }
    let c = a.mesh.tri_colors[0];
    assert!(c[0] > 0.999 && c[1] == 0.0 && (c[2] - 0.4845).abs() < 1e-3, "{c:?}");

    let mut json = gltf_json("", "").into_bytes();
    json.resize(json.len().next_multiple_of(4), b' ');
    let mut glb = b"glTF".to_vec();
    glb.extend(2u32.to_le_bytes());
    glb.extend((12 + 8 + json.len() as u32 + 8 + data.len() as u32).to_le_bytes());
    glb.extend((json.len() as u32).to_le_bytes());
    glb.extend(b"JSON");
    glb.extend(&json);
    glb.extend((data.len() as u32).to_le_bytes());
    glb.extend(b"BIN\0");
    glb.extend(&data);
    let b = import("m.glb", &glb, &NONE).unwrap();
    assert_eq!(a.mesh.positions, b.mesh.positions);
    assert_eq!(a.mesh.tri_colors, b.mesh.tri_colors);
    assert_eq!(a.size, b.size);
}

#[test]
fn errors_and_detection() {
    let draco = gltf_json("", r#""extensionsRequired":["KHR_draco_mesh_compression"],"#);
    let cases: [(&str, &[u8]); 4] = [
        ("a.glb", b""),
        ("a.bin", b"\x01\x02\x03 garbage"),
        ("a.obj", b"v 0 0 0\nv 1 0 0\nv 0 1 0\n"),
        ("a.gltf", draco.as_bytes()),
    ];
    for (name, bytes) in cases {
        assert!(!import(name, bytes, &NONE).unwrap_err().is_empty(), "{name}");
    }
    assert!(import("a.gltf", draco.as_bytes(), &NONE).unwrap_err().contains("Draco"));

    assert_eq!(detect_format("A.GLB", b""), Some(Format::Glb));
    assert_eq!(detect_format("a.gltf", b""), Some(Format::Gltf));
    assert_eq!(detect_format("a.obj", b""), Some(Format::Obj));
    assert_eq!(detect_format("a.stl", b""), Some(Format::Stl));
    assert_eq!(detect_format("x", b"glTF\x02\0\0\0"), Some(Format::Glb));
    assert_eq!(detect_format("x", b"solid cube"), Some(Format::Stl));
    assert_eq!(detect_format("x", b"{\"asset\":{}}"), Some(Format::Gltf));
    assert_eq!(detect_format("x", b"nothing"), None);
}

#[test]
fn malformed_gltf_is_an_error() {
    let uri = r#""uri":"data:;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA","#;
    let good = gltf_json(uri, "");
    assert!(import("t.gltf", good.as_bytes(), &NONE).is_ok());
    for (from, to) in [
        (r#""POSITION":0"#, r#""POSITION":100"#),
        (r#""material":0"#, r#""indices":7,"material":0"#),
        (r#""bufferView":0"#, r#""bufferView":9"#),
        (r#"{"mesh":0},"#, r#"{"mesh":0,"children":[5]},"#),
        (r#"{"mesh":0},"#, r#"{"mesh":0,"children":[0]},"#),
    ] {
        let bad = good.replace(from, to);
        assert_ne!(bad, good, "{to}");
        assert!(import("t.gltf", bad.as_bytes(), &NONE).is_err(), "{to}");
    }
}
