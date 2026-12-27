use crate::*;
use glam::Vec3;

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

/// (area, unit normal, centroid) of each triangle with `tag`.
fn tris(m: &Mesh, tag: u8) -> Vec<(f32, Vec3, Vec3)> {
    m.indices
        .chunks(3)
        .zip(&m.tri_tags)
        .filter(|(_, t)| **t == tag)
        .map(|(i, _)| {
            let [a, b, c] = [0, 1, 2].map(|k| m.positions[i[k] as usize]);
            let n = (b - a).cross(c - a);
            (n.length() / 2.0, n.normalize(), (a + b + c) / 3.0)
        })
        .collect()
}

fn area(m: &Mesh, tag: u8) -> f32 {
    tris(m, tag).iter().map(|t| t.0).sum()
}

#[test]
fn json_round_trip() {
    let s = Scene::default_room();
    assert_eq!(Scene::from_json(&s.to_json()), Some(s));
    assert!(Scene::from_json("garbage").is_none());
    let empty = Scene::from_json("{}").unwrap();
    assert_eq!(empty.sections.len(), 1);
    assert!(empty.next_id > empty.sections[0].id);
}

#[test]
fn single_room() {
    let shell = build_shell(&Scene::default());
    let m = &shell.mesh;
    assert!(close(area(m, TAG_FLOOR), 20.0));
    assert!(close(area(m, TAG_CEILING), 20.0));
    assert!(close(area(m, TAG_WALL), 2.0 * 9.0 * 2.6));
    assert!(tris(m, TAG_FLOOR).iter().all(|t| t.1.y > 0.999));
    assert!(tris(m, TAG_CEILING).iter().all(|t| t.1.y < -0.999));
    let centre = Vec3::new(2.5, 1.3, 2.0);
    assert!(tris(m, TAG_WALL).iter().all(|t| t.1.dot(centre - t.2) > 0.0));
    // Object box faces outward.
    let mid = Vec3::new(0.0, 0.5, 0.0);
    let cube = unit_box();
    assert_eq!(cube.tri_tags.len(), 12);
    assert!(tris(&cube, TAG_OBJECT).iter().all(|t| t.1.dot(t.2 - mid) > 0.0));
}

#[test]
fn window_cuts_wall() {
    let mut s = Scene::default();
    let id = s.add_window(1, Side::South);
    let w = s.window_mut(id).unwrap();
    (w.offset, w.width, w.height) = (1.7, 1.6, 1.3);
    let shell = build_shell(&s);
    assert!(close(area(&shell.mesh, TAG_WALL), 2.0 * 9.0 * 2.6 - 2.08));
    assert_eq!(shell.openings.len(), 1);
    let q = shell.openings[0];
    assert!(close(q.u.cross(q.v).length(), 2.08));
    assert!(close(q.origin.z, 4.0) && close(q.u.z, 0.0) && close(q.v.z, 0.0));
}

#[test]
fn l_shape_and_step_wall() {
    let mut s = Scene::default();
    let id = s.add_section_beside(1, Side::East);
    let shell = build_shell(&s);
    assert!(close(area(&shell.mesh, TAG_FLOOR), 29.0));
    // Union outline: 8 x 4 bounding box, so perimeter 24.
    assert!(close(area(&shell.mesh, TAG_WALL), 24.0 * 2.6));
    let on_shared = |t: &(f32, Vec3, Vec3)| close(t.2.x, 5.0) && t.2.z < 3.0;
    assert!(!tris(&shell.mesh, TAG_WALL).iter().any(on_shared));
    assert!(point_in_floor(&shell, 6.0, 1.0) && !point_in_floor(&shell, 6.0, 3.5));

    s.section_mut(id).unwrap().h = 3.1;
    let shell = build_shell(&s);
    let step: Vec<_> = tris(&shell.mesh, TAG_WALL).into_iter().filter(|t| on_shared(t)).collect();
    assert!(close(step.iter().map(|t| t.0).sum(), 3.0 * 0.5));
    // Faces into the taller section.
    assert!(step.iter().all(|t| t.1.x > 0.999 && t.2.y > 2.6));
}

#[test]
fn sun_and_camera() {
    let d = sun_dir_room(37.0, 250.0, 22.0);
    let (az, el) = room_dir_to_azimuth_elevation(37.0, d);
    assert!((az - 250.0).abs() < 1e-3 && (el - 22.0).abs() < 1e-3);
    assert!(sun_dir_room(0.0, 180.0, 0.0).abs_diff_eq(Vec3::Z, 1e-6));

    let cam = OrbitCamera::new();
    let (o, dir) = cam.ray(0.0, 0.0);
    assert!(o.abs_diff_eq(cam.eye(), 1e-6));
    assert!(dir.abs_diff_eq((cam.target - cam.eye()).normalize(), 1e-5));

    let hit = ray_plane_y(Vec3::new(1.0, 2.0, 1.0), Vec3::new(1.0, -1.0, 0.0).normalize(), 0.0);
    assert!(hit.unwrap().abs_diff_eq(Vec3::new(3.0, 0.0, 1.0), 1e-5));
    assert!(ray_plane_y(Vec3::Y, Vec3::Y, 0.0).is_none());
}

#[test]
fn window_over_lower_neighbour() {
    let mut s = Scene::default();
    s.section_mut(1).unwrap().h = 4.0;
    let low = s.add_section_beside(1, Side::East);
    s.section_mut(low).unwrap().h = 2.6;
    let id = s.add_window(1, Side::East);
    let w = s.window_mut(id).unwrap();
    (w.offset, w.width, w.height, w.sill) = (0.9, 1.2, 1.0, 2.8);
    let shell = build_shell(&s);
    assert_eq!(shell.openings.len(), 1);
    assert!(close(shell.openings[0].u.cross(shell.openings[0].v).length(), 1.2));
    assert!(shell.closed_windows.is_empty());

    // The same height on both sides: there is no wall, so no hole.
    s.section_mut(low).unwrap().h = 4.0;
    let shell = build_shell(&s);
    assert!(shell.openings.is_empty());
    assert_eq!(shell.closed_windows, vec![id]);
}

#[test]
fn leap_day_is_kept() {
    let mut s = Scene::default();
    (s.time.year, s.time.day_of_year) = (2028, 366);
    s.sanitize();
    assert_eq!(s.time.day_of_year, 366);
    s.time.year = 2027;
    s.sanitize();
    assert_eq!(s.time.day_of_year, 365);
}
