//! The lists of sections, windows and objects, and the settings of the selected one.
//!
//! Each list is rebuilt only when its structure changes; otherwise the values are written into the
//! existing controls. A row carries `data-id`, a control `data-field` and a button `data-act`.
//! The HTML holds no text from the room: names are written into the controls afterwards.

use crate::app::{mesh_key, App, Change, RoomSel};
use crate::toast::Tone;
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

const LISTS: [List; 6] = [
    List {
        id: "sections-panel",
        kind: Change::Shell,
        rows: |app| app.scene.sections.iter().map(|s| s.id).collect(),
        shape: |_| String::new(),
        html: |scene, _, index| {
            let last = if scene.sections.len() > 1 { "" } else { " disabled" };
            row("pick-section", &format!("Section {}", index + 1), "size", "remove-section", last)
        },
        get: section_get,
        set: section_set,
    },
    List {
        id: "windows-panel",
        kind: Change::Shell,
        rows: |app| app.scene.windows.iter().map(|w| w.id).collect(),
        shape: |_| String::new(),
        html: |_, _, index| row("pick-window", &format!("Window {}", index + 1), "place", "remove-window", ""),
        get: window_get,
        set: window_set,
    },
    List {
        id: "objects-panel",
        kind: Change::Objects,
        rows: |app| app.scene.objects.iter().map(|o| o.id).collect(),
        shape: |_| String::new(),
        html: |_, _, _| {
            "<button type=\"button\" class=\"pick\" data-act=\"select\"><span data-field=\"name\"></span></button>\
             <button type=\"button\" class=\"x\" data-act=\"delete\" aria-label=\"Delete\" title=\"Delete\">&times;</button>"
                .into()
        },
        get: object_get,
        set: object_set,
    },
    List {
        id: "selection-panel",
        kind: Change::Objects,
        rows: |app| app.selected.into_iter().collect(),
        shape: |_| String::new(),
        html: object_html,
        get: object_get,
        set: object_set,
    },
    List {
        id: "section-editor",
        kind: Change::Shell,
        rows: |app| match app.room_sel {
            Some(RoomSel::Section(id)) => vec![id],
            _ => Vec::new(),
        },
        shape: |_| String::new(),
        html: section_html,
        get: section_get,
        set: section_set,
    },
    List {
        id: "window-editor",
        kind: Change::Shell,
        rows: |app| match app.room_sel {
            Some(RoomSel::Window(id)) => vec![id],
            _ => Vec::new(),
        },
        // The section choices.
        shape: |app| format!("{:?}", app.scene.sections.iter().map(|s| s.id).collect::<Vec<_>>()),
        html: window_html,
        get: window_get,
        set: window_set,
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

/// A line of a list: a name with a measure that picks it, and a button that removes it.
fn row(pick: &str, name: &str, measure: &str, remove: &str, state: &str) -> String {
    format!(
        "<button type=\"button\" class=\"pick\" data-act=\"{pick}\"><span>{name}</span>\
         <span class=\"meta\" data-field=\"{measure}\"></span></button>\
         <button type=\"button\" class=\"x\" data-act=\"{remove}\" aria-label=\"Remove {name}\" title=\"Remove\"{state}>&times;</button>"
    )
}

/// A number with its letter in front; `label` says in full what it is.
fn axis(letter: &str, label: &str, name: &str, attributes: &str) -> String {
    format!(
        "<label class=\"axis\" title=\"{label}\"><b>{letter}</b>\
         <input type=\"number\" aria-label=\"{label}\" data-field=\"{name}\" step=\"0.05\" {attributes}></label>"
    )
}

/// A line of the property table: up to three measures in metres. An empty one before the last
/// keeps its column.
fn measures(name: &str, columns: [String; 3]) -> String {
    let last = columns.iter().rposition(|c| !c.is_empty()).unwrap_or(0);
    let columns: String =
        columns[..=last].iter().map(|c| if c.is_empty() { "<i></i>" } else { c.as_str() }).collect();
    format!("<div class=\"prop three\"><span>{name}</span>{columns}<em>m</em></div>")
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

fn section_html(_: &Scene, _: u32, _: usize) -> String {
    let limits = "min=\"1\" max=\"20\"";
    [
        measures("Position", [axis("X", "X position", "x", ""), String::new(), axis("Z", "Z position", "z", "")]),
        measures(
            "Size",
            [
                axis("W", "Width", "w", limits),
                axis("H", "Ceiling height", "h", "min=\"2\""),
                axis("D", "Depth", "d", limits),
            ],
        ),
    ]
    .concat()
}

fn section_get(scene: &Scene, id: u32, field: &str) -> Option<String> {
    let s = scene.section(id)?;
    show(match field {
        "size" => return Some(format!("{:.2} \u{d7} {:.2} m", s.w, s.d)),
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

fn window_html(scene: &Scene, _: u32, _: usize) -> String {
    let least = "min=\"0.2\"";
    let place = [
        axis("", "Distance along the wall from the section's west or north corner", "offset", "min=\"0\""),
        axis("", "Height of the sill above the floor", "sill", "min=\"0\""),
    ];
    let [offset, sill] = place.map(|field| [field, String::new(), String::new()]);
    format!(
        "<div class=\"prop\"><span>Wall</span><div class=\"pair\">\
         <select data-field=\"section\" aria-label=\"Section\">{}</select>\
         <select data-field=\"side\" aria-label=\"Side\">{}</select></div></div>{}{}{}\
         <p class=\"warn\" hidden>No opening: this part of the wall is inside the room.</p>",
        section_options(scene),
        side_options(),
        measures("Size", [axis("W", "Width", "width", least), axis("H", "Height", "height", least), String::new()]),
        measures("From corner", offset),
        measures("Sill", sill),
    )
}

fn window_get(scene: &Scene, id: u32, field: &str) -> Option<String> {
    let w = scene.window(id)?;
    match field {
        "place" => {
            let section = scene.sections.iter().position(|s| s.id == w.section)? + 1;
            Some(format!("Section {section}, {}", side_name(w.side).to_lowercase()))
        }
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

fn object_html(_: &Scene, _: u32, _: usize) -> String {
    let limits = "min=\"0.05\" max=\"10\"";
    let position = [
        axis("X", "X position", "px", ""),
        axis("Y", "Height above the floor", "py", "min=\"0\""),
        axis("Z", "Z position", "pz", ""),
    ];
    let size =
        [axis("W", "Width", "sw", limits), axis("H", "Height", "sh", limits), axis("D", "Depth", "sd", limits)];
    let actions = [
        button("Duplicate", "duplicate", "Add a copy (Ctrl+D)"),
        button("Drop to floor", "drop", "Set the height above the floor to 0"),
        button("Reset size", "reset-size", "Back to the original size"),
        "<button type=\"button\" class=\"danger\" data-act=\"delete\" title=\"Remove from the room (Del)\">Delete</button>".into(),
    ]
    .concat();
    format!(
        "<label class=\"prop\"><span>Name</span><input type=\"text\" data-field=\"name\" maxlength=\"60\"></label>{}{}\
         <div class=\"prop three\"><span>Rotation</span>\
         <input type=\"number\" data-field=\"rot\" aria-label=\"Rotation in degrees\" step=\"5\">{}{}<em>&deg;</em></div>\
         <label class=\"prop three\"><span>Tint</span><input type=\"color\" data-field=\"color\"></label>\
         <div class=\"actions\">{actions}</div>",
        measures("Position", position),
        measures("Size", size),
        button("&minus;90", "turn-left", "Turn a quarter (Shift+R)"),
        button("+90", "turn-right", "Turn a quarter (R)"),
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

/// A button of a row.
fn act(app: &mut App, id: u32, name: &str) {
    match name {
        "select" => return app.select(Some(id), None),
        "pick-section" => return app.select(None, Some(RoomSel::Section(id))),
        "pick-window" => return app.select(None, Some(RoomSel::Window(id))),
        _ => {}
    }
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
            _ => return,
        };
        app.changed(kind);
    });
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
    with_app(|app| {
        act(app, id, &name);
        ui::refresh(app);
    });
}

/// Adds a section beside the chosen one and selects it, so that the next goes beside that.
fn add_beside(e: &Event) {
    let button = ui::target(e).and_then(|t| t.closest("[data-side]").ok().flatten());
    let Some(side) = button.and_then(|b| side_of(&b.get_attribute("data-side")?)) else { return };
    let beside = ui::value("beside-section").parse().unwrap_or(0);
    with_app(|app| {
        app.edit(|app| {
            let new = app.scene.add_section_beside(beside, side);
            app.changed(Change::Shell);
            if new == 0 {
                app.tell("No more sections can be added.", Tone::Error);
            } else {
                app.select(None, Some(RoomSel::Section(new)));
            }
        });
    });
}

fn add_window() {
    let section = ui::value("window-section").parse().unwrap_or(0);
    let Some(side) = side_of(&ui::value("window-side")) else { return };
    with_app(|app| {
        app.edit(|app| {
            let new = app.scene.add_window(section, side);
            app.changed(Change::Shell);
            if new == 0 {
                app.tell("No more windows can be added.", Tone::Error);
            } else {
                app.select(None, Some(RoomSel::Window(new)));
            }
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
    if let Some(e) = ui::element("add-beside") {
        ui::listen(&e, "click", |e: Event| add_beside(&e));
    }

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

/// What is selected, by name; empty for nothing.
fn selection_name(app: &App) -> String {
    match app.room_sel {
        Some(RoomSel::Section(id)) => {
            app.scene.sections.iter().position(|s| s.id == id).map_or(String::new(), |i| format!("Section {}", i + 1))
        }
        Some(RoomSel::Window(id)) => {
            app.scene.windows.iter().position(|w| w.id == id).map_or(String::new(), |i| format!("Window {}", i + 1))
        }
        None => {
            let object = app.selected.and_then(|id| app.scene.object(id));
            object.map_or(String::new(), |o| if o.name.is_empty() { "Unnamed object".into() } else { o.name.clone() })
        }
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
            let class = if list.id.ends_with("s-panel") { "item" } else { "editor" };
            let row = |(i, &id): (usize, &u32)| {
                format!("<div class=\"{class}\" data-id=\"{id}\">{}</div>", (list.html)(&app.scene, id, i))
            };
            let html: String = rows.iter().enumerate().map(row).collect();
            container.set_inner_html(&html);
            let _ = container.set_attribute("data-shape", &shape);
        }
        for element in ui::all(&format!("#{} [data-field]", list.id)) {
            let Some(row) = element.closest("[data-id]").ok().flatten() else { continue };
            let Some(id) = row.get_attribute("data-id").and_then(|v| v.parse().ok()) else { continue };
            let Some(field) = element.get_attribute("data-field") else { continue };
            let Some(value) = (list.get)(&app.scene, id, &field) else { continue };
            if element.tag_name() == "SPAN" {
                if element.text_content().as_deref() != Some(&value) {
                    element.set_text_content(Some(&value));
                }
            } else if focused.as_ref() != Some(&element) || !ui::is_text_entry(&element) {
                ui::write(&element, &value);
            }
        }
    }
    let selected = match app.room_sel {
        Some(RoomSel::Section(id) | RoomSel::Window(id)) => Some(id),
        None => app.selected,
    };
    let id_of = |e: &Element| e.closest("[data-id]").ok()??.get_attribute("data-id")?.parse::<u32>().ok();
    for row in ui::all(".item[data-id]") {
        let current = selected.is_some() && id_of(&row) == selected;
        ui::set_attr(&row, "aria-current", if current { "true" } else { "false" });
    }
    let closed = |e: &Element| id_of(e).is_some_and(|id| app.shell.closed_windows.contains(&id));
    for row in ui::all("#windows-panel .item") {
        let _ = row.toggle_attribute_with_force("data-closed", closed(&row));
    }
    for warning in ui::all("#window-editor .warn") {
        let _ = warning.toggle_attribute_with_force("hidden", !closed(&warning));
    }
    let what = selection_name(app);
    ui::show("no-selection", what.is_empty());
    ui::set_text("selection-what", &what);
    ui::show("rail-selection", !what.is_empty());
    ui::set_text("rail-selection", &what);
    ui::show("no-objects", app.scene.objects.is_empty());
    ui::set_text("objects-count", &app.scene.objects.len().to_string());
    ui::show("no-windows", app.scene.windows.is_empty());

    for id in ["window-section", "beside-section"] {
        let Some(select) = ui::element(id) else { continue };
        let options = section_options(&app.scene);
        if select.get_attribute("data-shape").as_deref() != Some(&options) {
            let chosen = ui::read(&select);
            select.set_inner_html(&options);
            let _ = select.set_attribute("data-shape", &options);
            if app.scene.sections.iter().any(|s| s.id.to_string() == chosen) {
                ui::write(&select, &chosen);
            }
        }
        // New parts go to the section being worked on.
        if let Some(RoomSel::Section(section)) = app.room_sel {
            ui::write(&select, &section.to_string());
        }
    }
    if let Some(e) = ui::element("max-ceiling")
        && focused.as_ref() != Some(&e)
        && let Some(value) = show(app.scene.settings.max_ceiling)
    {
        ui::write(&e, &value);
    }
}
