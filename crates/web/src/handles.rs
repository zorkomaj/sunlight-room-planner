//! The drag handles of the selection: where they are, which one is under the pointer and how they
//! are drawn. They keep their size on screen and are picked in screen space.

use crate::app::{App, RoomSel};
use crate::overlay::Overlay;
use glam::{Quat, Vec2, Vec3, Vec4};
use sunroom_scene::{Object, Section, Side, window_quad};

/// How close in CSS pixels the pointer has to be.
const PICK: f32 = 14.0;

/// A face of an object's box.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Face {
    PosX,
    NegX,
    PosZ,
    NegZ,
    Top,
}

/// An edge of a window. `Low` and `High` are along the wall, in the direction offsets run.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge {
    Low,
    High,
    Bottom,
    Top,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Face(Face),
    Rotate,
    Lift,
    SectionSide(Side),
    SectionHeight,
    SectionMove,
    WindowEdge(Edge),
}

impl Kind {
    pub fn cursor(self) -> &'static str {
        match self {
            Kind::Face(Face::Top) | Kind::Lift | Kind::SectionHeight => "ns-resize",
            Kind::Face(_) => "ew-resize",
            Kind::Rotate => "grab",
            Kind::SectionSide(Side::North | Side::South) => "ns-resize",
            Kind::SectionSide(_) => "ew-resize",
            Kind::SectionMove => "move",
            Kind::WindowEdge(Edge::Low | Edge::High) => "ew-resize",
            Kind::WindowEdge(_) => "ns-resize",
        }
    }
}

#[derive(Clone, Copy)]
pub struct Handle {
    pub kind: Kind,
    /// CSS pixels on the canvas.
    pub screen: Vec2,
    /// The point in the room that the handle stands for, and that drags measure from.
    pub anchor: Vec3,
    /// A line is drawn from here to the handle.
    stem: Option<Vec3>,
}

/// Outward direction of a face, and the centre of the face.
pub fn face(o: &Object, face: Face) -> (Vec3, Vec3) {
    let turn = Quat::from_rotation_y(o.rot_y_deg.to_radians());
    let [w, h, d] = o.size;
    let (axis, half) = match face {
        Face::PosX => (turn * Vec3::X, w / 2.0),
        Face::NegX => (turn * Vec3::NEG_X, w / 2.0),
        Face::PosZ => (turn * Vec3::Z, d / 2.0),
        Face::NegZ => (turn * Vec3::NEG_Z, d / 2.0),
        Face::Top => (Vec3::Y, h / 2.0),
    };
    (axis, Vec3::from(o.pos) + Vec3::Y * (h / 2.0) + axis * half)
}

/// Outward direction of a side of a section, and the middle of it on the floor.
pub fn side(s: &Section, side: Side) -> (Vec3, Vec3) {
    let (cx, cz) = (s.x + s.w / 2.0, s.z + s.d / 2.0);
    match side {
        Side::North => (Vec3::NEG_Z, Vec3::new(cx, 0.0, s.z)),
        Side::South => (Vec3::Z, Vec3::new(cx, 0.0, s.z + s.d)),
        Side::West => (Vec3::NEG_X, Vec3::new(s.x, 0.0, cz)),
        Side::East => (Vec3::X, Vec3::new(s.x + s.w, 0.0, cz)),
    }
}

/// The handles of the current selection; those behind the camera are left out.
pub fn handles(app: &App) -> Vec<Handle> {
    let mut out = Vec::new();
    let add = |out: &mut Vec<Handle>, kind, anchor: Vec3| {
        if let Some(screen) = app.to_screen(anchor) {
            out.push(Handle { kind, screen, anchor, stem: None });
        }
    };
    if let Some(o) = app.selected.and_then(|id| app.scene.object(id)) {
        for f in [Face::PosX, Face::NegX, Face::PosZ, Face::NegZ, Face::Top] {
            add(&mut out, Kind::Face(f), face(o, f).1);
        }
        let pos = Vec3::from(o.pos);
        let [w, h, d] = o.size;
        // A knob beyond one corner of the foot, and an arrow above the top.
        let corner = pos + Quat::from_rotation_y(o.rot_y_deg.to_radians()) * Vec3::new(w / 2.0, 0.0, d / 2.0);
        if let (Some(c), Some(m)) = (app.to_screen(corner), app.to_screen(pos)) {
            let screen = c + (c - m).normalize_or(Vec2::Y) * 24.0;
            out.push(Handle { kind: Kind::Rotate, screen, anchor: corner, stem: Some(corner) });
        }
        let top = pos + Vec3::Y * h;
        if let Some(screen) = app.to_screen(top) {
            let screen = screen - Vec2::new(0.0, 34.0);
            out.push(Handle { kind: Kind::Lift, screen, anchor: top, stem: Some(top) });
        }
    }
    match app.room_sel {
        Some(RoomSel::Section(id)) => {
            let Some(s) = app.scene.section(id) else { return out };
            for way in [Side::North, Side::East, Side::South, Side::West] {
                add(&mut out, Kind::SectionSide(way), side(s, way).1);
            }
            let middle = Vec3::new(s.x + s.w / 2.0, 0.0, s.z + s.d / 2.0);
            add(&mut out, Kind::SectionMove, middle);
            let top = middle + Vec3::Y * s.h;
            if let (Some(mut screen), Some(floor)) = (app.to_screen(top), app.to_screen(middle)) {
                // Seen from straight above the two would cover each other.
                if screen.distance(floor) < 2.0 * PICK {
                    screen = floor - Vec2::new(0.0, 2.0 * PICK + 4.0);
                }
                out.push(Handle { kind: Kind::SectionHeight, screen, anchor: top, stem: None });
            }
        }
        Some(RoomSel::Window(id)) => {
            let Some(w) = app.scene.window(id) else { return out };
            let Some(q) = window_quad(&app.scene, w) else { return out };
            let middle = q.origin + (q.u + q.v) / 2.0;
            // `u` runs against the offsets on south and west walls.
            let along = if matches!(w.side, Side::South | Side::West) { -q.u } else { q.u };
            add(&mut out, Kind::WindowEdge(Edge::Low), middle - along / 2.0);
            add(&mut out, Kind::WindowEdge(Edge::High), middle + along / 2.0);
            add(&mut out, Kind::WindowEdge(Edge::Bottom), middle - q.v / 2.0);
            add(&mut out, Kind::WindowEdge(Edge::Top), middle + q.v / 2.0);
        }
        None => {}
    }
    out
}

/// The handle under the pointer.
pub fn nearest(app: &App, at: Vec2) -> Option<Handle> {
    handles(app)
        .into_iter()
        .filter(|h| h.screen.distance(at) <= PICK)
        .min_by(|a, b| a.screen.distance(at).total_cmp(&b.screen.distance(at)))
}

pub fn draw(app: &App, overlay: &mut Overlay, scale: f32) {
    let dark = Vec4::new(0.08, 0.09, 0.11, 1.0);
    for h in handles(app) {
        let at = app.at_screen(h.screen, h.anchor);
        let color = match h.kind {
            Kind::Rotate => Vec4::new(0.30, 0.66, 1.0, 1.0),
            Kind::Lift | Kind::SectionHeight => Vec4::new(0.36, 0.86, 0.45, 1.0),
            Kind::SectionMove => Vec4::new(0.30, 0.66, 1.0, 1.0),
            _ => Vec4::new(1.0, 0.97, 0.90, 1.0),
        };
        if let Some(from) = h.stem {
            overlay.line(from, at, 1.5 * scale, color, true);
        }
        overlay.disc(at, 7.0 * scale, dark, dark);
        overlay.disc(at, 5.0 * scale, color, color);
        // Arrow heads on the handles that go up and down, a ring on the one that turns.
        match h.kind {
            Kind::Lift | Kind::SectionHeight => {
                let tip = app.at_screen(h.screen - Vec2::new(0.0, 13.0), h.anchor);
                for x in [-5.0, 5.0] {
                    let wing = app.at_screen(h.screen + Vec2::new(x, -7.0), h.anchor);
                    overlay.line(wing, tip, 2.0 * scale, color, true);
                }
            }
            Kind::Rotate => overlay.disc(at, 2.0 * scale, dark, dark),
            _ => {}
        }
    }
}
