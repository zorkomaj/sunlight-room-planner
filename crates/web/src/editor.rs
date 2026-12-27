//! The editable lists of the panel: sections, windows, objects and the selected object.
//!
//! Each list is rebuilt only when its structure changes; otherwise the values are written into the
//! existing controls. A row carries `data-id`, a control `data-field` and a button `data-act`.
//! The HTML holds no text from the room: names are written into the controls afterwards.

use crate::app::{mesh_key, App, Change, RoomSel};
use crate::{ui, with_app};
use sunroom_scene::{Object, ObjectKind, Scene, Side};
use web_sys::{Element, Event};

struct List {
    /// Id of the container.
    id: &'static str,
    /// What an edit of a field touches.
    kind: Change,
    /// Ids of the rows to show.
    rows: fn(&App) -> Vec<u32>,
    /// Anything besides the row ids that changes the HTML.
    shape: fn(&App) -> String,
    html: fn(&Scene, id: u32, index: usize) -> String,
    get: fn(&Scene, id: u32, field: &str) -> Option<String>,
    set: fn(&mut Scene, id: u32, field: &str, text: &str) -> bool,
}

const LISTS: [List; 4] = [
    List {
        id: "sections-panel",
        kind: Change::Shell,
        rows: |app| app.scene.sections.iter().map(|s| s.id).collect(),
        shape: |_| String::new(),
        html: section_html,
        get: section_get,
        set: section_set,
    },
    List {
        id: "windows-panel",
        kind: Change::Shell,
        rows: |app| app.scene.windows.iter().map(|w| w.id).collect(),
        // The section choices.
        shape: |app| format!("{:?}", app.scene.sections.iter().map(|s| s.id).collect::<Vec<_>>()),
        html: window_html,
        get: window_get,
        set: window_set,
    },
    List {
        id: "objects-panel",
        kind: Change::Objects,
        rows: |app| app.scene.objects.iter().map(|o| o.id).collect(),
        shape: |_| String::new(),
        html: |_, id, _| {
            format!(
                "<div class=\"object\" data-id=\"{id}\">\
                 <button type=\"button\" class=\"pick\" data-act=\"select\" data-field=\"name\"></button>\
                 <button type=\"button\" class=\"small\" data-act=\"delete\" aria-label=\"Delete\" title=\"Delete\">&times;</button></div>"
            )
        },
        get: object_get,
        set: object_set,
    },
    List {
        id: "selection-panel",
        kind: Change::Objects,
        rows: |app| app.selected.into_iter().collect(),
        shape: |app| {
            let kind = app.selected.and_then(|id| app.scene.object(id)).map(|o| &o.kind);
            matches!(kind, Some(ObjectKind::Model { .. })).to_string()
        },
        html: selection_html,
        get: object_get,
        set: object_set,
    },
];

const SIDES: [(Side, &str); 4] =
    [(Side::North, "North"), (Side::East, "East"), (Side::South, "South"), (Side::West, "West")];

fn side_name(side: Side) -> &'static str {
    SIDES.iter().find(|(s, _)| *s == side).map_or("North", |(_, name)| name)
}

fn side_of(name: &str) -> Option<Side> {
    SIDES.iter().find(|(_, n)| *n == name).map(|(side, _)| *side)
}

fn field(label: &str, name: &str, attributes: &str) -> String {
    format!("<label>{label}<input type=\"number\" data-field=\"{name}\" {attributes}></label>")
}

fn button(label: &str, act: &str, title: &str) -> String {
    format!("<button type=\"button\" data-act=\"{act}\" title=\"{title}\">{label}</button>")
}

fn number(text: &str) -> Option<f32> {
    text.trim().parse::<f32>().ok().filter(|v| v.is_finite())
}

/// Rounded for display, so that f32 values do not show their conversion noise.
fn show(v: f32) -> Option<String> {
    Some(((v as f64 * 1000.0).round() / 1000.0).to_string())
}

fn section_html(scene: &Scene, id: u32, index: usize) -> String {
    let fields = [
        field("X m", "x", "step=\"0.05\""),
        field("Z m", "z", "step=\"0.05\""),
        field("Width m", "w", "step=\"0.05\" min=\"1\" max=\"20\""),
        field("Depth m", "d", "step=\"0.05\" min=\"1\" max=\"20\""),
        field("Height m", "h", "step=\"0.05\" min=\"2\""),
    ]
    .concat();
    let add: String = [("N", "North", "north"), ("E", "East", "east"), ("S", "South", "south"), ("W", "West", "west")]
        .map(|(label, act, way)| button(label, act, &format!("Add a section to the {way}")))
        .concat();
    let disabled = if scene.sections.len() > 1 { "" } else { " disabled" };
    format!(
        "<div class=\"card\" data-id=\"{id}\"><div class=\"card-head\"><strong>Section {}</strong>\
         <button type=\"button\" class=\"small\" data-act=\"remove-section\"{disabled}>Remove</button></div>\
         <div class=\"fields\">{fields}</div><div class=\"row add\"><span>Add beside</span>{add}</div></div>",
        index + 1
    )
}

fn section_get(scene: &Scene, id: u32, field: &str) -> Option<String> {
    let s = scene.section(id)?;
    show(match field {
        "x" => s.x,
        "z" => s.z,
        "w" => s.w,
        "d" => s.d,
        "h" => s.h,
        _ => return None,
    })
}

fn section_set(scene: &mut Scene, id: u32, field: &str, text: &str) -> bool {
    let (Some(s), Some(v)) = (scene.section_mut(id), number(text)) else { return false };
    let target = match field {
        "x" => &mut s.x,
        "z" => &mut s.z,
        "w" => &mut s.w,
        "d" => &mut s.d,
        "h" => &mut s.h,
        _ => return false,
    };
    *target = v;
    true
}

pub fn section_options(scene: &Scene) -> String {
    scene
        .sections
        .iter()
        .enumerate()
        .map(|(i, s)| format!("<option value=\"{}\">Section {}</option>", s.id, i + 1))
        .collect()
}

fn side_options() -> String {
    SIDES.map(|(_, name)| format!("<option>{name}</option>")).concat()
}

fn window_html(scene: &Scene, id: u32, index: usize) -> String {
    let fields = [
        field("Offset m", "offset", "step=\"0.05\" min=\"0\""),
        field("Width m", "width", "step=\"0.05\" min=\"0.2\""),
        field("Height m", "height", "step=\"0.05\" min=\"0.2\""),
        field("Sill m", "sill", "step=\"0.05\" min=\"0\""),
    ]
    .concat();
    format!(
        "<div class=\"card\" data-id=\"{id}\"><div class=\"card-head\"><strong>Window {}</strong>\
         <button type=\"button\" class=\"small\" data-act=\"remove-window\">Remove</button></div>\
         <div class=\"row\"><select data-field=\"section\" aria-label=\"Section\">{}</select>\
         <select data-field=\"side\" aria-label=\"Side\">{}</select></div>\
         <div class=\"fields four\">{fields}</div>\
         <p class=\"warn\" hidden>No opening: this part of the wall is inside the room.</p></div>",
        index + 1,
        section_options(scene),
        side_options(),
    )
}

fn window_get(scene: &Scene, id: u32, field: &str) -> Option<String> {
    let w = scene.window(id)?;
    match field {
        "section" => Some(w.section.to_string()),
        "side" => Some(side_name(w.side).into()),
        "offset" => show(w.offset),
        "width" => show(w.width),
        "height" => show(w.height),
        "sill" => show(w.sill),
        _ => None,
    }
}

fn window_set(scene: &mut Scene, id: u32, field: &str, text: &str) -> bool {
    let Some(w) = scene.window_mut(id) else { return false };
    let target = match field {
        "section" => {
            let section = text.parse().ok();
            w.section = section.unwrap_or(w.section);
            return section.is_some();
        }
        "side" => {
            let side = side_of(text);
            w.side = side.unwrap_or(w.side);
            return side.is_some();
        }
        "offset" => &mut w.offset,
        "width" => &mut w.width,
        "height" => &mut w.height,
        "sill" => &mut w.sill,
        _ => return false,
    };
    let v = number(text);
    *target = v.unwrap_or(*target);
    v.is_some()
}

fn selection_html(_: &Scene, id: u32, _: usize) -> String {
    let position = [
        field("X m", "px", "step=\"0.05\""),
        field("Height m", "py", "step=\"0.05\" min=\"0\""),
        field("Z m", "pz", "step=\"0.05\""),
    ]
    .concat();
    let size = [("Width m", "sw"), ("Height m", "sh"), ("Depth m", "sd")]
        .map(|(label, name)| field(label, name, "step=\"0.05\" min=\"0.05\" max=\"10\""))
        .concat();
    let turn = field("Rotation &deg;", "rot", "step=\"5\"");
    let turns = [button("&minus;90&deg;", "turn-left", "Turn a quarter"), button("+90&deg;", "turn-right", "Turn a quarter")]
        .concat();
    let actions = [
        button("Duplicate", "duplicate", "Add a copy"),
        button("Drop to floor", "drop", "Set the height above the floor to 0"),
        button("Reset size", "reset-size", "Back to the original size"),
        button("Delete", "delete", "Remove from the room"),
    ]
    .concat();
    format!(
        "<div data-id=\"{id}\"><label>Name<input type=\"text\" data-field=\"name\" maxlength=\"60\"></label>\
         <div class=\"fields\">{position}{size}</div>\
         <div class=\"fields turn\">{turn}{turns}</div>\
         <label class=\"row\"><span>Colour tint</span><input type=\"color\" data-field=\"color\"></label>\
         <div class=\"actions\">{actions}</div></div>"
    )
}

fn object_get(scene: &Scene, id: u32, field: &str) -> Option<String> {
    let o = scene.object(id)?;
    match field {
        "name" => Some(o.name.clone()),
        "px" => show(o.pos[0]),
        "py" => show(o.pos[1]),
        "pz" => show(o.pos[2]),
        "sw" => show(o.size[0]),
        "sh" => show(o.size[1]),
        "sd" => show(o.size[2]),
        "rot" => show(o.rot_y_deg),
        "color" => {
            let [r, g, b] = o.color.map(|c| (c * 255.0).round() as u8);
            Some(format!("#{r:02x}{g:02x}{b:02x}"))
        }
        _ => None,
    }
}

fn object_set(scene: &mut Scene, id: u32, field: &str, text: &str) -> bool {
    let Some(o) = scene.object_mut(id) else { return false };
    let target = match field {
        "name" => {
            o.name = text.trim().chars().take(60).collect();
            return true;
        }
        "color" => return set_color(o, text).is_some(),
        "px" => &mut o.pos[0],
        "py" => &mut o.pos[1],
        "pz" => &mut o.pos[2],
        "sw" => &mut o.size[0],
        "sh" => &mut o.size[1],
        "sd" => &mut o.size[2],
        "rot" => &mut o.rot_y_deg,
        _ => return false,
    };
    let v = number(text);
    *target = v.unwrap_or(*target);
    v.is_some()
}

fn set_color(o: &mut Object, text: &str) -> Option<()> {
    let hex = u32::from_str_radix(text.strip_prefix('#')?, 16).ok()?;
    o.color = [16, 8, 0].map(|shift| ((hex >> shift) & 0xff) as f32 / 255.0);
    Some(())
}

/// A quarter turn, kept in (-180, 180].
pub fn turn(o: &mut Object, degrees: f32) {
    let angle = (o.rot_y_deg + degrees).rem_euclid(360.0);
    o.rot_y_deg = if angle > 180.0 { angle - 360.0 } else { angle };
}

/// A button of a row. Returns the id of a section it added.
fn act(app: &mut App, id: u32, name: &str) -> Option<u32> {
    if name == "select" {
        app.select(Some(id), None);
        return None;
    }
    let mut added = None;
    app.edit(|app| {
        let kind = match name {
            "remove-section" => {
                app.scene.remove_section(id);
                Change::Shell
            }
            "remove-window" => {
                app.scene.remove_window(id);
                Change::Shell
            }
            "delete" => {
                app.scene.remove_object(id);
                Change::Objects
            }
            "duplicate" => {
                let copy = app.scene.duplicate_object(id);
                app.select_new(copy);
                Change::Objects
            }
            "drop" | "turn-left" | "turn-right" | "reset-size" => {
                let Some(o) = app.scene.object_mut(id) else { return };
                match name {
                    "drop" => o.pos[1] = 0.0,
                    "turn-left" => turn(o, -90.0),
                    "turn-right" => turn(o, 90.0),
                    _ => match &o.kind {
                        ObjectKind::Box => o.size = [0.8; 3],
                        ObjectKind::Preset { name } => {
                            o.size = sunroom_catalog::preset(name).map_or(o.size, |p| p.size);
                        }
                        ObjectKind::Model { key } => {
                            o.size = app.library.entry(key).and_then(|e| e.size).unwrap_or(o.size);
                        }
                        ObjectKind::Pack { .. } => {
                            o.size = app.packs.model(&mesh_key(&o.kind)).map_or(o.size, |m| m.size);
                        }
                    },
                }
                Change::Objects
            }
            _ => {
                let Some(side) = side_of(name) else { return };
                let new = app.scene.add_section_beside(id, side);
                if new == 0 {
                    app.notice = "No more sections can be added.".into();
                } else {
                    added = Some(new);
                }
                Change::Shell
            }
        };
        app.changed(kind);
    });
    added
}

/// The row id and the element with `attribute` that an event came from.
fn source(e: &Event, attribute: &str) -> Option<(u32, Element, String)> {
    let element = ui::target(e)?.closest(&format!("[{attribute}]")).ok()??;
    let row = element.closest("[data-id]").ok()??;
    let id = row.get_attribute("data-id")?.parse().ok()?;
    let value = element.get_attribute(attribute)?;
    Some((id, element, value))
}

fn edited(list: &List, e: &Event, live: bool) {
    let Some((id, element, field)) = source(e, "data-field") else { return };
    // The colour picker reports while it is being used; typed fields when the entry is done.
    if (element.get_attribute("type").as_deref() == Some("color")) != live {
        return;
    }
    let text = ui::read(&element);
    let key = format!("{}:{id}:{field}", list.id);
    let shown = with_app(|app| {
        app.edit_field(&key, |app| {
            if (list.set)(&mut app.scene, id, &field, &text) {
                app.changed(list.kind);
            }
        });
        (list.get)(&app.scene, id, &field)
    });
    // Shows the value really in use, which may have been limited.
    if let Some(Some(value)) = shown {
        ui::write(&element, &value);
    }
}

fn clicked(e: &Event) {
    let Some((id, _, name)) = source(e, "data-act") else { return };
    let added = with_app(|app| {
        let added = act(app, id, &name);
        ui::refresh(app);
        added
    });
    if let Some(Some(new)) = added
        && let Ok(Some(card)) = ui::document().query_selector(&format!("#sections-panel [data-id=\"{new}\"]"))
    {
        card.scroll_into_view_with_bool(false);
    }
}

fn add_window() {
    let section = ui::value("window-section").parse().unwrap_or(0);
    let Some(side) = side_of(&ui::value("window-side")) else { return };
    with_app(|app| {
        app.edit(|app| {
            if app.scene.add_window(section, side) == 0 {
                app.notice = "No more windows can be added.".into();
            }
            app.changed(Change::Shell);
        });
    });
}

pub fn init() {
    for list in &LISTS {
        let Some(container) = ui::element(list.id) else { continue };
        ui::listen(&container, "change", move |e: Event| edited(list, &e, false));
        ui::listen(&container, "input", move |e: Event| edited(list, &e, true));
        ui::listen(&container, "click", |e: Event| clicked(&e));
    }
    if let Some(e) = ui::element("window-side") {
        e.set_inner_html(&side_options());
        ui::write(&e, "South");
    }
    ui::on_click("add-window", add_window);

    // Applied when the entry is done: half typed numbers would lower every ceiling.
    if let Some(e) = ui::element("max-ceiling") {
        let input = e.clone();
        ui::listen(&e, "change", move |_: Event| {
            let text = ui::read(&input);
            let shown = with_app(|app| {
                app.edit_field("max-ceiling", |app| {
                    if let Some(v) = number(&text) {
                        app.scene.settings.max_ceiling = v;
                        app.changed(Change::Shell);
                    }
                });
                app.scene.settings.max_ceiling
            });
            if let Some(value) = shown.and_then(show) {
                ui::write(&input, &value);
            }
        });
    }
}

/// Brings the lists up to date. Fires no events that the app listens to while borrowed.
pub fn refresh(app: &App) {
    let focused = ui::document().active_element();
    for list in &LISTS {
        let Some(container) = ui::element(list.id) else { continue };
        let rows = (list.rows)(app);
        let shape = format!("{rows:?}{}", (list.shape)(app));
        if container.get_attribute("data-shape").as_deref() != Some(&shape) {
            let html: String =
                rows.iter().enumerate().map(|(i, &id)| (list.html)(&app.scene, id, i)).collect();
            container.set_inner_html(&html);
            let _ = container.set_attribute("data-shape", &shape);
        }
        for element in ui::all(&format!("#{} [data-field]", list.id)) {
            let Some(row) = element.closest("[data-id]").ok().flatten() else { continue };
            let Some(id) = row.get_attribute("data-id").and_then(|v| v.parse().ok()) else { continue };
            let Some(field) = element.get_attribute("data-field") else { continue };
            let Some(value) = (list.get)(&app.scene, id, &field) else { continue };
            if element.tag_name() == "BUTTON" {
                if element.text_content().as_deref() != Some(&value) {
                    element.set_text_content(Some(&value));
                }
            } else if focused.as_ref() != Some(&element) || !ui::is_text_entry(&element) {
                ui::write(&element, &value);
            }
        }
    }
    for row in ui::all("#objects-panel .object") {
        let id = row.get_attribute("data-id").and_then(|v| v.parse().ok());
        let current = id.is_some() && id == app.selected;
        let _ = row.set_attribute("aria-current", if current { "true" } else { "false" });
    }
    let (section, window) = match app.room_sel {
        Some(RoomSel::Section(id)) => (Some(id), None),
        Some(RoomSel::Window(id)) => (None, Some(id)),
        None => (None, None),
    };
    for (panel, selected) in [("sections-panel", section), ("windows-panel", window)] {
        for card in ui::all(&format!("#{panel} .card")) {
            let id = card.get_attribute("data-id").and_then(|v| v.parse::<u32>().ok());
            let current = id.is_some() && id == selected;
            let _ = card.set_attribute("aria-current", if current { "true" } else { "false" });
        }
    }
    for warning in ui::all("#windows-panel .warn") {
        let card = warning.closest("[data-id]").ok().flatten();
        let id = card.and_then(|c| c.get_attribute("data-id")?.parse::<u32>().ok());
        let closed = id.is_some_and(|id| app.shell.closed_windows.contains(&id));
        let _ = if closed { warning.remove_attribute("hidden") } else { warning.set_attribute("hidden", "") };
    }
    ui::show("selection-group", app.selected.is_some());
    ui::show("no-objects", app.scene.objects.is_empty());
    ui::show("no-windows", app.scene.windows.is_empty());

    if let Some(select) = ui::element("window-section") {
        let options = section_options(&app.scene);
        if select.get_attribute("data-shape").as_deref() != Some(&options) {
            let chosen = ui::read(&select);
            select.set_inner_html(&options);
            let _ = select.set_attribute("data-shape", &options);
            if app.scene.sections.iter().any(|s| s.id.to_string() == chosen) {
                ui::write(&select, &chosen);
            }
        }
    }
    if let Some(e) = ui::element("max-ceiling")
        && focused.as_ref() != Some(&e)
        && let Some(value) = show(app.scene.settings.max_ceiling)
    {
        ui::write(&e, &value);
    }
}
