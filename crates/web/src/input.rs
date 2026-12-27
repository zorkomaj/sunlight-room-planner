//! Pointer and keyboard input on the canvas.

use crate::app::{App, Change};
use crate::{now, ui, window, with_app};
use glam::{Vec2, Vec3};
use sunroom_scene::{ray_plane_y, ray_sphere_far, room_dir_to_azimuth_elevation};
use wasm_bindgen::JsCast;
use web_sys::{Event, HtmlElement, KeyboardEvent, MouseEvent, PointerEvent, WheelEvent};

/// Movement in CSS pixels before a press counts as a drag.
const CLICK_SLOP: f32 = 4.0;
const SUN_GRAB: f32 = 22.0;
const ORBIT_SPEED: f32 = 0.006;
const SNAP: f32 = 0.05;

/// What the held pointer is doing.
#[derive(Clone, Copy, Debug)]
pub enum Drag {
    None,
    /// Pressed, not moved yet. `object` is under the pointer.
    Press { start: Vec2, object: Option<u32> },
    Orbit { last: Vec2 },
    Pan { last: Vec2 },
    /// `offset` = object position minus the point grabbed on the plane at height `y`.
    Object { id: u32, start: Vec2, moving: bool, offset: Vec3, y: f32 },
    Sun,
}

fn position(e: &MouseEvent) -> Vec2 {
    Vec2::new(e.offset_x() as f32, e.offset_y() as f32)
}

pub fn init() {
    let Some(canvas) = ui::canvas() else { return };

    let target = canvas.clone();
    ui::listen(&canvas, "pointerdown", move |e: PointerEvent| {
        // Moves the focus out of the panel, so that keys act on the room. Runs other handlers.
        let _ = target.focus();
        if e.button() > 2 || !e.is_primary() {
            return;
        }
        let _ = target.set_pointer_capture(e.pointer_id());
        with_app(|app| press(app, position(&e), e.button() != 0 || e.shift_key()));
    });

    let target = canvas.clone();
    ui::listen(&canvas, "pointermove", move |e: PointerEvent| {
        if !e.is_primary() {
            return;
        }
        let cursor = with_app(|app| {
            drag(app, position(&e), e.ctrl_key());
            match app.drag {
                Drag::None if over_sun(app, position(&e)) => "grab",
                Drag::Sun | Drag::Pan { .. } | Drag::Object { moving: true, .. } => "grabbing",
                _ => "default",
            }
        });
        let _ = target.style().set_property("cursor", cursor.unwrap_or("default"));
    });
    ui::listen(&canvas, "pointerup", |e: PointerEvent| {
        if e.is_primary() {
            with_app(|app| release(app, true));
        }
    });
    ui::listen(&canvas, "pointercancel", |_: PointerEvent| {
        with_app(|app| release(app, false));
    });
    ui::listen(&canvas, "contextmenu", |e: Event| e.prevent_default());
    ui::listen(&canvas, "dblclick", |_: Event| {
        with_app(App::frame_room);
    });
    ui::listen_active(&canvas, "wheel", |e: WheelEvent| {
        e.prevent_default();
        let pixels = match e.delta_mode() {
            WheelEvent::DOM_DELTA_LINE => e.delta_y() * 33.0,
            WheelEvent::DOM_DELTA_PAGE => e.delta_y() * 400.0,
            _ => e.delta_y(),
        };
        with_app(|app| {
            app.camera.zoom((pixels.clamp(-400.0, 400.0) as f32 * 0.0012).exp());
            app.changed(Change::Camera);
        });
    });

    ui::listen(&window(), "keydown", |e: KeyboardEvent| {
        let typing = e
            .target()
            .and_then(|t| t.dyn_into::<HtmlElement>().ok())
            .is_some_and(|t| matches!(t.tag_name().as_str(), "INPUT" | "SELECT" | "TEXTAREA"));
        if (e.ctrl_key() || e.meta_key()) && !e.alt_key() {
            history_key(&e);
            return;
        }
        if typing || e.ctrl_key() || e.alt_key() || e.meta_key() {
            return;
        }
        let handled = with_app(|app| match (e.key().as_str(), app.selected) {
            ("Delete" | "Backspace", Some(id)) => {
                app.drag = Drag::None;
                app.edit(|app| {
                    app.scene.remove_object(id);
                    app.changed(Change::Objects);
                });
                true
            }
            ("Escape", Some(_)) => {
                app.selected = None;
                app.drag = Drag::None;
                app.changed(Change::Selection);
                true
            }
            _ => false,
        });
        if handled == Some(true) {
            e.prevent_default();
        }
    });

    ui::listen(&canvas, "webglcontextlost", |e: Event| {
        e.prevent_default();
        with_app(|app| {
            app.lost = true;
            app.save_now();
            app.notice = "The graphics driver restarted. Reload the page to go on.".into();
            ui::refresh(app);
        });
    });
    ui::listen(&canvas, "webglcontextrestored", |_: Event| {
        let _ = window().location().reload();
    });
    ui::listen(&window(), "pagehide", |_: Event| {
        with_app(App::save_now);
    });
}

/// Ctrl+Z, Ctrl+Shift+Z and Ctrl+Y. In a text or number field they stay the field's own undo.
fn history_key(e: &KeyboardEvent) {
    if ui::target(e).is_some_and(|t| ui::is_text_entry(&t)) {
        return;
    }
    let redo = match e.key().to_lowercase().as_str() {
        "z" => e.shift_key(),
        "y" => true,
        _ => return,
    };
    e.prevent_default();
    with_app(|app| if redo { app.redo() } else { app.undo() });
}

fn over_sun(app: &App, at: Vec2) -> bool {
    app.sun_marker().and_then(|p| app.to_screen(p)).is_some_and(|p| p.distance(at) <= SUN_GRAB)
}

fn press(app: &mut App, at: Vec2, pan: bool) {
    if pan {
        app.drag = Drag::Pan { last: at };
        return;
    }
    if over_sun(app, at) {
        app.history.begin(None, &app.scene, now());
        app.drag = Drag::Sun;
        return;
    }
    let object = app.pick(at);
    let grab = grab_selected(app, at, object);
    if grab.is_some() {
        app.history.begin(None, &app.scene, now());
    }
    app.drag = grab.unwrap_or(Drag::Press { start: at, object });
}

/// Starts moving the object under the pointer if it is the selected one.
fn grab_selected(app: &App, at: Vec2, object: Option<u32>) -> Option<Drag> {
    let o = app.scene.object(object.filter(|_| object == app.selected)?)?;
    let (origin, dir) = app.ray(at);
    let position = Vec3::from(o.pos);
    let grabbed = ray_plane_y(origin, dir, position.y)?;
    Some(Drag::Object { id: o.id, start: at, moving: false, offset: position - grabbed, y: position.y })
}

fn drag(app: &mut App, at: Vec2, snap: bool) {
    match app.drag {
        Drag::None => {}
        Drag::Press { start, .. } => {
            if at.distance(start) > CLICK_SLOP {
                app.drag = Drag::Orbit { last: start };
                drag(app, at, snap);
            }
        }
        Drag::Orbit { last } => {
            let d = (at - last) * ORBIT_SPEED;
            app.camera.orbit(-d.x, d.y);
            app.drag = Drag::Orbit { last: at };
            app.changed(Change::Camera);
        }
        Drag::Pan { last } => {
            let d = at - last;
            app.camera.pan(d.x, d.y, app.view_size.y);
            app.drag = Drag::Pan { last: at };
            app.changed(Change::Camera);
        }
        Drag::Object { id, start, moving, offset, y } => {
            if !moving && at.distance(start) <= CLICK_SLOP {
                return;
            }
            app.drag = Drag::Object { id, start, moving: true, offset, y };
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
        Drag::Sun => drag_sun(app, at),
    }
}

fn drag_sun(app: &mut App, at: Vec2) {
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

fn release(app: &mut App, click: bool) {
    let held = std::mem::replace(&mut app.drag, Drag::None);
    app.history.end();
    if let (true, Drag::Press { object, .. }) = (click, held)
        && app.selected != object
    {
        app.selected = object;
        app.changed(Change::Selection);
    }
}
