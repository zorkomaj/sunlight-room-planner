//! Pointer and keyboard input on the canvas.

use crate::app::{App, Change, RoomSel};
use crate::editor::turn;
use crate::gesture::{self, Drag};
use crate::toast::{self, Tone};
use crate::{handles, now, ui, window, with_app};
use glam::{Vec2, Vec3};
use sunroom_scene::{opening_window, ray_quad};
use wasm_bindgen::JsCast;
use web_sys::{Event, HtmlElement, KeyboardEvent, MouseEvent, PointerEvent, WheelEvent};

const SUN_GRAB: f32 = 22.0;
const NUDGE: f32 = 0.05;
const BIG_NUDGE: f32 = 0.5;

/// What is seen at a canvas position.
enum Pick {
    Object(u32, Vec3),
    Window(u32),
    Section(u32),
    Nothing,
}

fn pick(app: &App, at: Vec2) -> Pick {
    let (origin, dir) = app.ray(at);
    let hit = app.first_hit(origin, dir);
    let reach = hit.map_or(f32::INFINITY, |h| h.1);
    // A window is a hole, so it has to be tested on its own. Only those in walls that are drawn.
    let opening = app
        .shell
        .openings
        .iter()
        .filter(|q| q.u.cross(q.v).dot(dir) < 0.0)
        .filter_map(|q| Some((ray_quad(origin, dir, q)?, q)))
        .filter(|(t, _)| *t < reach + 1e-3)
        .min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some(id) = opening.and_then(|(_, q)| opening_window(&app.scene, q)) {
        return Pick::Window(id);
    }
    match hit {
        None => Pick::Nothing,
        Some((0, _, point, normal)) => section_at(app, point + normal * 0.02).map_or(Pick::Nothing, Pick::Section),
        Some((id, _, point, _)) => Pick::Object(id, point),
    }
}

/// The section a point of the room belongs to; the smallest where they overlap.
fn section_at(app: &App, p: Vec3) -> Option<u32> {
    let inside = app.scene.sections.iter().filter(|s| p.x >= s.x && p.x <= s.x + s.w && p.z >= s.z && p.z <= s.z + s.d);
    // One that reaches up to the point wins over a lower one below it.
    inside.min_by(|a, b| (p.y > a.h, a.w * a.d).partial_cmp(&(p.y > b.h, b.w * b.d)).unwrap_or(std::cmp::Ordering::Equal))
        .map(|s| s.id)
}

fn position(e: &MouseEvent) -> Vec2 {
    Vec2::new(e.offset_x() as f32, e.offset_y() as f32)
}

/// The cursor over `at`.
fn cursor(app: &App, at: Vec2) -> &'static str {
    match app.drag {
        Drag::Sun | Drag::Pan { .. } | Drag::Held { moving: true, .. } => "grabbing",
        Drag::Orbit { .. } => "default",
        _ => {
            if let Some(h) = handles::nearest(app, at) {
                h.kind.cursor()
            } else if over_sun(app, at) {
                "grab"
            } else {
                match pick(app, at) {
                    Pick::Object(..) => "grab",
                    Pick::Window(id) if app.room_sel == Some(RoomSel::Window(id)) => "move",
                    Pick::Window(_) => "pointer",
                    _ => "default",
                }
            }
        }
    }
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
        with_app(|app| press(app, position(&e), e.button() != 0, e.shift_key()));
    });

    let target = canvas.clone();
    ui::listen(&canvas, "pointermove", move |e: PointerEvent| {
        if !e.is_primary() {
            return;
        }
        let shape = with_app(|app| {
            gesture::drag(app, position(&e), e.ctrl_key() || e.meta_key(), e.shift_key());
            cursor(app, position(&e))
        });
        let _ = target.style().set_property("cursor", shape.unwrap_or("default"));
    });
    let target = canvas.clone();
    ui::listen(&canvas, "pointerup", move |e: PointerEvent| {
        if e.is_primary() {
            let shape = with_app(|app| {
                release(app, true);
                cursor(app, position(&e))
            });
            let _ = target.style().set_property("cursor", shape.unwrap_or("default"));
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
            app.camera_goal = None;
            app.changed(Change::Camera);
        });
    });

    ui::listen(&window(), "keydown", |e: KeyboardEvent| {
        let typing = e
            .target()
            .and_then(|t| t.dyn_into::<HtmlElement>().ok())
            .is_some_and(|t| matches!(t.tag_name().as_str(), "INPUT" | "SELECT" | "TEXTAREA"));
        if (e.ctrl_key() || e.meta_key()) && !e.alt_key() {
            control_key(&e);
            return;
        }
        if typing || e.ctrl_key() || e.alt_key() || e.meta_key() {
            return;
        }
        if with_app(|app| key(app, &e.key(), e.shift_key())) == Some(true) {
            e.prevent_default();
        }
    });

    ui::listen(&canvas, "webglcontextlost", |e: Event| {
        e.prevent_default();
        with_app(|app| {
            app.lost = true;
            app.save_now();
        });
        toast::show("The graphics driver restarted. Reload the page to go on.", Tone::Error);
    });
    ui::listen(&canvas, "webglcontextrestored", |_: Event| {
        let _ = window().location().reload();
    });
    ui::listen(&window(), "pagehide", |_: Event| {
        with_app(App::save_now);
    });
}

/// A key without Ctrl. Returns true when it did something.
fn key(app: &mut App, key: &str, shift: bool) -> bool {
    match key {
        "Escape" if app.selected.is_some() || app.room_sel.is_some() => {
            app.drag = Drag::None;
            app.select(None, None);
            true
        }
        "Delete" | "Backspace" => delete(app),
        _ => app.selected.is_some_and(|id| object_key(app, id, key, shift)),
    }
}

fn delete(app: &mut App) -> bool {
    let (object, room) = (app.selected, app.room_sel);
    let removable = match room {
        Some(RoomSel::Section(_)) => app.scene.sections.len() > 1,
        Some(RoomSel::Window(_)) => true,
        None => object.is_some(),
    };
    if !removable {
        return false;
    }
    app.drag = Drag::None;
    app.edit(|app| {
        let kind = match room {
            Some(RoomSel::Section(id)) => {
                app.scene.remove_section(id);
                Change::Shell
            }
            Some(RoomSel::Window(id)) => {
                app.scene.remove_window(id);
                Change::Shell
            }
            None => {
                if let Some(id) = object {
                    app.scene.remove_object(id);
                }
                Change::Objects
            }
        };
        app.changed(kind);
    });
    true
}

/// Arrows, R and PageUp/PageDown on the selected object.
fn object_key(app: &mut App, id: u32, key: &str, shift: bool) -> bool {
    // The floor direction the camera looks in, and the one to its right, both along an axis.
    let (sin, cos) = app.camera.yaw.sin_cos();
    let axis = |x: f32, z: f32| if x.abs() > z.abs() { Vec3::X * x.signum() } else { Vec3::Z * z.signum() };
    let (forward, right) = (axis(-sin, -cos), axis(cos, -sin));
    let step = if shift { BIG_NUDGE } else { NUDGE };
    let (shift_by, rotate) = match key {
        "ArrowUp" => (forward * step, 0.0),
        "ArrowDown" => (forward * -step, 0.0),
        "ArrowRight" => (right * step, 0.0),
        "ArrowLeft" => (right * -step, 0.0),
        "PageUp" => (Vec3::Y * NUDGE, 0.0),
        "PageDown" => (Vec3::Y * -NUDGE, 0.0),
        "r" | "R" => (Vec3::ZERO, if shift { -90.0 } else { 90.0 }),
        _ => return false,
    };
    let change = |app: &mut App| {
        if let Some(o) = app.scene.object_mut(id) {
            o.pos = (Vec3::from(o.pos) + shift_by).into();
            if rotate != 0.0 {
                turn(o, rotate);
            }
            app.changed(Change::Objects);
        }
    };
    // Held or quickly repeated nudges are undone together; every turn on its own.
    if rotate == 0.0 { app.edit_field(&format!("nudge:{id}"), change) } else { app.edit(change) }
    true
}

/// Ctrl+Z, Ctrl+Shift+Z, Ctrl+Y and Ctrl+D. In a text or number field they stay the field's own.
fn control_key(e: &KeyboardEvent) {
    if ui::target(e).is_some_and(|t| ui::is_text_entry(&t)) {
        return;
    }
    let letter = e.key().to_lowercase();
    if letter == "d" {
        e.prevent_default();
        with_app(|app| {
            let Some(id) = app.selected else { return };
            app.edit(|app| {
                let copy = app.scene.duplicate_object(id);
                app.select_new(copy);
                app.changed(Change::Objects);
            });
        });
        return;
    }
    let redo = match letter.as_str() {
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

fn press(app: &mut App, at: Vec2, pan: bool, shift: bool) {
    app.camera_goal = None;
    if pan {
        app.drag = Drag::Pan { last: at };
        return;
    }
    // Handles come first; Shift on one of them scales, elsewhere it pans.
    if let Some(h) = handles::nearest(app, at) {
        app.history.begin(None, &app.scene, now());
        app.drag = gesture::handle(app, h, at).unwrap_or(Drag::None);
        return;
    }
    if shift {
        app.drag = Drag::Pan { last: at };
        return;
    }
    if over_sun(app, at) {
        app.history.begin(None, &app.scene, now());
        app.drag = Drag::Sun;
        return;
    }
    let held = match pick(app, at) {
        Pick::Object(id, point) => {
            app.select_seen(Some(id), None);
            gesture::body(app, id, at, point)
        }
        Pick::Window(id) => {
            app.select_seen(None, Some(RoomSel::Window(id)));
            gesture::window(app, id, at, None)
        }
        Pick::Section(id) => Some(Drag::Press { start: at, section: Some(id) }),
        Pick::Nothing => Some(Drag::Press { start: at, section: None }),
    };
    app.history.begin(None, &app.scene, now());
    app.drag = held.unwrap_or(Drag::None);
}

fn release(app: &mut App, click: bool) {
    let held = std::mem::replace(&mut app.drag, Drag::None);
    app.history.end();
    if let (true, Drag::Press { section, .. }) = (click, held) {
        app.select_seen(None, section.map(RoomSel::Section));
    }
}
