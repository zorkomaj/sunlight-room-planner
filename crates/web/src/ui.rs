//! The panel. Each control is one [`bind`] line: how to read the app, how to write it, and what
//! the edit changes. [`refresh`] pushes the state back into the controls.

use crate::app::{App, Change, Play, Reveal};
use crate::gfx::Method;
use crate::{catalogue, editor, file, heat, models, sun, window, with_app};
use std::cell::RefCell;
use std::rc::Rc;
use sunroom_scene::{Scene, ShadowMode};
use sunroom_solar::{days_in_year, month_day};
use wasm_bindgen::convert::FromWasmAbi;
use wasm_bindgen::prelude::*;
use web_sys::{
    AddEventListenerOptions, Document, Element, Event, EventTarget, HtmlCanvasElement, HtmlElement,
    HtmlInputElement, HtmlSelectElement,
};

type Getter = Rc<dyn Fn(&App) -> String>;

thread_local! {
    /// Control id and how to get its value.
    static BINDINGS: RefCell<Vec<(String, Getter)>> = const { RefCell::new(Vec::new()) };
}

pub fn document() -> Document {
    window().document().expect("page has a document")
}

pub fn element(id: &str) -> Option<Element> {
    document().get_element_by_id(id)
}

fn html_element(id: &str) -> Option<HtmlElement> {
    element(id)?.dyn_into().ok()
}

fn warn_missing(id: &str) {
    web_sys::console::warn_1(&format!("sunroom: no element #{id}").into());
}

pub fn canvas() -> Option<HtmlCanvasElement> {
    element("view")?.dyn_into().ok()
}

/// Size of the canvas element in CSS pixels; None while it is hidden.
pub fn canvas_size() -> Option<(f32, f32)> {
    let canvas = canvas()?;
    let (width, height) = (canvas.client_width(), canvas.client_height());
    (width > 0 && height > 0).then_some((width as f32, height as f32))
}

pub fn listen<E: FromWasmAbi + 'static>(target: &EventTarget, event: &str, handler: impl FnMut(E) + 'static) {
    let handler = Closure::<dyn FnMut(E)>::new(handler).into_js_value();
    let _ = target.add_event_listener_with_callback(event, handler.unchecked_ref());
}

/// Like [`listen`], for scroll events whose default action the handler prevents.
pub fn listen_active<E: FromWasmAbi + 'static>(
    target: &EventTarget,
    event: &str,
    handler: impl FnMut(E) + 'static,
) {
    let handler = Closure::<dyn FnMut(E)>::new(handler).into_js_value();
    let options = AddEventListenerOptions::new();
    options.set_passive(false);
    let _ = target.add_event_listener_with_callback_and_add_event_listener_options(
        event,
        handler.unchecked_ref(),
        &options,
    );
}

pub fn on_click(id: &str, mut handler: impl FnMut() + 'static) {
    match element(id) {
        Some(e) => listen(&e, "click", move |_: Event| handler()),
        None => warn_missing(id),
    }
}

/// Current value of an input or select; checkboxes give "true" or "false".
pub fn read(e: &Element) -> String {
    if let Some(input) = e.dyn_ref::<HtmlInputElement>() {
        if input.type_() == "checkbox" { input.checked().to_string() } else { input.value() }
    } else {
        e.dyn_ref::<HtmlSelectElement>().map(|s| s.value()).unwrap_or_default()
    }
}

/// Sets a value without firing events.
pub fn write(e: &Element, value: &str) {
    if read(e) == value {
        return;
    }
    if let Some(input) = e.dyn_ref::<HtmlInputElement>() {
        if input.type_() == "checkbox" { input.set_checked(value == "true") } else { input.set_value(value) }
    } else if let Some(select) = e.dyn_ref::<HtmlSelectElement>() {
        select.set_value(value);
    }
}

pub fn is_text_entry(e: &Element) -> bool {
    e.dyn_ref::<HtmlInputElement>().is_some_and(|i| matches!(i.type_().as_str(), "number" | "text" | "search"))
}

/// Current value of the input or select `id`.
pub fn value(id: &str) -> String {
    element(id).map(|e| read(&e)).unwrap_or_default()
}

pub fn all(selector: &str) -> Vec<Element> {
    let Ok(found) = document().query_selector_all(selector) else { return Vec::new() };
    (0..found.length()).filter_map(|i| found.get(i)?.dyn_into().ok()).collect()
}

/// The element an event happened on.
pub fn target(e: &Event) -> Option<Element> {
    e.target()?.dyn_into().ok()
}

/// Connects the input, select or checkbox `id`. `set` gets the control's text and returns false to
/// reject it. Binding an id again, after its element was rebuilt, replaces the old binding.
pub fn bind(
    id: &str,
    kind: Change,
    get: impl Fn(&App) -> String + 'static,
    set: impl Fn(&mut App, &str) -> bool + 'static,
) {
    let Some(e) = element(id) else { return warn_missing(id) };
    let get: Getter = Rc::new(get);
    BINDINGS.with_borrow_mut(|all| {
        all.retain(|(other, _)| other != id);
        all.push((id.into(), get.clone()));
    });
    let source = e.clone();
    let field = id.to_string();
    listen(&e, "input", move |_: Event| {
        let text = read(&source);
        with_app(|app| {
            let apply = |app: &mut App| {
                if set(app, &text) {
                    app.changed(kind);
                }
            };
            // Moving through the day or the year is not an edit of the room.
            if kind == Change::Sun { apply(app) } else { app.edit_field(&field, apply) }
        });
    });
    if is_text_entry(&e) {
        // While typing the text is left alone; afterwards show the value really in use.
        let source = e.clone();
        listen(&e, "change", move |_: Event| {
            if let Some(value) = with_app(|app| get(app)) {
                write(&source, &value);
            }
        });
    }
}

/// [`bind`] for a number; text that is not a number is ignored.
pub fn bind_number(
    id: &str,
    kind: Change,
    get: impl Fn(&Scene) -> f64 + 'static,
    set: impl Fn(&mut Scene, f64) + 'static,
) {
    bind(
        id,
        kind,
        // Rounded for display, so that f32 values do not show their conversion noise.
        move |app| ((get(&app.scene) * 1e4).round() / 1e4).to_string(),
        move |app, text| match text.trim().parse::<f64>() {
            Ok(v) if v.is_finite() => {
                set(&mut app.scene, v);
                true
            }
            _ => false,
        },
    );
}

pub fn bind_check(
    id: &str,
    kind: Change,
    get: impl Fn(&Scene) -> bool + 'static,
    set: impl Fn(&mut Scene, bool) + 'static,
) {
    bind(
        id,
        kind,
        move |app| get(&app.scene).to_string(),
        move |app, text| {
            set(&mut app.scene, text == "true");
            true
        },
    );
}

pub fn set_text(id: &str, text: &str) {
    if let Some(e) = element(id)
        && e.text_content().as_deref() != Some(text)
    {
        e.set_text_content(Some(text));
    }
}

pub fn show(id: &str, visible: bool) {
    if let Some(e) = html_element(id) {
        let _ = if visible { e.remove_attribute("hidden") } else { e.set_attribute("hidden", "") };
    }
}

pub fn set_enabled(selector: &str, enabled: bool) {
    if let Ok(Some(e)) = document().query_selector(selector) {
        let _ = if enabled { e.remove_attribute("disabled") } else { e.set_attribute("disabled", "") };
    }
}

pub fn set_page_status(status: &str) {
    if let Some(root) = document().document_element().and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
        let _ = root.dataset().set("status", status);
        let _ = root.dataset().set("ready", "1");
    }
}

pub fn init() {
    use Change::{Location, Settings, Sun};
    // Each of these puts the sun back on its real path, so that the control always does something.
    let sun_control = |id, kind, get: fn(&Scene) -> f64, set: fn(&mut Scene, f64)| {
        bind_number(id, kind, get, move |s, v| {
            set(s, v);
            s.settings.manual_sun = None;
        });
    };
    sun_control("time", Sun, |s| s.time.minutes.floor(), |s, v| s.time.minutes = v);
    sun_control("day", Sun, |s| s.time.day_of_year.into(), |s, v| s.time.day_of_year = v.max(1.0) as u32);
    sun_control("lat", Location, |s| s.location.lat_deg, |s, v| s.location.lat_deg = v);
    sun_control("lon", Location, |s| s.location.lon_deg, |s, v| s.location.lon_deg = v);
    sun_control("utc", Location, |s| s.location.utc_offset_hours, |s, v| s.location.utc_offset_hours = v);
    sun_control("bearing", Location, |s| s.location.bearing_deg, |s, v| s.location.bearing_deg = v);
    bind_check("show-heat", Settings, |s| s.settings.show_heatmap, |s, v| s.settings.show_heatmap = v);
    bind_check("show-sun", Settings, |s| s.settings.show_sun, |s, v| s.settings.show_sun = v);
    bind(
        "shadow-mode",
        Settings,
        |app| if app.method() == Method::RayTraced { "rt" } else { "sm" }.into(),
        |app, text| {
            app.scene.settings.shadow_mode =
                if text == "rt" { ShadowMode::RayTraced } else { ShadowMode::ShadowMap };
            true
        },
    );
    bind(
        "play-speed",
        Settings,
        |app| app.play_speed.to_string(),
        |app, text| {
            app.play_speed = text.parse().unwrap_or(1.0);
            true
        },
    );

    for (id, play) in [("play-day", Play::Day), ("play-year", Play::Year)] {
        on_click(id, move || {
            with_app(|app| {
                app.play = if app.play == Some(play) { None } else { Some(play) };
                // Playing moves the real sun, which a hand-placed one would hide.
                app.scene.settings.manual_sun = None;
                app.changed(Sun);
            });
        });
    }
    on_click("sun-reset", || {
        with_app(|app| {
            app.edit(|app| {
                app.scene.settings.manual_sun = None;
                app.changed(Sun);
            });
        });
    });
    on_click("add-box", || {
        with_app(|app| {
            app.edit(|app| {
                let id = app.scene.add_box();
                app.select_new(id);
                app.changed(Change::Objects);
            });
        });
    });
    on_click("undo", || {
        with_app(App::undo);
    });
    on_click("redo", || {
        with_app(App::redo);
    });
    editor::init();
    catalogue::init();
    file::init();
    models::init();

    if let Some(bar) = html_element("heat-bar") {
        let _ = bar.style().set_property("background", &heat::css_gradient());
    }
}

/// Shows the app's state in the panel. Fires no events, so it is safe while the app is borrowed.
pub fn refresh(app: &App) {
    let focused = document().active_element();
    // Before the values are written, so that day 366 is not cut off.
    if let Some(day) = element("day") {
        let _ = day.set_attribute("max", &days_in_year(app.scene.time.year).to_string());
    }
    let all = BINDINGS.with_borrow(Vec::clone);
    for (id, get) in all {
        let Some(e) = element(&id) else { continue };
        if focused.as_ref() != Some(&e) || !is_text_entry(&e) {
            write(&e, &get(app));
        }
    }

    let (time, settings) = (&app.scene.time, &app.scene.settings);
    set_text("time-label", &sun::clock(time.minutes));
    const MONTHS: [&str; 12] =
        ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let (month, day) = month_day(time.year, time.day_of_year);
    set_text("day-label", &format!("{day} {}", MONTHS[month as usize - 1]));
    for (id, play, idle) in [("play-day", Play::Day, "Play day"), ("play-year", Play::Year, "Play year")] {
        let on = app.play == Some(play);
        if let Some(e) = element(id) {
            let _ = e.set_attribute("aria-pressed", if on { "true" } else { "false" });
        }
        set_text(id, if on { "Stop" } else { idle });
    }
    set_enabled("#sun-reset", settings.manual_sun.is_some());
    set_enabled("#undo", app.history.can_undo());
    set_enabled("#redo", app.history.can_redo());
    editor::refresh(app);
    models::refresh(app);
    for (value, method) in [("rt", Method::RayTraced), ("sm", Method::ShadowMap)] {
        set_enabled(&format!("#shadow-mode option[value={value}]"), app.usable(method));
    }

    if let Some(list) = element("sun-info") {
        let rows = app.sun.readout(&app.scene);
        let html: String = rows.iter().map(|(name, value)| format!("<dt>{name}</dt><dd>{value}</dd>")).collect();
        if list.inner_html() != html {
            list.set_inner_html(&html);
        }
    }

    show("heat-legend", settings.show_heatmap);
    heat_legend(app);

    set_text("gpu", &app.gfx.gpu_name);
    set_text("fps", &app.fps_text);
    set_text("notice", &app.notice);
    if let Some(e) = element("notice") {
        let error = !app.notice.is_empty() && app.notice == app.error_notice;
        let _ = e.class_list().toggle_with_force("error", error);
    }
}

pub fn heat_legend(app: &App) {
    let (progress, max) = app.heat.status();
    set_text("heat-progress", &progress);
    set_text("heat-max", &max);
    set_text("heat-note", &app.heat.resolution());
}

/// Keeps the "N" over the compass's north mark.
pub fn place_north_label(at: Option<glam::Vec2>) {
    show("north-label", at.is_some());
    if let (Some(at), Some(label)) = (at, html_element("north-label")) {
        let place = format!("translate({:.1}px, {:.1}px) translate(-50%, -50%)", at.x, at.y);
        let _ = label.style().set_property("transform", &place);
    }
}

/// Shows the dimension labels, reusing the elements of earlier frames.
pub fn place_labels(labels: &[(glam::Vec2, String)]) {
    let Some(parent) = element("labels") else { return };
    let children = parent.children();
    while (children.length() as usize) < labels.len() {
        let Ok(label) = document().create_element("div") else { return };
        label.set_class_name("dim");
        if parent.append_child(&label).is_err() {
            return;
        }
    }
    for i in 0..children.length() {
        let Some(label) = children.item(i).and_then(|c| c.dyn_into::<HtmlElement>().ok()) else { continue };
        let Some((at, text)) = labels.get(i as usize) else {
            let _ = label.set_attribute("hidden", "");
            continue;
        };
        let _ = label.remove_attribute("hidden");
        if label.text_content().as_deref() != Some(text) {
            label.set_text_content(Some(text));
        }
        let place = format!("translate({:.1}px, {:.1}px) translate(-50%, -50%)", at.x, at.y);
        let _ = label.style().set_property("transform", &place);
    }
}

/// Opens the panel group of a selection and scrolls to it. Dispatches events, so it must run while
/// the app is not borrowed.
pub fn reveal(what: Reveal) {
    let (group, target) = match what {
        Reveal::Object => ("selection-group", "#selection-group".to_string()),
        Reveal::Section(id) => ("room-group", format!("#sections-panel [data-id=\"{id}\"]")),
        Reveal::Window(id) => ("windows-group", format!("#windows-panel [data-id=\"{id}\"]")),
    };
    if let Some(group) = element(group) {
        let _ = group.set_attribute("open", "");
    }
    if let Ok(Some(e)) = document().query_selector(&target) {
        e.scroll_into_view_with_bool(false);
    }
}
