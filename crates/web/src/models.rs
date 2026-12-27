//! The user's own 3D models: picking or dropping files, the library in the "My models" panel and
//! the options of a selected model.
//!
//! Everything slow is asynchronous: take data out of the app, await, then enter it again.

use crate::app::{App, Change, mesh_key};
use crate::catalogue;
use crate::storage::{self, Record};
use crate::toast::Tone;
use crate::{ui, window, with_app};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use sunroom_import::{Extras, Imported, Options, import_with};
use sunroom_scene::{Mesh, Object, ObjectKind, Scene, build_shell};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{DragEvent, Element, Event, File, FileList, HtmlInputElement, Node};

/// Most triangles of all the different meshes in use together.
pub const TRIANGLE_BUDGET: usize = 1_500_000;
const MAX_FILE_BYTES: f64 = 100.0 * 1024.0 * 1024.0;
/// The colour of a new box, for objects whose model was deleted.
const BOX_COLOR: [f32; 3] = [0.6, 0.65, 0.7];

/// What the panel knows about a stored model.
pub struct ModelInfo {
    pub key: String,
    pub name: String,
    pub triangles: usize,
    pub up_z: bool,
    pub unit: Option<f32>,
    /// Extents in the file and suggested size; known once the model has been loaded.
    pub source_size: Option<[f32; 3]>,
    pub size: Option<[f32; 3]>,
}

#[derive(Default)]
pub struct Library {
    pub entries: Vec<ModelInfo>,
    /// Loaded models by key.
    pub meshes: HashMap<String, Mesh>,
    /// A model is being read again with other options.
    rereading: bool,
}

impl Library {
    pub fn entry(&self, key: &str) -> Option<&ModelInfo> {
        self.entries.iter().find(|e| e.key == key)
    }

    pub fn put(&mut self, record: &Record, imported: Imported) {
        let info = ModelInfo {
            key: record.key.clone(),
            name: record.name.clone(),
            triangles: imported.triangles,
            up_z: record.up_z,
            unit: record.unit,
            source_size: Some(imported.source_size),
            size: Some(fit(imported.size)),
        };
        match self.entries.iter_mut().find(|e| e.key == info.key) {
            Some(entry) => *entry = info,
            None => self.entries.push(info),
        }
        self.meshes.insert(record.key.clone(), imported.mesh);
    }
}

/// An object's size is limited per side; larger models are shrunk evenly to fit.
pub fn fit(size: [f32; 3]) -> [f32; 3] {
    let largest = size[0].max(size[1]).max(size[2]);
    if largest > 10.0 { size.map(|v| v * 10.0 / largest) } else { size }
}

/// FNV-1a, 64 bit.
pub fn hash(bytes: &[u8]) -> String {
    let h = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    format!("{h:016x}")
}

pub fn build(record: &Record) -> Result<Imported, String> {
    let options = Options { up_axis_z: record.up_z, unit_scale: record.unit };
    import_with(&record.file, &record.bytes, &Extras { files: &record.extras }, &options)
}

fn model_key(object: &Object) -> Option<&str> {
    match &object.kind {
        ObjectKind::Model { key } => Some(key),
        _ => None,
    }
}

/// Triangles of these meshes (see [`mesh_key`]); imported models not loaded count nothing.
fn mesh_triangles(app: &App, keys: &BTreeSet<String>) -> usize {
    keys.iter()
        .map(|key| {
            if let Some(name) = key.strip_prefix("preset:") {
                sunroom_catalog::preset_mesh(name).map_or(0, |m| m.indices.len() / 3)
            } else if key.starts_with("pack:") {
                app.packs.model(key).map_or(0, |m| m.triangles)
            } else {
                let mesh = key.strip_prefix("model:").and_then(|k| app.library.meshes.get(k));
                mesh.map_or(0, |m| m.indices.len() / 3)
            }
        })
        .sum()
}

/// Triangles of the shell, the box and every different mesh the objects use.
fn triangles_in_use(app: &App) -> usize {
    let keys: BTreeSet<String> = app.scene.objects.iter().map(|o| mesh_key(&o.kind)).collect();
    app.shell.mesh.indices.len() / 3 + 12 + mesh_triangles(app, &keys)
}

/// The same for a room about to be loaded, leaving out the models in `embedded`.
pub fn triangles_besides(app: &App, scene: &Scene, embedded: &BTreeSet<String>) -> usize {
    let objects = scene.objects.iter().filter(|o| model_key(o).is_none_or(|k| !embedded.contains(k)));
    let keys: BTreeSet<String> = objects.map(|o| mesh_key(&o.kind)).collect();
    build_shell(scene).mesh.indices.len() / 3 + 12 + mesh_triangles(app, &keys)
}

pub fn uses(scene: &Scene, key: &str) -> bool {
    scene.objects.iter().any(|o| model_key(o) == Some(key))
}

pub fn not_stored(name: &str) -> String {
    format!("Could not store {name} in this browser: it will be missing after a reload.")
}

/// Whether the model may be shown in the room without going over the limit.
pub fn within_budget(app: &App, key: &str, triangles: usize) -> bool {
    // `key` is that of an imported model, or the mesh key of a pack model.
    let shown = if key.starts_with("pack:") {
        app.scene.objects.iter().any(|o| mesh_key(&o.kind) == key)
    } else {
        app.library.meshes.contains_key(key) && app.scene.objects.iter().any(|o| model_key(o) == Some(key))
    };
    shown || triangles_in_use(app) + triangles <= TRIANGLE_BUDGET
}

pub fn too_many(name: &str) -> String {
    format!("{name}: not added, the room would have more than {TRIANGLE_BUDGET} triangles of models.")
}

/// Lets the page paint before heavy work.
pub async fn next_frame() {
    let painted = js_sys::Promise::new(&mut |resolve, _| {
        let after = Closure::once_into_js(move || {
            let _ = window().set_timeout_with_callback(&resolve);
        });
        let _ = window().request_animation_frame(after.unchecked_ref());
    });
    let _ = JsFuture::from(painted).await;
}

/// Shows the lines as one message, which stays when it is an error. No lines only end the
/// message about progress.
pub fn notify(lines: &[String], error: bool) {
    with_app(|app| app.tell(lines.join(" "), if error { Tone::Error } else { Tone::Info }));
}

async fn progress(text: String) {
    with_app(|app| app.tell(text, Tone::Progress));
    next_frame().await;
}

/// Puts a loaded model into the room as one undoable step. False when the room is full.
fn add_object(app: &mut App, key: &str) -> bool {
    let (Some(entry), Some(section)) = (app.library.entry(key), app.scene.sections.first()) else { return false };
    let pos = catalogue::free_place(app, section, 0.0);
    let object = Object {
        name: entry.name.clone(),
        kind: ObjectKind::Model { key: key.into() },
        pos,
        size: entry.size.unwrap_or([1.0; 3]),
        color: [1.0; 3],
        ..Object::default()
    };
    let mut added = 0;
    app.edit(|app| {
        added = app.scene.add_object(object);
        app.select_new(added);
        app.changed(Change::Objects);
    });
    added != 0
}

async fn read_file(file: &File) -> Option<Vec<u8>> {
    let buffer = JsFuture::from(file.array_buffer()).await.ok()?;
    Some(js_sys::Uint8Array::new(&buffer).to_vec())
}

fn extension(name: &str) -> String {
    name.rsplit_once('.').map_or(String::new(), |(_, e)| e.to_lowercase())
}

/// The other files of a pick that a model of this kind can refer to.
fn extras_for(file: &str, extras: &[(String, Vec<u8>)]) -> Vec<(String, Vec<u8>)> {
    let kind = extension(file);
    extras
        .iter()
        .filter(|(name, _)| match kind.as_str() {
            "obj" => extension(name) == "mtl",
            "gltf" | "glb" => extension(name) != "mtl",
            _ => false,
        })
        .cloned()
        .collect()
}

async fn import_files(files: Vec<File>) {
    let (mut lines, mut failed) = (Vec::new(), false);
    let (mut models, mut extras, mut added) = (Vec::new(), Vec::new(), Vec::new());
    for file in files {
        let name = file.name();
        if file.size() > MAX_FILE_BYTES {
            lines.push(format!("{name}: larger than 100 MB, not read."));
            failed = true;
            continue;
        }
        if ["glb", "gltf", "obj", "stl"].contains(&extension(&name).as_str()) {
            models.push(file);
        } else if let Some(bytes) = read_file(&file).await {
            extras.push((name.to_lowercase(), bytes));
        }
    }
    if models.is_empty() && lines.is_empty() {
        lines.push("Choose a GLB, glTF, OBJ or STL file (together with the files it refers to).".into());
        failed = true;
    }
    for file in models {
        let file_name = file.name();
        progress(format!("Importing {file_name}\u{2026}")).await;
        let Some(bytes) = read_file(&file).await else {
            lines.push(format!("{file_name}: could not be read."));
            failed = true;
            continue;
        };
        let key = hash(&bytes);
        let old = storage::get(&key).await;
        let stem = file_name.rsplit_once('.').map_or(file_name.as_str(), |(s, _)| s);
        let mut own = extras_for(&file_name, &extras);
        let (name, up_z, unit) = match old {
            // The same file again: its name and options stay, and so do files not picked now.
            Some(old) => {
                if own.is_empty() {
                    own = old.extras;
                }
                (old.name, old.up_z, old.unit)
            }
            None => (stem.chars().take(60).collect(), false, None),
        };
        let mut record = Record { key, name, file: file_name.clone(), bytes, extras: own, up_z, unit, triangles: 0 };
        let imported = match build(&record) {
            Ok(imported) => imported,
            Err(message) => {
                lines.push(format!("{file_name}: {message}."));
                failed = true;
                continue;
            }
        };
        record.triangles = imported.triangles;
        if with_app(|app| within_budget(app, &record.key, record.triangles)) != Some(true) {
            lines.push(too_many(&file_name));
            failed = true;
            continue;
        }
        if !storage::put(&record).await {
            lines.push(format!("{file_name}: the browser could not store it; it will be gone after a reload."));
            failed = true;
        }
        lines.extend(imported.warnings.iter().map(|w| format!("{file_name}: {w}.")));
        if imported.size.iter().any(|&v| v > 10.0) {
            lines.push(format!("{file_name}: shrunk to fit the 10 m limit."));
        }
        with_app(|app| {
            app.library.put(&record, imported);
            let loaded = app.library.meshes.get(&record.key).cloned();
            app.replace_loaded(&format!("model:{}", record.key), loaded);
            if !add_object(app, &record.key) {
                lines.push(format!("{file_name}: the room is full, so it is only in My models."));
                failed = true;
            } else {
                added.push(record.name.clone());
            }
        });
    }
    if !added.is_empty() {
        lines.insert(0, format!("Added {}.", added.join(", ")));
    }
    notify(&lines, failed);
}

fn pick(list: Option<FileList>) {
    let Some(list) = list else { return };
    let files: Vec<File> = (0..list.length()).filter_map(|i| list.get(i)).collect();
    if !files.is_empty() {
        spawn_local(import_files(files));
    }
}

/// Loads one stored model into the library.
async fn load(key: &str) -> Result<(), String> {
    let Some(record) = storage::get(key).await else { return Err("it is not in this browser's storage".into()) };
    let imported = build(&record)?;
    with_app(|app| {
        if !within_budget(app, key, imported.triangles) {
            return Err(format!("the room would have more than {TRIANGLE_BUDGET} triangles of models"));
        }
        app.library.put(&record, imported);
        app.meshes_changed();
        Ok(())
    })
    .unwrap_or(Ok(()))
}

/// Loads every model the room refers to; until then, and where that fails, it is drawn as a box.
pub async fn load_referenced() {
    let lines = load_stored(&BTreeSet::new()).await;
    if !lines.is_empty() {
        notify(&lines, true);
    }
}

/// [`load_referenced`] without `skip`, returning what to tell the user.
pub async fn load_stored(skip: &BTreeSet<String>) -> Vec<String> {
    let wanted: BTreeMap<String, String> = with_app(|app| {
        let objects = app.scene.objects.iter();
        objects
            .filter_map(|o| Some((model_key(o)?.to_string(), o.name.clone())))
            .filter(|(key, _)| !app.library.meshes.contains_key(key) && !skip.contains(key))
            .collect()
    })
    .unwrap_or_default();
    let mut lines = Vec::new();
    for (key, name) in wanted {
        next_frame().await;
        if let Err(why) = load(&key).await {
            lines.push(format!("Model of \"{name}\" shown as a box: {why}."));
        }
    }
    lines
}

/// Lists the stored models, then loads those in use.
async fn startup() {
    for key in storage::keys().await {
        let Some(record) = storage::get(&key).await else { continue };
        with_app(|app| {
            if app.library.entry(&record.key).is_none() {
                app.library.entries.push(ModelInfo {
                    key: record.key,
                    name: record.name,
                    triangles: record.triangles,
                    up_z: record.up_z,
                    unit: record.unit,
                    source_size: None,
                    size: None,
                });
                app.changed(Change::Selection);
            }
        });
    }
    load_referenced().await;
}

async fn add_to_room(key: String) {
    let loaded = with_app(|app| app.library.meshes.contains_key(&key)).unwrap_or(false);
    if !loaded {
        progress("Loading the model\u{2026}".into()).await;
        if let Err(why) = load(&key).await {
            return notify(&[format!("Not added: {why}.")], true);
        }
        notify(&[], false);
    }
    with_app(|app| {
        let Some((name, triangles)) = app.library.entry(&key).map(|e| (e.name.clone(), e.triangles)) else { return };
        if !within_budget(app, &key, triangles) {
            app.tell(too_many(&name), Tone::Error);
        } else {
            add_object(app, &key);
        }
        app.changed(Change::Selection);
    });
}

/// Removes a model from the library. Asks first, so it must run while the app is not borrowed.
fn delete(key: String) {
    let found = with_app(|app| {
        let name = app.library.entry(&key)?.name.clone();
        let used = app.scene.objects.iter().filter(|o| model_key(o) == Some(&key)).count();
        Some((name, used))
    });
    let Some(Some((name, used))) = found else { return };
    let mut question = format!("Delete the model \"{name}\"?");
    if used > 0 {
        question += &format!(" {used} object(s) using it will become plain boxes.");
    }
    if !window().confirm_with_message(&question).unwrap_or(false) {
        return;
    }
    with_app(|app| {
        app.library.entries.retain(|e| e.key != key);
        app.library.meshes.remove(&key);
        for o in &mut app.scene.objects {
            if model_key(o) == Some(&key) {
                o.kind = ObjectKind::Box;
                if o.color == [1.0; 3] {
                    o.color = BOX_COLOR;
                }
            }
        }
        app.changed(Change::Objects);
    });
    spawn_local(async move { storage::delete(&key).await });
}

/// Builds a model again from its stored bytes with other options. The stored options are not part
/// of the undo snapshots, so this clears the history: an undo would put old sizes onto the new mesh.
async fn reimport(key: String, up_z: bool, unit: Option<f32>) {
    progress("Reading the model again\u{2026}".into()).await;
    let (lines, error) = match reread(&key, up_z, unit).await {
        Ok(lines) => (lines, false),
        Err(message) => (vec![message], true),
    };
    with_app(|app| app.library.rereading = false);
    notify(&lines, error);
}

/// Returns what to tell the user.
async fn reread(key: &str, up_z: bool, unit: Option<f32>) -> Result<Vec<String>, String> {
    let Some(mut record) = storage::get(key).await else {
        return Err("The model is not in this browser's storage.".into());
    };
    let turned = record.up_z != up_z;
    (record.up_z, record.unit) = (up_z, unit);
    let imported = build(&record).map_err(|message| format!("{}: {message}.", record.file))?;
    record.triangles = imported.triangles;
    let mut lines = Vec::new();
    if !storage::put(&record).await {
        lines.push(not_stored(&record.name));
    }
    lines.extend(imported.warnings.iter().cloned());
    if imported.size.iter().any(|&v| v > 10.0) {
        lines.push("Shrunk to fit the 10 m limit.".into());
    }
    with_app(|app| {
        // Deleted while it was being read.
        let Some(old) = app.library.entry(key).map(|e| e.size) else { return };
        let size = fit(imported.size);
        app.library.put(&record, imported);
        let loaded = app.library.meshes.get(key).cloned();
        app.replace_loaded(&format!("model:{key}"), loaded);
        for o in &mut app.scene.objects {
            if model_key(o) == Some(key) {
                // A turned mesh has other proportions; a new unit keeps the user's scaling.
                o.size = match old {
                    Some(old) if !turned => fit(std::array::from_fn(|i| o.size[i] * size[i] / old[i].max(1e-6))),
                    _ => size,
                };
            }
        }
        app.changed(Change::Objects);
        app.history.clear();
        lines.push("The model was read with new options; undo history was cleared.".into());
    });
    Ok(lines)
}

const UNITS: [(&str, Option<f32>); 5] =
    [("auto", None), ("m", Some(1.0)), ("cm", Some(0.01)), ("mm", Some(0.001)), ("in", Some(0.0254))];

fn options_changed() {
    let up_z = ui::value("model-up") == "z";
    let chosen = ui::value("model-unit");
    let Some(&(_, unit)) = UNITS.iter().find(|(name, _)| *name == chosen) else { return };
    let key = with_app(|app| {
        let object = app.selected.and_then(|id| app.scene.object(id))?;
        let key = model_key(object).map(String::from)?;
        // One at a time.
        (!std::mem::replace(&mut app.library.rereading, true)).then_some(key)
    });
    if let Some(Some(key)) = key {
        spawn_local(reimport(key, up_z, unit));
    }
}

fn row(key: &str) -> String {
    format!(
        "<div class=\"item\" data-key=\"{key}\">\
         <button type=\"button\" class=\"pick\" data-act=\"add\" title=\"Add to the room\">\
         <span class=\"model-name\"></span><span class=\"meta\"></span></button>\
         <button type=\"button\" class=\"x\" data-act=\"delete\" title=\"Delete this model\" aria-label=\"Delete this model\">&times;</button></div>"
    )
}

/// Keys come from storage and room files; only the planner's own form goes into the page.
fn is_key(key: &str) -> bool {
    key.len() == 16 && key.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Fires no events, so it is safe while the app is borrowed.
pub fn refresh(app: &App) {
    let shown: Vec<&ModelInfo> = app.library.entries.iter().filter(|e| is_key(&e.key)).collect();
    ui::set_text("models-count", &shown.len().to_string());
    if let Some(list) = ui::element("models-panel") {
        let shape: String = shown.iter().map(|e| e.key.as_str()).collect::<Vec<_>>().join(" ");
        if list.get_attribute("data-shape").as_deref() != Some(&shape) {
            list.set_inner_html(&shown.iter().map(|e| row(&e.key)).collect::<String>());
            let _ = list.set_attribute("data-shape", &shape);
        }
        for entry in &shown {
            let used = app.scene.objects.iter().filter(|o| model_key(o) == Some(&entry.key)).count();
            let find = |part: &str| {
                let selector = format!("#models-panel [data-key=\"{}\"] {part}", entry.key);
                ui::document().query_selector(&selector).ok().flatten()
            };
            let detail = if used > 0 { format!("{used} in room") } else { String::new() };
            for (part, text) in [(".model-name", &entry.name), (".meta", &detail)] {
                if let Some(e) = find(part)
                    && e.text_content().as_deref() != Some(text)
                {
                    e.set_text_content(Some(text));
                }
            }
        }
    }

    let selected = app.selected.and_then(|id| app.scene.object(id)).and_then(model_key);
    ui::show("model-options", selected.is_some());
    let rereading = app.library.rereading;
    for id in ["#model-up", "#model-unit"] {
        ui::set_enabled(id, !rereading);
    }
    let Some(key) = selected else { return };
    let entry = app.library.entry(key);
    ui::show("model-choices", entry.is_some());
    let info = match entry {
        None => "This model is not in this browser's storage. Import its file again.".into(),
        Some(e) => {
            let unit = UNITS.iter().find(|(_, u)| *u == e.unit).map_or("auto", |(name, _)| name);
            for (id, value) in [("model-up", if e.up_z { "z" } else { "y" }), ("model-unit", unit)] {
                // While re-reading, the entry still holds the old options.
                if !rereading && let Some(select) = ui::element(id) {
                    ui::write(&select, value);
                }
            }
            match e.source_size {
                Some([w, h, d]) => {
                    format!("In the file: {w:.3} \u{d7} {h:.3} \u{d7} {d:.3} units, {} triangles", e.triangles)
                }
                None => "Loading\u{2026}".into(),
            }
        }
    };
    ui::set_text("model-info", &info);
}

fn carries_files(e: &DragEvent) -> bool {
    e.data_transfer().is_some_and(|d| d.types().includes(&"Files".into(), 0))
}

fn highlight(on: bool) {
    if let Some(stage) = ui::element("stage") {
        let _ = stage.class_list().toggle_with_force("drop", on);
    }
}

fn init_drop() {
    // A file dropped beside the view must not make the browser leave the page.
    for event in ["dragover", "drop"] {
        ui::listen(&ui::document(), event, |e: DragEvent| {
            if carries_files(&e) {
                e.prevent_default();
            }
        });
    }
    let Some(stage) = ui::element("stage") else { return };
    for event in ["dragenter", "dragover"] {
        ui::listen(&stage, event, |e: DragEvent| {
            if carries_files(&e) {
                e.prevent_default();
                highlight(true);
            }
        });
    }
    let area: Element = stage.clone();
    ui::listen(&stage, "dragleave", move |e: DragEvent| {
        let to = e.related_target().and_then(|t| t.dyn_into::<Node>().ok());
        if !area.contains(to.as_ref()) {
            highlight(false);
        }
    });
    ui::listen(&stage, "drop", |e: DragEvent| {
        e.prevent_default();
        highlight(false);
        pick(e.data_transfer().and_then(|d| d.files()));
    });
}

pub fn init() {
    if let Some(input) = ui::element("model-file").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) {
        let picker = input.clone();
        ui::on_click("import-model", move || picker.click());
        let source = input.clone();
        ui::listen(&input, "change", move |_: Event| {
            pick(source.files());
            // So that choosing the same file again is noticed. The files are already taken.
            source.set_value("");
        });
    }
    if let Some(list) = ui::element("models-panel") {
        ui::listen(&list, "click", |e: Event| {
            let Some(button) = ui::target(&e).and_then(|t| t.closest("[data-act]").ok().flatten()) else { return };
            let key = button.closest("[data-key]").ok().flatten().and_then(|r| r.get_attribute("data-key"));
            let Some(key) = key else { return };
            match button.get_attribute("data-act").as_deref() {
                Some("add") => spawn_local(add_to_room(key)),
                Some("delete") => delete(key),
                _ => {}
            }
        });
    }
    for id in ["model-up", "model-unit"] {
        if let Some(e) = ui::element(id) {
            ui::listen(&e, "change", |_: Event| options_changed());
        }
    }
    init_drop();
    spawn_local(startup());
}
