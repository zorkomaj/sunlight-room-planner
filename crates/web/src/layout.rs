//! What is open on the page: the two panels, their sections, the catalogue's categories and the
//! help. Kept in the browser, apart from the room.
//!
//! Folding moves the focus, so nothing here may run while the app is borrowed.

use crate::{ui, window, with_app};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use wasm_bindgen::JsCast;
use web_sys::{Event, HtmlElement, HtmlSelectElement, KeyboardEvent, Node, PointerEvent};

const KEY: &str = "sunroom-planner:ui:v1";
/// Below this width the panels lie over the view (see style.css), so a first visit has them shut.
const NARROW: f64 = 1100.0;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Layout {
    left: bool,
    right: bool,
    /// Sections by element id, where they differ from the page.
    sections: BTreeMap<String, bool>,
    /// Open categories of the catalogue.
    categories: BTreeSet<String>,
}

impl Default for Layout {
    fn default() -> Layout {
        Layout {
            left: true,
            right: true,
            sections: BTreeMap::new(),
            categories: sunroom_catalog::CATEGORIES.iter().take(2).map(|c| c.to_string()).collect(),
        }
    }
}

thread_local! {
    static LAYOUT: RefCell<Layout> = RefCell::default();
    /// False on a visit with test hooks, which leaves nothing behind.
    static KEEP: Cell<bool> = const { Cell::new(false) };
}

fn load() -> Option<Layout> {
    let text = window().local_storage().ok()??.get_item(KEY).ok()??;
    serde_json::from_str(&text).ok()
}

fn change(edit: impl FnOnce(&mut Layout)) {
    let text = LAYOUT.with_borrow_mut(|l| {
        edit(l);
        serde_json::to_string(l)
    });
    if KEEP.get()
        && let (Ok(Some(storage)), Ok(text)) = (window().local_storage(), text)
    {
        let _ = storage.set_item(KEY, &text);
    }
}

pub fn category_open(name: &str) -> bool {
    LAYOUT.with_borrow(|l| l.categories.contains(name))
}

pub fn set_category(name: &str, open: bool) {
    change(|l| {
        if open { l.categories.insert(name.into()) } else { l.categories.remove(name) };
    });
}

fn apply(side: &str, open: bool) {
    if let Some(panel) = ui::element(side) {
        let _ = panel.class_list().toggle_with_force("shut", !open);
    }
}

fn set_panel(side: &'static str, open: bool) {
    let focused = ui::document().active_element();
    let inside = ui::element(side).is_some_and(|p| p.contains(focused.as_ref().map(|e| e.unchecked_ref::<Node>())));
    apply(side, open);
    // The focus would be lost with the button that had it.
    let next = format!("{side}-{}", if open { "fold" } else { "rail" });
    if inside && let Some(e) = ui::element(&next).and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
        let _ = e.focus();
    }
    change(|l| if side == "left" { l.left = open } else { l.right = open });
}

fn toggle_panel(side: &'static str) {
    let open = LAYOUT.with_borrow(|l| if side == "left" { l.left } else { l.right });
    set_panel(side, !open);
}

fn show_help(open: bool) {
    ui::show("help", open);
    if let Some(button) = ui::element("help-toggle") {
        ui::set_attr(&button, "aria-expanded", if open { "true" } else { "false" });
    }
}

fn help_open() -> bool {
    ui::element("help").is_some_and(|e| !e.has_attribute("hidden"))
}

fn key(e: &KeyboardEvent) {
    let writing = ui::target(e).is_some_and(|t| ui::is_text_entry(&t) || t.has_type::<HtmlSelectElement>());
    if writing || e.repeat() || e.ctrl_key() || e.alt_key() || e.meta_key() {
        return;
    }
    match e.key().as_str() {
        "f" | "F" => toggle_panel("left"),
        "s" | "S" => toggle_panel("right"),
        "?" => show_help(!help_open()),
        "Escape" => show_help(false),
        _ => {}
    }
}

pub fn init() {
    KEEP.set(with_app(|app| app.persist).unwrap_or(false));
    let width = window().inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(NARROW);
    let saved = if KEEP.get() { load() } else { None };
    let open = width >= NARROW;
    let layout = saved.unwrap_or(Layout { left: open, right: open, ..Layout::default() });
    apply("left", layout.left);
    apply("right", layout.right);
    for (id, open) in &layout.sections {
        if let Some(e) = ui::element(id).filter(|e| e.class_list().contains("sec")) {
            let _ = e.toggle_attribute_with_force("open", *open);
        }
    }
    LAYOUT.set(layout);

    for (side, rail, fold) in [("left", "left-rail", "left-fold"), ("right", "right-rail", "right-fold")] {
        ui::on_click(rail, move || set_panel(side, true));
        ui::on_click(fold, move || set_panel(side, false));
    }
    ui::on_click("help-toggle", || show_help(!help_open()));
    ui::listen(&ui::document(), "pointerdown", |e: PointerEvent| {
        if help_open() && ui::target(&e).is_some_and(|t| matches!(t.closest("#help, #help-toggle"), Ok(None))) {
            show_help(false);
        }
    });
    ui::listen(&window(), "keydown", |e: KeyboardEvent| key(&e));
    ui::listen(&ui::document(), "click", |e: Event| {
        let section = ui::target(&e).and_then(|t| t.closest("summary").ok().flatten()).and_then(|s| s.parent_element());
        if let Some(section) = section.filter(|s| s.class_list().contains("sec")) {
            // The browser flips it after this event.
            let open = !section.has_attribute("open");
            change(|l| _ = l.sections.insert(section.id(), open));
        }
    });
}

/// Shows the panels, once they are filled; from then on they move when they fold.
pub fn ready() {
    if let Some(root) = ui::document().document_element() {
        let _ = root.set_attribute("data-ui", "");
    }
}
