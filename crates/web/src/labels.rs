//! Sizes of the selection, as labels over the 3D view.

use crate::app::{App, RoomSel};
use crate::handles::side;
use glam::{Vec2, Vec3};
use sunroom_scene::{Side, window_quad};

/// Canvas position and text of each label; those behind the camera are left out.
pub fn collect(app: &App) -> Vec<(Vec2, String)> {
    let mut out = Vec::new();
    let mut add = |p: Vec3, shift: Vec2, text: String| {
        if let Some(at) = app.to_screen(p) {
            out.push((at + shift, text));
        }
    };
    if let Some(o) = app.selected.and_then(|id| app.scene.object(id)) {
        let [w, h, d] = o.size;
        let top = Vec3::from(o.pos) + Vec3::Y * h;
        add(top, Vec2::new(0.0, -64.0), format!("{w:.2} \u{d7} {h:.2} \u{d7} {d:.2} m"));
    }
    match app.room_sel {
        Some(RoomSel::Section(id)) => {
            let Some(s) = app.scene.section(id) else { return out };
            let eye = app.camera.eye();
            // The nearer edge of each pair: the walls above it are not drawn.
            let near = |a: Side, b: Side| {
                let (p, q) = (side(s, a).1, side(s, b).1);
                if p.distance(eye) < q.distance(eye) { p } else { q }
            };
            let middle = Vec3::new(s.x + s.w / 2.0, 0.0, s.z + s.d / 2.0);
            let center = app.to_screen(middle);
            for (p, length) in [(near(Side::North, Side::South), s.w), (near(Side::West, Side::East), s.d)] {
                // Just outside the edge, clear of its handle.
                let outward = match (app.to_screen(p), center) {
                    (Some(a), Some(b)) => {
                        let way = (a - b).normalize_or(Vec2::Y);
                        // Labels are wider than high.
                        way * (26.0 + 16.0 * way.x.abs())
                    }
                    _ => Vec2::ZERO,
                };
                add(p, outward, format!("{length:.2} m"));
            }
            add(middle + Vec3::Y * s.h, Vec2::new(44.0, -4.0), format!("{:.2} m", s.h));
        }
        Some(RoomSel::Window(id)) => {
            let Some(w) = app.scene.window(id) else { return out };
            let Some(q) = window_quad(&app.scene, w) else { return out };
            let text = format!("{:.2} \u{d7} {:.2} m, sill {:.2} m", w.width, w.height, w.sill);
            add(q.origin + q.u / 2.0 + q.v, Vec2::new(0.0, -22.0), text);
        }
        None => {}
    }
    out
}
