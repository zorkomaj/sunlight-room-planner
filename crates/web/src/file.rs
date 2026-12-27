//! Saving the room to a file, loading one, and starting over.

use crate::app::{App, Change};
use crate::{ui, window, with_app};
use sunroom_scene::Scene;
use wasm_bindgen::prelude::*;
use web_sys::{Blob, BlobPropertyBag, Event, HtmlAnchorElement, HtmlInputElement, Url};

const FILE_NAME: &str = "sunroom-room.json";
const MAX_BYTES: f64 = 2_000_000.0;

/// Downloads the room. Clicks an element, so it must run while the app is not borrowed.
fn export() {
    let Some(json) = with_app(|app| app.scene.to_json()) else { return };
    let download = || -> Result<(), JsValue> {
        let options = BlobPropertyBag::new();
        options.set_type("application/json");
        let parts = js_sys::Array::of1(&JsValue::from_str(&json));
        let blob = Blob::new_with_str_sequence_and_options(&parts, &options)?;
        let url = Url::create_object_url_with_blob(&blob)?;
        let link: HtmlAnchorElement = ui::document().create_element("a")?.dyn_into()?;
        link.set_href(&url);
        link.set_download(FILE_NAME);
        link.click();
        Url::revoke_object_url(&url)
    };
    if download().is_err() {
        report("The browser refused to save the file.");
    }
}

fn report(message: &str) {
    with_app(|app| {
        app.notice = message.into();
        app.changed(Change::Selection);
    });
}

/// A room file is a JSON object with a list of sections; anything else is refused, because the
/// scene format fills in whatever is missing.
fn parse(text: &str) -> Option<Scene> {
    let value = js_sys::JSON::parse(text).ok()?;
    let sections = js_sys::Reflect::get(&value, &"sections".into()).ok()?;
    if !js_sys::Array::is_array(&sections) {
        return None;
    }
    Scene::from_json(text)
}

fn load(text: &str) {
    let Some(scene) = parse(text) else { return report("That file is not a room saved by this planner.") };
    with_app(|app| {
        app.notice.clear();
        app.edit(|app| app.set_scene(scene));
    });
}

fn import(input: &HtmlInputElement) {
    let Some(file) = input.files().and_then(|files| files.get(0)) else { return };
    // So that choosing the same file again is noticed.
    input.set_value("");
    if file.size() > MAX_BYTES {
        return report("That file is too large to be a room.");
    }
    let read = Closure::once_into_js(|text: JsValue| load(&text.as_string().unwrap_or_default()));
    let failed = Closure::once_into_js(|_: JsValue| report("The file could not be read."));
    // `Promise::then` in js_sys wants typed closures; the plain method takes the two functions.
    let text = file.text();
    let then = js_sys::Reflect::get(&text, &"then".into()).map(js_sys::Function::from);
    if then.and_then(|then| then.call2(&text, &read, &failed)).is_err() {
        report("The file could not be read.");
    }
}

pub fn init() {
    ui::on_click("export-room", export);
    if let Some(input) = ui::element("import-file").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) {
        let picker = input.clone();
        ui::on_click("import-room", move || picker.click());
        let source = input.clone();
        ui::listen(&input, "change", move |_: Event| import(&source));
    }
    ui::on_click("reset-room", || {
        let question = "Replace this room with the default one?";
        if window().confirm_with_message(question).unwrap_or(false) {
            with_app(|app: &mut App| app.edit(|app| app.set_scene(Scene::default_room())));
        }
    });
}
