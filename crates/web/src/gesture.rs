//! What a held pointer does to the scene. Every gesture is computed from the state at the press, so
//! that the thing grabbed stays under the pointer and nothing drifts.

use crate::app::{App, Change, RoomSel};
use crate::handles::{self, Edge, Face, Handle, Kind};
use glam::{Vec2, Vec3};
use sunroom_scene::{Side, ray_plane_y, ray_sphere_far, room_dir_to_azimuth_elevation, wall_of};

/// Movement in CSS pixels before a press counts as a drag.
const CLICK_SLOP: f32 = 4.0;
const ORBIT_SPEED: f32 = 0.006;
const SNAP: f32 = 0.05;
const ROTATE_SNAP: f32 = 15.0;
/// Limits of the scene, needed here so that the opposite side stays put at a limit.
const OBJECT_SIZE: [f32; 2] = [0.05, 10.0];
const SECTION_SIZE: [f32; 2] = [1.0, 20.0];
const MIN_WINDOW: f32 = 0.2;

/// What the held pointer is doing.
#[derive(Clone, Copy, Debug)]
pub enum Drag {
    None,
    /// Pressed on the room or the sky, not moved yet. A click selects `section`.
    Press { start: Vec2, section: Option<u32> },
    Orbit { last: Vec2 },
    Pan { last: Vec2 },
    Sun,
    /// Holding something that moves once the pointer leaves the click slop.
    Held { start: Vec2, moving: bool, grab: Grab },
}

/// A line that a drag measures along: how far the pointer has gone since the press.
#[derive(Clone, Copy, Debug)]
pub struct Axis {
    anchor: Vec3,
    dir: Vec3,
    /// Where the press was on the line; None when the line points at the camera.
    from: Option<f32>,
    metres_per_pixel: f32,
}

/// Parameter of the point on the line that is closest to the ray.
fn along_line(anchor: Vec3, dir: Vec3, origin: Vec3, ray: Vec3) -> Option<f32> {
    let w = anchor - origin;
    let b = dir.dot(ray);
    let denom = 1.0 - b * b;
    if denom < 0.03 {
        return None;
    }
    let t = (b * ray.dot(w) - dir.dot(w)) / denom;
    // Behind the camera the answer is meaningless.
    (b * t + ray.dot(w) > 0.0).then_some(t)
}

impl Axis {
    fn new(app: &App, anchor: Vec3, dir: Vec3, at: Vec2) -> Axis {
        let (origin, ray) = app.ray(at);
        // Height seen from nearly above: a pixel would be a big step, so the screen is used instead.
        let steep = dir.y > 0.9 && ray.y * ray.y > 0.85;
        let from = along_line(anchor, dir, origin, ray).filter(|_| !steep);
        Axis { anchor, dir, from, metres_per_pixel: app.metres_per_pixel(anchor) }
    }

    /// Metres moved along the line; None when this position says nothing.
    fn moved(&self, app: &App, start: Vec2, at: Vec2) -> Option<f32> {
        match self.from {
            Some(from) => {
                let (origin, ray) = app.ray(at);
                along_line(self.anchor, self.dir, origin, ray).map(|t| (t - from).clamp(-60.0, 60.0))
            }
            // Looking straight down a vertical line: up on screen is up.
            None => (self.dir.y > 0.9).then_some((start.y - at.y) * self.metres_per_pixel),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Grab {
    /// An object's body. `offset` = position minus the grabbed point on the plane at height `y`.
    Body { id: u32, offset: Vec3, y: f32 },
    Face { id: u32, face: Face, axis: Axis, pos: Vec3, size: Vec3 },
    Rotate { id: u32, center: Vec3, from: f32, rot: f32 },
    Lift { id: u32, axis: Axis, y: f32 },
    /// `rect` = x, z, w, d.
    SectionSide { id: u32, side: Side, axis: Axis, rect: [f32; 4] },
    SectionHeight { id: u32, axis: Axis, h: f32 },
    SectionMove { id: u32, offset: Vec3 },
    /// `edge` None moves the window. `rect` = offset, width, sill, height; `from` = the press on the
    /// wall plane as (along, up).
    Window { id: u32, edge: Option<Edge>, rect: [f32; 4], from: Vec2 },
}

/// Grabs an object by its body, at the point of it that was pressed, so that this point stays
/// under the pointer. Near the horizon that plane is useless; then the foot's plane is used.
pub fn body(app: &App, id: u32, at: Vec2, point: Vec3) -> Option<Drag> {
    let o = app.scene.object(id)?;
    let (origin, dir) = app.ray(at);
    let position = Vec3::from(o.pos);
    let y = if dir.y.abs() > 0.15 { point.y } else { position.y };
    let grabbed = ray_plane_y(origin, dir, y)?;
    let offset = position - grabbed;
    Some(Drag::Held { start: at, moving: false, grab: Grab::Body { id, offset, y } })
}

/// Where the ray through `at` meets the wall of a window, as (along the wall, height).
fn on_wall(app: &App, id: u32, at: Vec2) -> Option<Vec2> {
    let w = app.scene.window(id)?;
    let (line, ..) = wall_of(app.scene.section(w.section)?, w.side);
    let (origin, dir) = app.ray(at);
    let crosses = matches!(w.side, Side::North | Side::South);
    let axis = if crosses { 2 } else { 0 };
    let t = (line - origin[axis]) / dir[axis];
    let p = origin + dir * t;
    (t.is_finite() && t > 0.0 && t < 200.0).then(|| Vec2::new(if crosses { p.x } else { p.z }, p.y))
}

pub fn window(app: &App, id: u32, at: Vec2, edge: Option<Edge>) -> Option<Drag> {
    let w = app.scene.window(id)?;
    let from = on_wall(app, id, at)?;
    let rect = [w.offset, w.width, w.sill, w.height];
    Some(Drag::Held { start: at, moving: false, grab: Grab::Window { id, edge, rect, from } })
}

/// Grabs a handle of the selection.
pub fn handle(app: &mut App, h: Handle, at: Vec2) -> Option<Drag> {
    let object = app.selected.and_then(|id| app.scene.object(id));
    let section = match app.room_sel {
        Some(RoomSel::Section(id)) => app.scene.section(id),
        _ => None,
    };
    let grab = match h.kind {
        Kind::Face(face) => {
            let o = object?;
            let axis = Axis::new(app, h.anchor, handles::face(o, face).0, at);
            Grab::Face { id: o.id, face, axis, pos: o.pos.into(), size: o.size.into() }
        }
        Kind::Lift => {
            let o = object?;
            Grab::Lift { id: o.id, axis: Axis::new(app, h.anchor, Vec3::Y, at), y: o.pos[1] }
        }
        Kind::Rotate => {
            let o = object?;
            let center = Vec3::from(o.pos);
            let from = angle_at(app, center, at)?;
            Grab::Rotate { id: o.id, center, from, rot: o.rot_y_deg }
        }
        Kind::SectionSide(side) => {
            let s = section?;
            let axis = Axis::new(app, h.anchor, handles::side(s, side).0, at);
            Grab::SectionSide { id: s.id, side, axis, rect: [s.x, s.z, s.w, s.d] }
        }
        Kind::SectionHeight => {
            let s = section?;
            Grab::SectionHeight { id: s.id, axis: Axis::new(app, h.anchor, Vec3::Y, at), h: s.h }
        }
        Kind::SectionMove => {
            let s = section?;
            let (origin, dir) = app.ray(at);
            let offset = Vec3::new(s.x, 0.0, s.z) - ray_plane_y(origin, dir, 0.0)?;
            Grab::SectionMove { id: s.id, offset }
        }
        Kind::WindowEdge(edge) => {
            let Some(RoomSel::Window(id)) = app.room_sel else { return None };
            return window(app, id, at, Some(edge));
        }
    };
    app.windows_before = app.scene.windows.clone();
    Some(Drag::Held { start: at, moving: false, grab })
}

/// Angle about the vertical through `center`, of the point under `at` on the plane at its height.
/// Grows the way an object's rotation does.
fn angle_at(app: &App, center: Vec3, at: Vec2) -> Option<f32> {
    let (origin, dir) = app.ray(at);
    let d = ray_plane_y(origin, dir, center.y)? - center;
    Some((-d.z).atan2(d.x).to_degrees())
}

fn snapped(v: f32, step: f32) -> f32 {
    ((v / step) as f64).round() as f32 * step
}

/// Snaps to the 5 cm grid without leaving float noise behind.
fn grid(v: f32) -> f32 {
    ((v as f64 * 20.0).round() / 20.0) as f32
}

/// The pointer moved to `at`. `snap` = Ctrl is held, `even` = Shift.
pub fn drag(app: &mut App, at: Vec2, snap: bool, even: bool) {
    match app.drag {
        Drag::None => {}
        Drag::Press { start, .. } => {
            if at.distance(start) > CLICK_SLOP {
                app.drag = Drag::Orbit { last: start };
                drag(app, at, snap, even);
            }
        }
        Drag::Orbit { last } => {
            let d = (at - last) * ORBIT_SPEED;
            app.camera.orbit(-d.x, d.y);
            app.camera_goal = None;
            app.drag = Drag::Orbit { last: at };
            app.changed(Change::Camera);
        }
        Drag::Pan { last } => {
            let d = at - last;
            app.camera.pan(d.x, d.y, app.view_size.y);
            app.camera_goal = None;
            app.drag = Drag::Pan { last: at };
            app.changed(Change::Camera);
        }
        Drag::Sun => sun(app, at),
        Drag::Held { start, moving, grab } => {
            if !moving && at.distance(start) <= CLICK_SLOP {
                return;
            }
            app.drag = Drag::Held { start, moving: true, grab };
            apply(app, grab, start, at, snap, even);
        }
    }
}

fn apply(app: &mut App, grab: Grab, start: Vec2, at: Vec2, snap: bool, even: bool) {
    match grab {
        Grab::Body { id, offset, y } => {
            let (origin, dir) = app.ray(at);
            // Near the horizon the plane is hit far away; ignore that instead of losing the object.
            let Some(p) = ray_plane_y(origin, dir, y).filter(|p| p.distance(origin) < 150.0) else { return };
            let mut p = p + offset;
            if snap {
                p = (p / SNAP).round() * SNAP;
            }
            if let Some(o) = app.scene.object_mut(id) {
                (o.pos[0], o.pos[2]) = (p.x, p.z);
                app.changed(Change::Objects);
            }
        }
        Grab::Face { id, face, axis, pos, size } => {
            let Some(moved) = axis.moved(app, start, at) else { return };
            let k = match face {
                Face::PosX | Face::NegX => 0,
                Face::Top => 1,
                Face::PosZ | Face::NegZ => 2,
            };
            let (mut new_pos, mut new_size) = (pos, size);
            if even {
                // About the foot's centre, where a side face is only half the width away.
                let reach = if k == 1 { moved } else { 2.0 * moved };
                let mut wanted = size[k] + reach;
                if snap {
                    wanted = snapped(wanted, SNAP);
                }
                let least = OBJECT_SIZE[0] / size.min_element();
                let most = OBJECT_SIZE[1] / size.max_element();
                new_size = size * (wanted / size[k]).clamp(least, most.max(least));
            } else {
                let mut wanted = size[k] + moved;
                if snap {
                    wanted = snapped(wanted, SNAP);
                }
                new_size[k] = wanted.clamp(OBJECT_SIZE[0], OBJECT_SIZE[1]);
                if face != Face::Top {
                    new_pos += axis.dir * (new_size[k] - size[k]) / 2.0;
                }
            }
            if let Some(o) = app.scene.object_mut(id) {
                (o.pos, o.size) = (new_pos.into(), new_size.into());
                app.changed(Change::Objects);
            }
        }
        Grab::Rotate { id, center, from, rot } => {
            let Some(angle) = angle_at(app, center, at) else { return };
            let mut turned = rot + angle - from;
            if snap {
                turned = snapped(turned, ROTATE_SNAP);
            }
            let turned = (turned + 180.0).rem_euclid(360.0) - 180.0;
            if let Some(o) = app.scene.object_mut(id) {
                o.rot_y_deg = if turned == -180.0 { 180.0 } else { turned };
                app.changed(Change::Objects);
            }
        }
        Grab::Lift { id, axis, y } => {
            let Some(moved) = axis.moved(app, start, at) else { return };
            let mut up = y + moved;
            if snap {
                up = snapped(up, SNAP);
            }
            if let Some(o) = app.scene.object_mut(id) {
                o.pos[1] = up.max(0.0);
                app.changed(Change::Objects);
            }
        }
        Grab::SectionSide { id, side, axis, rect: [x, z, w, d] } => {
            let Some(moved) = axis.moved(app, start, at) else { return };
            let fit = |len: f32| grid(len + moved).clamp(SECTION_SIZE[0], SECTION_SIZE[1]);
            app.scene.windows = app.windows_before.clone();
            if let Some(s) = app.scene.section_mut(id) {
                (s.x, s.z, s.w, s.d) = (x, z, w, d);
                match side {
                    Side::East => s.w = fit(w),
                    Side::West => {
                        s.w = fit(w);
                        s.x = x + w - s.w;
                    }
                    Side::South => s.d = fit(d),
                    Side::North => {
                        s.d = fit(d);
                        s.z = z + d - s.d;
                    }
                }
                app.changed(Change::Shell);
            }
        }
        Grab::SectionHeight { id, axis, h } => {
            let Some(moved) = axis.moved(app, start, at) else { return };
            app.scene.windows = app.windows_before.clone();
            let top = app.scene.settings.max_ceiling;
            if let Some(s) = app.scene.section_mut(id) {
                s.h = grid(h + moved).clamp(2.0, top);
                app.changed(Change::Shell);
            }
        }
        Grab::SectionMove { id, offset } => {
            let (origin, dir) = app.ray(at);
            let Some(p) = ray_plane_y(origin, dir, 0.0).filter(|p| p.distance(origin) < 150.0) else { return };
            if let Some(s) = app.scene.section_mut(id) {
                (s.x, s.z) = (grid(p.x + offset.x), grid(p.z + offset.z));
                app.changed(Change::Shell);
            }
        }
        Grab::Window { id, edge, rect, from } => {
            let Some(p) = on_wall(app, id, at) else { return };
            window_to(app, id, edge, rect, p - from);
        }
    }
}

fn window_to(app: &mut App, id: u32, edge: Option<Edge>, rect: [f32; 4], moved: Vec2) {
    let [offset, width, sill, height] = rect;
    let Some(w) = app.scene.window(id) else { return };
    let Some(s) = app.scene.section(w.section) else { return };
    let (len, ceiling) = (wall_of(s, w.side).2, s.h);
    // The largest value wins when the limits cross, as on a very low wall.
    let limit = |v: f32, lo: f32, hi: f32| v.min(hi).max(lo);
    let Some(w) = app.scene.window_mut(id) else { return };
    match edge {
        None => {
            w.offset = limit(grid(offset + moved.x), 0.0, len - width);
            w.sill = limit(grid(sill + moved.y), 0.0, ceiling - height - 0.05);
        }
        Some(Edge::High) => w.width = limit(grid(width + moved.x), MIN_WINDOW, len - offset),
        Some(Edge::Low) => {
            w.width = limit(grid(width - moved.x), MIN_WINDOW, offset + width);
            w.offset = offset + width - w.width;
        }
        Some(Edge::Top) => {
            w.height = limit(grid(height + moved.y), MIN_WINDOW, (ceiling - 0.05 - sill).min(ceiling - 0.1));
        }
        Some(Edge::Bottom) => {
            w.height = limit(grid(height - moved.y), MIN_WINDOW, (sill + height).min(ceiling - 0.1));
            w.sill = (sill + height - w.height).max(0.0);
        }
    }
    app.changed(Change::Shell);
}

/// Drags the sun marker over its dome.
fn sun(app: &mut App, at: Vec2) {
    let (origin, dir) = app.ray(at);
    let (center, radius) = app.dome();
    let current = center + app.sun.dir * radius;
    let middle = (center - origin).dot(dir);
    let point = match ray_sphere_far(origin, dir, center, radius) {
        Some(far) => {
            // The marker can be on the near half of the dome: stay on the half it is on.
            let near_t = 2.0 * middle - (far - origin).dot(dir);
            let near = origin + dir * near_t;
            if near_t > 0.0 && near.distance(current) < far.distance(current) { near } else { far }
        }
        // Outside the dome's outline: the nearest point on it.
        None => origin + dir * middle.max(0.0),
    };
    let to_sun = (point - center).normalize_or_zero();
    if to_sun == Vec3::ZERO {
        return;
    }
    let (azimuth, elevation) = room_dir_to_azimuth_elevation(app.scene.location.bearing_deg, to_sun);
    app.scene.settings.manual_sun = Some([azimuth, elevation.max(0.5)]);
    app.play = None;
    app.changed(Change::Sun);
}
