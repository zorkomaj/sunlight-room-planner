//! Saving the room to a file, loading one, and starting over.

use crate::app::App;
use crate::models::{self, notify};
use crate::storage::{self, Record, get_field};
use crate::{ui, window, with_app};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use std::collections::BTreeSet;
use sunroom_scene::{ObjectKind, Scene};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{Blob, BlobPropertyBag, Event, HtmlAnchorElement, HtmlInputElement, Url};

const FILE_NAME: &str = "sunroom-room.json";
const BUNDLE_NAME: &str = "sunroom-room-with-models.json";
/// Largest room file written with models in it.
const MAX_BUNDLE: usize = 60_000_000;
const MAX_BYTES: f64 = 64_000_000.0;

fn report(message: &str) {
    notify(&[message.into()], true);
}

/// Downloads `json`. Clicks an element, so it must run while the app is not borrowed.
fn download(json: &str, name: &str) {
    let save = || -> Result<(), JsValue> {
        let options = BlobPropertyBag::new();
        options.set_type("application/json");
        let parts = js_sys::Array::of1(&JsValue::from_str(json));
        let blob = Blob::new_with_str_sequence_and_options(&parts, &options)?;
        let url = Url::create_object_url_with_blob(&blob)?;
        let link: HtmlAnchorElement = ui::document().create_element("a")?.dyn_into()?;
        link.set_href(&url);
        link.set_download(name);
        link.click();
        Url::revoke_object_url(&url)
    };
    if save().is_err() {
        report("The browser refused to save the file.");
    }
}

fn export() {
    let Some(json) = with_app(|app| app.scene.to_json()) else { return };
    download(&json, FILE_NAME);
}

fn set(object: &JsValue, name: &str, value: &JsValue) {
    let _ = js_sys::Reflect::set(object, &name.into(), value);
}

fn encode(record: &Record) -> JsValue {
    let file = |name: &str, bytes: &[u8]| {
        let object: JsValue = js_sys::Object::new().into();
        set(&object, "name", &name.into());
        set(&object, "bytes", &STANDARD.encode(bytes).into());
        object
    };
    let object: JsValue = js_sys::Object::new().into();
    let extras: js_sys::Array = record.extras.iter().map(|(name, bytes)| file(name, bytes)).collect();
    set(&object, "key", &(&record.key).into());
    set(&object, "name", &(&record.name).into());
    set(&object, "main", &file(&record.file, &record.bytes));
    set(&object, "extras", &extras);
    set(&object, "upZ", &record.up_z.into());
    set(&object, "unit", &record.unit.map_or(JsValue::NULL, |u| f64::from(u).into()));
    set(&object, "triangles", &(record.triangles as f64).into());
    object
}

/// None when a part is missing, or the bytes are not the ones the key stands for.
fn decode(object: &JsValue) -> Option<Record> {
    let file = |value: &JsValue| {
        let name = get_field(value, "name").as_string()?;
        let bytes = STANDARD.decode(get_field(value, "bytes").as_string()?).ok()?;
        Some((name, bytes))
    };
    let (main, bytes) = file(&get_field(object, "main"))?;
    let extras = get_field(object, "extras").dyn_into::<js_sys::Array>().ok()?;
    let key = get_field(object, "key").as_string()?;
    (key == models::hash(&bytes)).then_some(())?;
    Some(Record {
        key,
        name: get_field(object, "name").as_string()?.chars().take(60).collect(),
        file: main,
        bytes,
        extras: extras.iter().filter_map(|e| file(&e)).collect(),
        up_z: get_field(object, "upZ").as_bool().unwrap_or(false),
        unit: get_field(object, "unit").as_f64().map(|u| u as f32),
        triangles: 0,
    })
}

async fn export_bundle() {
    let found = with_app(|app| {
        let keys: BTreeSet<String> = app
            .scene
            .objects
            .iter()
            .filter_map(|o| match &o.kind {
                ObjectKind::Model { key } => Some(key.clone()),
                _ => None,
            })
            .collect();
        (app.scene.to_json(), keys)
    });
    let Some((json, keys)) = found else { return };
    let (mut records, mut size, mut missing) = (Vec::new(), json.len(), 0);
    for key in keys {
        let Some(record) = storage::get(&key).await else {
            missing += 1;
            continue;
        };
        let bytes = record.bytes.len() + record.extras.iter().map(|e| e.1.len()).sum::<usize>();
        size += bytes / 3 * 4;
        if size > MAX_BUNDLE {
            return report("Not exported: with its models the room is larger than 60 MB.");
        }
        records.push(record);
    }
    let Ok(room) = js_sys::JSON::parse(&json) else { return };
    let models: js_sys::Array = records.iter().map(encode).collect();
    set(&room, "models", &models);
    let Some(text) = js_sys::JSON::stringify(&room).ok().and_then(|t| t.as_string()) else { return };
    download(&text, BUNDLE_NAME);
    if missing > 0 {
        report(&format!("Exported without {missing} model(s) that are not in this browser's storage."));
    } else {
        notify(&[], false);
    }
}

/// A room file is a JSON object with a list of sections; anything else is refused, because the
/// scene format fills in whatever is missing. Embedded models are taken out of it first.
fn parse(text: &str) -> Option<(Scene, Vec<JsValue>)> {
    let value = js_sys::JSON::parse(text).ok()?;
    let sections = js_sys::Reflect::get(&value, &"sections".into()).ok()?;
    if !js_sys::Array::is_array(&sections) {
        return None;
    }
    let models = get_field(&value, "models");
    if !js_sys::Array::is_array(&models) {
        return Some((Scene::from_json(text)?, Vec::new()));
    }
    let _ = js_sys::Reflect::delete_property(value.unchecked_ref::<js_sys::Object>(), &"models".into());
    let rest = js_sys::JSON::stringify(&value).ok()?.as_string()?;
    Some((Scene::from_json(&rest)?, js_sys::Array::from(&models).iter().collect()))
}

async fn load(text: String) {
    let Some((scene, models)) = parse(&text) else {
        return report("That file is not a room saved by this planner.");
    };
    drop(text);
    notify(&[], false);
    let mut failed = 0;
    let mut lines = Vec::new();
    // The same limit of triangles as for importing a file, counted for the room being loaded.
    let embedded: BTreeSet<String> = models.iter().filter_map(|m| get_field(m, "key").as_string()).collect();
    let mut triangles = with_app(|app| models::triangles_besides(app, &scene, &embedded)).unwrap_or(0);
    let mut skipped = BTreeSet::new();
    for model in models {
        models::next_frame().await;
        let Some(mut record) = decode(&model) else {
            failed += 1;
            continue;
        };
        let Ok(imported) = models::build(&record) else {
            failed += 1;
            continue;
        };
        record.triangles = imported.triangles;
        if models::uses(&scene, &record.key) {
            if triangles + record.triangles > models::TRIANGLE_BUDGET {
                lines.push(models::too_many(&record.name));
                skipped.insert(record.key);
                continue;
            }
            triangles += record.triangles;
        }
        if !storage::put(&record).await {
            lines.push(models::not_stored(&record.name));
        }
        with_app(|app| {
            // The embedded model replaces one already stored under the same key.
            app.library.put(&record, imported);
            let loaded = app.library.meshes.get(&record.key).cloned();
            app.replace_loaded(&format!("model:{}", record.key), loaded);
        });
    }
    with_app(|app| {
        for key in &skipped {
            app.drop_model(key);
        }
        app.edit(|app| app.set_scene(scene));
    });
    if failed > 0 {
        lines.push(format!("{failed} model(s) in the file were damaged and have been left out."));
    }
    lines.extend(models::load_stored(&skipped).await);
    if !lines.is_empty() {
        notify(&lines, true);
    }
}

async fn import(file: web_sys::File) {
    if file.size() > MAX_BYTES {
        return report("That file is too large to be a room.");
    }
    match JsFuture::from(file.text()).await.ok().and_then(|t| t.as_string()) {
        Some(text) => load(text).await,
        None => report("The file could not be read."),
    }
}

pub fn init() {
    ui::on_click("export-room", export);
    ui::on_click("export-bundle", || spawn_local(export_bundle()));
    if let Some(input) = ui::element("import-file").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) {
        let picker = input.clone();
        ui::on_click("import-room", move || picker.click());
        let source = input.clone();
        ui::listen(&input, "change", move |_: Event| {
            let Some(file) = source.files().and_then(|files| files.get(0)) else { return };
            // So that choosing the same file again is noticed.
            source.set_value("");
            spawn_local(import(file));
        });
    }
    ui::on_click("reset-room", || {
        let question = "Replace this room with the default one?";
        if window().confirm_with_message(question).unwrap_or(false) {
            with_app(App::reset);
        }
    });
}
