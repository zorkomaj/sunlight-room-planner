//! Room shell and object mesh generation, plus sun direction conversion.
//! Triangles are counter-clockwise seen from the front; shell faces the interior.

use crate::scene::{Object, Scene, Section, Side, Window};
use glam::{Affine3A, Quat, Vec3};

pub const TAG_FLOOR: u8 = 0;
pub const TAG_WALL: u8 = 1;
pub const TAG_CEILING: u8 = 2;
pub const TAG_OBJECT: u8 = 3;

const FLOOR_COLOR: [f32; 3] = [0.72, 0.55, 0.37];
const WALL_COLOR: [f32; 3] = [0.92, 0.90, 0.86];
const CEILING_COLOR: [f32; 3] = [0.84, 0.84, 0.83];

/// Coordinates closer than this are one grid line.
const MERGE: f32 = 1e-4;

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub positions: Vec<Vec3>,
    pub indices: Vec<u32>,
    /// One per triangle.
    pub tri_colors: Vec<[f32; 3]>,
    /// One per triangle.
    pub tri_tags: Vec<u8>,
}

/// Rectangle: origin + s*u + t*v for s, t in [0, 1]. Front normal = u x v.
#[derive(Clone, Copy, Debug)]
pub struct Quad {
    pub origin: Vec3,
    pub u: Vec3,
    pub v: Vec3,
}

#[derive(Clone, Debug, Default)]
pub struct Shell {
    pub mesh: Mesh,
    /// Window holes actually cut, one or more per window.
    pub openings: Vec<Quad>,
    /// Ids of windows that got no hole, because their part of the wall is inside the room.
    pub closed_windows: Vec<u32>,
    /// [x0, z0, x1, z1], non-overlapping, covering the floor union.
    pub floor_rects: Vec<[f32; 4]>,
    pub bounds_min: Vec3,
    pub bounds_max: Vec3,
}

impl Mesh {
    fn push_quad(&mut self, q: Quad, color: [f32; 3], tag: u8) {
        let n = self.positions.len() as u32;
        self.positions.extend([q.origin, q.origin + q.u, q.origin + q.u + q.v, q.origin + q.v]);
        self.indices.extend([n, n + 1, n + 2, n, n + 2, n + 3]);
        self.tri_colors.extend([color; 2]);
        self.tri_tags.extend([tag; 2]);
    }
}

/// Vertical wall piece spanning [a0, a1] along its axis and [y0, y1] in height.
/// `side` is the outward direction; `line` is the fixed z (North/South) or x (East/West).
struct Wall {
    side: Side,
    line: f32,
    a: [f32; 2],
    y: [f32; 2],
}

impl Wall {
    /// The sub-rectangle as a quad facing into the room.
    fn quad(&self, a0: f32, a1: f32, y0: f32, y1: f32) -> Quad {
        let len = a1 - a0;
        let (origin, u) = match self.side {
            Side::North => (Vec3::new(a0, y0, self.line), Vec3::new(len, 0.0, 0.0)),
            Side::South => (Vec3::new(a1, y0, self.line), Vec3::new(-len, 0.0, 0.0)),
            Side::West => (Vec3::new(self.line, y0, a1), Vec3::new(0.0, 0.0, -len)),
            Side::East => (Vec3::new(self.line, y0, a0), Vec3::new(0.0, 0.0, len)),
        };
        Quad { origin, u, v: Vec3::new(0.0, y1 - y0, 0.0) }
    }
}

/// Sorted values with near-duplicates merged.
fn grid_lines(mut values: Vec<f32>) -> Vec<f32> {
    values.sort_by(f32::total_cmp);
    values.dedup_by(|b, a| (*b - *a).abs() < MERGE);
    values
}

/// Window hole as (line, side, [a0, a1], [y0, y1], window id).
type WindowSpan = (f32, Side, [f32; 2], [f32; 2], u32);

/// The holes the windows ask for.
fn window_spans(scene: &Scene) -> Vec<WindowSpan> {
    scene
        .windows
        .iter()
        .filter_map(|w| {
            let s = scene.section(w.section)?;
            let (line, start) = match w.side {
                Side::North => (s.z, s.x),
                Side::South => (s.z + s.d, s.x),
                Side::West => (s.x, s.z),
                Side::East => (s.x + s.w, s.z),
            };
            let a0 = start + w.offset;
            Some((line, w.side, [a0, a0 + w.width], [w.sill, w.sill + w.height], w.id))
        })
        .collect()
}

/// The wall of `section` on `side`: (fixed z or x of the wall, where offsets start, length).
pub fn wall_of(section: &Section, side: Side) -> (f32, f32, f32) {
    match side {
        Side::North => (section.z, section.x, section.w),
        Side::South => (section.z + section.d, section.x, section.w),
        Side::West => (section.x, section.z, section.d),
        Side::East => (section.x + section.w, section.z, section.d),
    }
}

/// The rectangle a window asks for, facing into the room.
pub fn window_quad(scene: &Scene, window: &Window) -> Option<Quad> {
    let (line, start, _) = wall_of(scene.section(window.section)?, window.side);
    let a0 = start + window.offset;
    let wall = Wall { side: window.side, line, a: [a0, a0 + window.width], y: [window.sill, window.sill + window.height] };
    Some(wall.quad(wall.a[0], wall.a[1], wall.y[0], wall.y[1]))
}

/// The window that a hole of the shell was cut for.
pub fn opening_window(scene: &Scene, opening: &Quad) -> Option<u32> {
    let center = opening.origin + (opening.u + opening.v) / 2.0;
    let facing = opening.u.cross(opening.v);
    let holds = |w: &&Window| {
        window_quad(scene, w).is_some_and(|q| {
            let n = q.u.cross(q.v).normalize_or_zero();
            let d = center - q.origin;
            let inside = |edge: Vec3| (-MERGE..=1.0 + MERGE).contains(&(d.dot(edge) / edge.length_squared()));
            n.dot(facing) > 0.0 && d.dot(n).abs() < 2.0 * MERGE && inside(q.u) && inside(q.v)
        })
    };
    scene.windows.iter().find(holds).map(|w| w.id)
}

/// Distance along the ray to the rectangle `q`, from either side.
pub fn ray_quad(origin: Vec3, dir: Vec3, q: &Quad) -> Option<f32> {
    let n = q.u.cross(q.v);
    let denom = n.dot(dir);
    if denom.abs() < 1e-9 {
        return None;
    }
    let t = n.dot(q.origin - origin) / denom;
    let d = origin + dir * t - q.origin;
    let inside = |edge: Vec3| (0.0..=1.0).contains(&(d.dot(edge) / edge.length_squared()));
    (t > 0.0 && inside(q.u) && inside(q.v)).then_some(t)
}

/// Triangulate a wall piece around the window holes that overlap it.
fn emit_wall(shell: &mut Shell, wall: &Wall, windows: &[WindowSpan]) {
    let holes: Vec<[f32; 4]> = windows
        .iter()
        .filter(|(line, side, ..)| *side == wall.side && (line - wall.line).abs() < 2.0 * MERGE)
        .filter_map(|&(_, _, a, y, id)| {
            let h = [a[0].max(wall.a[0]), a[1].min(wall.a[1]), y[0].max(wall.y[0]), y[1].min(wall.y[1])];
            let cut = h[1] - h[0] > MERGE && h[3] - h[2] > MERGE;
            if cut {
                // Taken off the list of closed windows.
                shell.closed_windows.retain(|&other| other != id);
            }
            cut.then_some(h)
        })
        .collect();
    for h in &holes {
        shell.openings.push(wall.quad(h[0], h[1], h[2], h[3]));
    }
    let along = grid_lines(wall.a.into_iter().chain(holes.iter().flat_map(|h| [h[0], h[1]])).collect());
    let up = grid_lines(wall.y.into_iter().chain(holes.iter().flat_map(|h| [h[2], h[3]])).collect());
    for a in along.windows(2) {
        for y in up.windows(2) {
            let (ca, cy) = ((a[0] + a[1]) / 2.0, (y[0] + y[1]) / 2.0);
            if !holes.iter().any(|h| ca > h[0] && ca < h[1] && cy > h[2] && cy < h[3]) {
                shell.mesh.push_quad(wall.quad(a[0], a[1], y[0], y[1]), WALL_COLOR, TAG_WALL);
            }
        }
    }
}

/// Floor, ceiling and walls of the union of all sections, with window holes.
pub fn build_shell(scene: &Scene) -> Shell {
    let xs = grid_lines(scene.sections.iter().flat_map(|s| [s.x, s.x + s.w]).collect());
    let zs = grid_lines(scene.sections.iter().flat_map(|s| [s.z, s.z + s.d]).collect());
    let nx = xs.len().saturating_sub(1);
    let nz = zs.len().saturating_sub(1);

    // Cell height, or None outside the room.
    let mut cells: Vec<Option<f32>> = Vec::with_capacity(nx * nz);
    for k in 0..nz {
        for i in 0..nx {
            let cx = (xs[i] + xs[i + 1]) / 2.0;
            let cz = (zs[k] + zs[k + 1]) / 2.0;
            cells.push(
                scene
                    .sections
                    .iter()
                    .filter(|s| cx > s.x && cx < s.x + s.w && cz > s.z && cz < s.z + s.d)
                    .map(|s| s.h)
                    .reduce(f32::max),
            );
        }
    }
    let cell = |i: usize, k: usize| if i < nx && k < nz { cells[k * nx + i] } else { None };

    let windows = window_spans(scene);
    let mut shell = Shell { closed_windows: windows.iter().map(|w| w.4).collect(), ..Shell::default() };
    for k in 0..nz {
        for i in 0..nx {
            let Some(h) = cell(i, k) else { continue };
            let (x0, x1, z0, z1) = (xs[i], xs[i + 1], zs[k], zs[k + 1]);
            let (dx, dz) = (Vec3::new(x1 - x0, 0.0, 0.0), Vec3::new(0.0, 0.0, z1 - z0));
            shell.floor_rects.push([x0, z0, x1, z1]);
            let floor = Quad { origin: Vec3::new(x0, 0.0, z0), u: dz, v: dx };
            shell.mesh.push_quad(floor, FLOOR_COLOR, TAG_FLOOR);
            let ceiling = Quad { origin: Vec3::new(x0, h, z0), u: dx, v: dz };
            shell.mesh.push_quad(ceiling, CEILING_COLOR, TAG_CEILING);

            // wrapping_sub makes index -1 fall outside the grid.
            let edges = [
                (Side::North, cell(i, k.wrapping_sub(1)), z0, [x0, x1]),
                (Side::South, cell(i, k + 1), z1, [x0, x1]),
                (Side::West, cell(i.wrapping_sub(1), k), x0, [z0, z1]),
                (Side::East, cell(i + 1, k), x1, [z0, z1]),
            ];
            for (side, neighbour, line, a) in edges {
                match neighbour {
                    None => emit_wall(&mut shell, &Wall { side, line, a, y: [0.0, h] }, &windows),
                    // Step wall above a lower neighbour: a high window looks out over its roof.
                    Some(n) if n < h - MERGE => emit_wall(&mut shell, &Wall { side, line, a, y: [n, h] }, &windows),
                    Some(_) => {}
                }
            }
        }
    }

    if let Some(&first) = shell.mesh.positions.first() {
        let (min, max) = shell
            .mesh
            .positions
            .iter()
            .fold((first, first), |(lo, hi), &p| (lo.min(p), hi.max(p)));
        shell.bounds_min = min;
        shell.bounds_max = max;
    }
    shell
}

/// Box with x, z in [-0.5, 0.5] and y in [0, 1], facing outward, white.
pub fn unit_box() -> Mesh {
    let (x, y, z) = (Vec3::X, Vec3::Y, Vec3::Z);
    let p = Vec3::new;
    let faces = [
        (p(-0.5, 1.0, -0.5), z, x),  // top
        (p(-0.5, 0.0, -0.5), x, z),  // bottom
        (p(-0.5, 0.0, 0.5), x, y),   // +Z
        (p(0.5, 0.0, -0.5), -x, y),  // -Z
        (p(0.5, 0.0, 0.5), -z, y),   // +X
        (p(-0.5, 0.0, -0.5), z, y),  // -X
    ];
    let mut mesh = Mesh::default();
    for (origin, u, v) in faces {
        mesh.push_quad(Quad { origin, u, v }, [1.0; 3], TAG_OBJECT);
    }
    mesh
}

/// translation(pos) * rotation_y(rot_y_deg) * scale(size), applied to [`unit_box`] space.
pub fn object_matrix(obj: &Object) -> Affine3A {
    Affine3A::from_scale_rotation_translation(
        Vec3::from_array(obj.size),
        Quat::from_rotation_y(obj.rot_y_deg.to_radians()),
        Vec3::from_array(obj.pos),
    )
}

/// Room-local unit direction toward a sun at compass azimuth and elevation (degrees).
pub fn sun_dir_room(bearing_deg: f64, azimuth_deg: f64, elevation_deg: f64) -> Vec3 {
    let a = (azimuth_deg - bearing_deg).to_radians();
    let h = elevation_deg.to_radians();
    Vec3::new((h.cos() * a.sin()) as f32, h.sin() as f32, (-h.cos() * a.cos()) as f32)
}

/// Inverse of [`sun_dir_room`]: (azimuth in [0, 360), elevation), degrees.
pub fn room_dir_to_azimuth_elevation(bearing_deg: f64, dir: Vec3) -> (f64, f64) {
    let (x, y, z) = (dir.x as f64, dir.y as f64, dir.z as f64);
    let elevation = y.atan2(x.hypot(z)).to_degrees();
    let azimuth = (x.atan2(-z).to_degrees() + bearing_deg).rem_euclid(360.0);
    (if azimuth < 360.0 { azimuth } else { 0.0 }, elevation)
}

/// Whether (x, z) lies on the floor (edges included).
pub fn point_in_floor(shell: &Shell, x: f32, z: f32) -> bool {
    shell.floor_rects.iter().any(|r| x >= r[0] && x <= r[2] && z >= r[1] && z <= r[3])
}
