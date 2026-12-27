//! The catalogue: built-in shapes and the furniture packs together, by category, with search, a
//! choice of source and preview pictures.

use crate::app::{App, Change};
use crate::packs::{Index, Mount, Thumbs};
use crate::toast::Tone;
use crate::{layout, models, ui, with_app};
use std::cell::RefCell;
use std::rc::Rc;
use sunroom_catalog::{CATEGORIES, preset, presets};
use sunroom_scene::{Object, ObjectKind, Section};
use web_sys::{Element, Event};

/// Source value of the built-in shapes; packs use their ids.
const BUILTIN: &str = "builtin";
const WALL_HEIGHT: f32 = 1.2;
const CEILING_GAP: f32 = 0.05;

thread_local! {
    /// The chosen source; empty for all.
    static SOURCE: RefCell<String> = const { RefCell::new(String::new()) };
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

fn button(key: &str, picture: String, label: &str, size: [f32; 3], source: &str) -> String {
    let [w, h, d] = size.map(|v| (v * 100.0).round() / 100.0);
    let label = escape(label);
    format!(
        "<button type=\"button\" data-item=\"{}\" title=\"Add {label}, {w} &times; {h} &times; {d} m ({})\">\
         {picture}{label}<small>{w} &times; {h} &times; {d}</small></button>",
        escape(key),
        escape(source),
    )
}

/// The word a pack goes by in the filter.
fn short(title: &str) -> &str {
    title.split_whitespace().next().unwrap_or_default()
}

/// What is asked for: every word in the label, and the source ("" for all).
struct Filter {
    words: Vec<String>,
    source: String,
}

impl Filter {
    fn current() -> Filter {
        let search = ui::value("catalogue-search").to_lowercase();
        Filter { words: search.split_whitespace().map(String::from).collect(), source: SOURCE.with_borrow(String::clone) }
    }

    /// Calls `put` with each matching item of the category: the built-in shapes, then the packs.
    fn each(&self, index: Option<&Index>, category: &str, mut put: impl FnMut(&dyn Fn() -> String)) {
        let found = |label: &str, of: &str| {
            let label = label.to_lowercase();
            category == of && self.words.iter().all(|w| label.contains(w))
        };
        let wanted = |source: &str| self.source.is_empty() || self.source == source;
        if wanted(BUILTIN) {
            let sheet = index.map(|i| &i.presets.thumbs);
            for (i, p) in presets().iter().enumerate().filter(|(_, p)| found(p.label, p.category)) {
                put(&|| button(&format!("preset:{}", p.name), thumb(sheet, i), p.label, p.size, "built-in"));
            }
        }
        for pack in index.iter().flat_map(|i| &i.packs).filter(|p| wanted(&p.id)) {
            for (i, m) in pack.models.iter().enumerate().filter(|(_, m)| found(&m.label, &m.category)) {
                let key = || format!("pack:{}/{}", pack.id, m.name);
                put(&|| button(&key(), thumb(Some(&pack.thumbs), i), &m.label, m.size, short(&pack.title)));
            }
        }
    }

    fn count(&self, index: Option<&Index>, category: &str) -> usize {
        let mut count = 0;
        self.each(index, category, |_| count += 1);
        count
    }

    fn items(&self, index: Option<&Index>, category: &str) -> String {
        let mut html = String::new();
        self.each(index, category, |make| html.push_str(&make()));
        html
    }
}

fn index() -> Option<Rc<Index>> {
    with_app(|app| app.packs.index.clone()).flatten()
}

/// Shows the categories that have matches. Only open ones get their items; the others are filled
/// by [`open`]. While searching all are open. Must run while the app is not borrowed.
fn list() {
    let Some(list) = ui::element("catalogue-list") else { return };
    let (index, filter) = (index(), Filter::current());
    let searching = !filter.words.is_empty();
    let mut html = String::new();
    for category in CATEGORIES {
        let count = filter.count(index.as_deref(), category);
        if count == 0 {
            continue;
        }
        let open = searching || layout::category_open(category);
        let items = if open { filter.items(index.as_deref(), category) } else { String::new() };
        let name = escape(category);
        html += &format!(
            "<details class=\"cat\" data-category=\"{name}\"{}><summary>{name}<span class=\"note\">{count}</span></summary>\
             <div class=\"thumbs\">{items}</div></details>",
            if open { " open" } else { "" },
        );
    }
    if html.is_empty() {
        html = "<p class=\"hint\">Nothing matches. Try a shorter word or another source.</p>".into();
    }
    list.set_inner_html(&html);
    list.set_scroll_top(0);
}

/// A category's heading was clicked: the browser opens or shuts it right after this.
fn flip(category: &Element) {
    let Some(name) = category.get_attribute("data-category") else { return };
    let open = !category.has_attribute("open");
    let filter = Filter::current();
    if filter.words.is_empty() {
        layout::set_category(&name, open);
    }
    if open
        && let Ok(Some(items)) = category.query_selector(".thumbs")
        && items.child_element_count() == 0
    {
        items.set_inner_html(&filter.items(index().as_deref(), &name));
    }
}

fn show_source() {
    let source = SOURCE.with_borrow(String::clone);
    for tab in ui::all("#catalogue-source button") {
        let on = tab.get_attribute("data-source").as_deref() == Some(&source);
        ui::set_attr(&tab, "aria-pressed", if on { "true" } else { "false" });
    }
}

/// Fills the sources and the list again, after the pack index has arrived.
pub fn rebuild() {
    let index = index();
    if let Some(tabs) = ui::element("catalogue-source") {
        let tab = |id: &str, name: &str| {
            format!("<button type=\"button\" data-source=\"{}\">{}</button>", escape(id), escape(name))
        };
        let packs: String = index.iter().flat_map(|i| &i.packs).map(|p| tab(&p.id, short(&p.title))).collect();
        tabs.set_inner_html(&[tab("", "All"), tab(BUILTIN, "Built-in"), packs].concat());
        show_source();
    }
    list();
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
            app.tell(models::too_many(&label), Tone::Error);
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
    if let Some(search) = ui::element("catalogue-search") {
        ui::listen(&search, "input", |_: Event| list());
    }
    if let Some(tabs) = ui::element("catalogue-source") {
        ui::listen(&tabs, "click", |e: Event| {
            let tab = ui::target(&e).and_then(|t| t.closest("[data-source]").ok().flatten());
            let Some(source) = tab.and_then(|t| t.get_attribute("data-source")) else { return };
            SOURCE.set(source);
            show_source();
            list();
        });
    }
    if let Some(list) = ui::element("catalogue-list") {
        ui::listen(&list, "click", |e: Event| {
            let Some(target) = ui::target(&e) else { return };
            if let Ok(Some(category)) = target.closest("summary").map(|s| s.and_then(|s| s.parent_element())) {
                return flip(&category);
            }
            let item = target.closest("[data-item]").ok().flatten();
            let Some(key) = item.and_then(|t| t.get_attribute("data-item")) else { return };
            with_app(|app| add(app, &key));
        });
    }
    // A reloaded page can keep what was typed. The app is not borrowed here.
    rebuild();
}
