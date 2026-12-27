//! The catalogue: built-in shapes and the furniture packs in one list, with search, filters and
//! preview pictures.

use crate::app::{App, Change};
use crate::packs::{Index, Mount, Thumbs};
use crate::{models, ui, with_app};
use std::cell::Cell;
use std::rc::Rc;
use sunroom_catalog::{CATEGORIES, preset, presets};
use sunroom_scene::{Object, ObjectKind, Section};
use web_sys::{Element, Event};

/// Source value of the built-in shapes; packs use their ids.
const BUILTIN: &str = "builtin";
/// Items put into the page at once.
const PAGE: usize = 120;
const WALL_HEIGHT: f32 = 1.2;
const CEILING_GAP: f32 = 0.05;

thread_local! {
    /// Items wanted in the list.
    static LIMIT: Cell<usize> = const { Cell::new(PAGE) };
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Where the built-in shapes that hang belong.
fn preset_mount(name: &str) -> Option<Mount> {
    match name {
        "ceiling_beam" => Some(Mount::Ceiling),
        "wall_shelf" => Some(Mount::Wall),
        _ => None,
    }
}

/// The preview picture: the cell `i` of a sheet.
fn thumb(sheet: Option<&Thumbs>, i: usize) -> String {
    let Some(t) = sheet else { return String::new() };
    let (x, y) = (i as u32 % t.cols.max(1) * t.cell, i as u32 / t.cols.max(1) * t.cell);
    format!(
        "<i style=\"width:{0}px;height:{0}px;background:url('models/{1}?v={2}') -{x}px -{y}px\"></i>",
        t.cell,
        escape(&t.file),
        escape(&t.hash),
    )
}

fn button(key: &str, picture: String, label: &str, size: [f32; 3], pack: &str) -> String {
    let [w, h, d] = size.map(|v| (v * 100.0).round() / 100.0);
    let pack = if pack.is_empty() { String::new() } else { format!("<em>{}</em>", escape(pack)) };
    format!(
        "<button type=\"button\" data-item=\"{}\">{picture}{}<small>{w} &times; {h} &times; {d} m</small>{pack}</button>",
        escape(key),
        escape(label),
    )
}

/// The buttons of the matching items from `skip` up to `limit`, and how many match in all.
fn matching(index: Option<&Index>, skip: usize, limit: usize) -> (String, usize) {
    let search = ui::value("catalogue-search").to_lowercase();
    let words: Vec<&str> = search.split_whitespace().collect();
    let category = ui::value("catalogue-category");
    let source = ui::value("catalogue-source");
    let found = |label: &str, of: &str| {
        let label = label.to_lowercase();
        (category.is_empty() || category == of) && words.iter().all(|w| label.contains(w))
    };
    let (mut html, mut count) = (String::new(), 0);
    let mut put = |make: &dyn Fn() -> String| {
        if (skip..limit).contains(&count) {
            html.push_str(&make());
        }
        count += 1;
    };
    if source.is_empty() || source == BUILTIN {
        let sheet = index.map(|i| &i.presets.thumbs);
        for (i, p) in presets().iter().enumerate().filter(|(_, p)| found(p.label, p.category)) {
            put(&|| button(&format!("preset:{}", p.name), thumb(sheet, i), p.label, p.size, ""));
        }
    }
    for pack in index.iter().flat_map(|i| &i.packs).filter(|p| source.is_empty() || source == p.id) {
        let short = pack.title.split_whitespace().next().unwrap_or_default();
        for (i, m) in pack.models.iter().enumerate().filter(|(_, m)| found(&m.label, &m.category)) {
            let key = || format!("pack:{}/{}", pack.id, m.name);
            put(&|| button(&key(), thumb(Some(&pack.thumbs), i), &m.label, m.size, short));
        }
    }
    (html, count)
}

fn index() -> Option<Rc<Index>> {
    with_app(|app| app.packs.index.clone()).flatten()
}

/// Shows the matches from `skip` on; 0 replaces the list. Must run while the app is not borrowed.
fn list(skip: usize) {
    let Some(list) = ui::element("catalogue-list") else { return };
    let limit = LIMIT.get();
    let (html, count) = matching(index().as_deref(), skip, limit);
    if skip == 0 {
        list.set_inner_html(&html);
        list.set_scroll_top(0);
    } else {
        let _ = list.insert_adjacent_html("beforeend", &html);
    }
    ui::set_text("catalogue-count", &format!("{count} item{}", if count == 1 { "" } else { "s" }));
    ui::show("catalogue-empty", count == 0);
    ui::show("catalogue-more", count > limit);
}

fn filter() {
    LIMIT.set(PAGE);
    list(0);
}

/// Fills the source choice and the list again, after the pack index has arrived.
pub fn rebuild() {
    let index = index();
    if let Some(select) = ui::element("catalogue-source") {
        let chosen = ui::read(&select);
        let packs: String = (index.iter().flat_map(|i| &i.packs))
            .map(|p| format!("<option value=\"{}\">{}</option>", escape(&p.id), escape(&p.title)))
            .collect();
        select.set_inner_html(&format!(
            "<option value=\"\">All sources</option><option value=\"{BUILTIN}\">Built-in shapes</option>{packs}"
        ));
        ui::write(&select, &chosen);
    }
    filter();
}

/// The centre of the first section at height `y`, moved aside while something is exactly there:
/// it would hide the new object, or be hidden by it.
pub fn free_place(app: &App, section: &Section, y: f32) -> [f32; 3] {
    let mut pos = [section.x + section.w / 2.0, y, section.z + section.d / 2.0];
    while app.scene.objects.iter().any(|o| (0..3).all(|i| (o.pos[i] - pos[i]).abs() < 0.01)) {
        pos[0] += 0.25;
        pos[2] += 0.25;
    }
    pos
}

/// Adds the item with this mesh key to the room and selects it, as one undoable step.
pub fn add(app: &mut App, key: &str) {
    let (object, mount) = if let Some(p) = key.strip_prefix("preset:").and_then(preset) {
        let object = Object {
            name: p.label.into(),
            kind: ObjectKind::Preset { name: p.name.into() },
            size: p.size,
            ..Object::default()
        };
        (object, preset_mount(p.name))
    } else {
        let Some((pack, name)) = key.strip_prefix("pack:").and_then(|k| k.split_once('/')) else { return };
        let Some(m) = app.packs.model(key) else { return };
        let (label, size, triangles, mount) = (m.label.clone(), m.size, m.triangles, m.mount);
        if !models::within_budget(app, key, triangles) {
            app.error_notice = models::too_many(&label);
            app.notice = app.error_notice.clone();
            app.changed(Change::Selection);
            return;
        }
        app.packs.retry(pack);
        let kind = ObjectKind::Pack { pack: pack.into(), name: name.into() };
        (Object { name: label, kind, size, ..Object::default() }, mount)
    };
    let Some(section) = app.scene.sections.first() else { return };
    let y = match mount {
        Some(Mount::Ceiling) => (section.h - CEILING_GAP - object.size[1]).max(0.0),
        Some(Mount::Wall) => WALL_HEIGHT,
        None => 0.0,
    };
    let object = Object { pos: free_place(app, section, y), color: [1.0; 3], ..object };
    app.edit(|app| {
        let id = app.scene.add_object(object);
        app.select_new(id);
        app.changed(Change::Objects);
    });
}

pub fn init() {
    if let Some(select) = ui::element("catalogue-category") {
        let options: String = CATEGORIES.iter().map(|c| format!("<option>{}</option>", escape(c))).collect();
        select.set_inner_html(&format!("<option value=\"\">All categories</option>{options}"));
        ui::listen(&select, "change", |_: Event| filter());
    }
    if let Some(source) = ui::element("catalogue-source") {
        ui::listen(&source, "change", |_: Event| filter());
    }
    if let Some(search) = ui::element("catalogue-search") {
        ui::listen(&search, "input", |_: Event| filter());
    }
    ui::on_click("catalogue-more", || {
        let shown = LIMIT.get();
        LIMIT.set(shown + PAGE);
        list(shown);
    });
    if let Some(list) = ui::element("catalogue-list") {
        ui::listen(&list, "click", |e: Event| {
            let target = ui::target(&e).and_then(|t: Element| t.closest("[data-item]").ok().flatten());
            let Some(key) = target.and_then(|t| t.get_attribute("data-item")) else { return };
            with_app(|app| add(app, &key));
        });
    }
    // A reloaded page can keep what was typed. The app is not borrowed here.
    rebuild();
}
