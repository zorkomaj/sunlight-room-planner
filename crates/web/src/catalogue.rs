//! The list of presets: search, filter and add to the room.

use crate::app::{App, Change};
use crate::{ui, with_app};
use sunroom_catalog::{CATEGORIES, Preset, preset, presets};
use sunroom_scene::{Object, ObjectKind};
use web_sys::{Element, Event};

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn button(p: &Preset) -> String {
    let [w, h, d] = p.size;
    format!(
        "<button type=\"button\" data-preset=\"{}\" data-category=\"{}\">{}<small>{w} &times; {h} &times; {d} m</small></button>",
        p.name,
        escape(p.category),
        escape(p.label),
    )
}

/// Adds the preset at the centre of the first section and selects it.
fn add(app: &mut App, p: &Preset) {
    let Some(section) = app.scene.sections.first() else { return };
    let mut pos = [section.x + section.w / 2.0, 0.0, section.z + section.d / 2.0];
    // Something exactly there would hide the new object, or be hidden by it.
    while app.scene.objects.iter().any(|o| (o.pos[0] - pos[0]).abs() < 0.01 && (o.pos[2] - pos[2]).abs() < 0.01) {
        pos[0] += 0.25;
        pos[2] += 0.25;
    }
    let id = app.scene.add_object(Object {
        name: p.label.into(),
        kind: ObjectKind::Preset { name: p.name.into() },
        pos,
        size: p.size,
        color: [1.0; 3],
        ..Object::default()
    });
    app.select_new(id);
}

/// Hides the presets that do not match the search box and the category.
fn filter() {
    let search = ui::value("catalogue-search").trim().to_lowercase();
    let category = ui::value("catalogue-category");
    let mut shown = 0;
    for button in ui::all("#catalogue-list [data-preset]") {
        let name = button.get_attribute("data-preset").unwrap_or_default();
        let Some(p) = preset(&name) else { continue };
        let found = p.label.to_lowercase().contains(&search);
        let visible = found && (category.is_empty() || category == p.category);
        shown += usize::from(visible);
        let _ = if visible { button.remove_attribute("hidden") } else { button.set_attribute("hidden", "") };
    }
    ui::show("catalogue-empty", shown == 0);
}

pub fn init() {
    if let Some(select) = ui::element("catalogue-category") {
        let options: String = CATEGORIES.iter().map(|c| format!("<option>{}</option>", escape(c))).collect();
        select.set_inner_html(&format!("<option value=\"\">All</option>{options}"));
        ui::listen(&select, "change", |_: Event| filter());
    }
    if let Some(search) = ui::element("catalogue-search") {
        ui::listen(&search, "input", |_: Event| filter());
    }
    let Some(list) = ui::element("catalogue-list") else { return };
    list.set_inner_html(&presets().iter().map(button).collect::<String>());
    ui::listen(&list, "click", |e: Event| {
        let target = ui::target(&e).and_then(|t: Element| t.closest("[data-preset]").ok().flatten());
        let Some(p) = target.and_then(|t| preset(&t.get_attribute("data-preset")?)) else { return };
        with_app(|app| {
            app.edit(|app| {
                add(app, p);
                app.changed(Change::Objects);
            });
        });
    });
    // A reloaded page can keep what was typed.
    filter();
}
