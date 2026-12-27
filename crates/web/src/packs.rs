//! The bundled furniture packs: `models/index.json` is read at startup, and each pack's meshes
//! are fetched once, when the first of its models is needed.
//!
//! Everything slow is asynchronous: take data out of the app, await, then enter it again.

use crate::models::{next_frame, notify};
use crate::{catalogue, window, with_app};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use sunroom_import::decode_mesh;
use sunroom_scene::Mesh;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::Response;

/// Where an item hangs; None in the index is the floor.
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mount {
    Ceiling,
    Wall,
}

/// A sprite sheet of preview pictures, one square cell per item.
#[derive(Deserialize)]
pub struct Thumbs {
    pub file: String,
    pub cell: u32,
    pub cols: u32,
    pub hash: String,
}

#[derive(Deserialize)]
pub struct Model {
    pub name: String,
    pub label: String,
    pub category: String,
    pub size: [f32; 3],
    pub offset: usize,
    pub length: usize,
    pub triangles: usize,
    #[serde(default)]
    pub mount: Option<Mount>,
}

#[derive(Deserialize)]
pub struct Pack {
    pub id: String,
    pub title: String,
    file: String,
    hash: String,
    pub thumbs: Thumbs,
    pub models: Vec<Model>,
}

#[derive(Deserialize)]
pub struct Presets {
    pub thumbs: Thumbs,
}

#[derive(Deserialize)]
pub struct Index {
    version: u32,
    pub presets: Presets,
    pub packs: Vec<Pack>,
}

impl Index {
    pub fn pack(&self, id: &str) -> Option<&Pack> {
        self.packs.iter().find(|p| p.id == id)
    }
}

enum Data {
    Loading,
    Ready(Vec<u8>),
    Failed,
}

#[derive(Default)]
pub struct Packs {
    /// None until it has arrived, and for good when there is none.
    pub index: Option<Rc<Index>>,
    data: HashMap<String, Data>,
    /// Mesh keys the user has been told about.
    unknown: HashSet<String>,
}

impl Packs {
    /// The model behind a mesh key `pack:<pack>/<name>`.
    pub fn model(&self, key: &str) -> Option<&Model> {
        let (pack, name) = key.strip_prefix("pack:")?.split_once('/')?;
        self.index.as_ref()?.pack(pack)?.models.iter().find(|m| m.name == name)
    }

    /// The mesh for a key, if its pack is here.
    pub fn mesh(&self, key: &str) -> Option<Mesh> {
        let model = self.model(key)?;
        let pack = key.strip_prefix("pack:")?.split_once('/')?.0;
        let Data::Ready(bytes) = self.data.get(pack)? else { return None };
        decode_mesh(bytes.get(model.offset..model.offset.checked_add(model.length)?)?).ok()
    }

    /// Starts fetching the pack of a mesh key unless that has been done. Returns what to tell the
    /// user when the index does not have the model.
    pub fn want(&mut self, key: &str) -> Option<&'static str> {
        let index = self.index.clone()?;
        if self.model(key).is_none() {
            let told = !self.unknown.insert(key.into());
            return (!told).then_some("Some objects use furniture that is not bundled; they are shown as boxes.");
        }
        let pack = key.strip_prefix("pack:")?.split_once('/')?.0;
        let pack = index.pack(pack)?;
        if !self.data.contains_key(&pack.id) {
            self.data.insert(pack.id.clone(), Data::Loading);
            // Runs later, not inside this borrow of the app.
            spawn_local(load(pack.id.clone(), format!("{}?v={}", pack.file, pack.hash)));
        }
        None
    }

    /// Lets a pack that could not be fetched be asked for again.
    pub fn retry(&mut self, id: &str) {
        if matches!(self.data.get(id), Some(Data::Failed)) {
            self.data.remove(id);
        }
    }
}

/// A file of the `models` folder; names with a path in them are refused.
async fn fetch(file: &str) -> Result<Response, String> {
    let name = file.split('?').next().unwrap_or_default();
    if name.contains(['/', '\\', ':']) || name.starts_with('.') {
        return Err("not a file of the site".into());
    }
    let response = JsFuture::from(window().fetch_with_str(&format!("models/{file}"))).await;
    let response: Response = response.ok().and_then(|r| r.dyn_into().ok()).ok_or("the request failed")?;
    if response.ok() { Ok(response) } else { Err(format!("HTTP {}", response.status())) }
}

async fn bytes(file: &str) -> Result<Vec<u8>, String> {
    let body = fetch(file).await?.array_buffer().map_err(|_| "no body")?;
    let buffer = JsFuture::from(body).await.map_err(|_| "the download broke off")?;
    Ok(js_sys::Uint8Array::new(&buffer).to_vec())
}

async fn load(id: String, file: String) {
    let loaded = bytes(&file).await;
    next_frame().await;
    let failed = loaded.is_err();
    with_app(|app| {
        app.packs.data.insert(id.clone(), loaded.map_or(Data::Failed, Data::Ready));
        app.meshes_changed();
    });
    if failed {
        notify(&[format!("The models of {id} could not be fetched; they are shown as boxes.")], true);
    }
}

async fn read_index() -> Result<Index, String> {
    let text = String::from_utf8(bytes("index.json").await?).map_err(|e| e.to_string())?;
    let index: Index = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if index.version != 1 {
        return Err(format!("version {} is not known", index.version));
    }
    Ok(index)
}

/// Reads the index, then adds the models the page address asks for.
pub async fn init(add: Vec<String>) {
    match read_index().await {
        Ok(index) => {
            with_app(|app| {
                app.packs.index = Some(Rc::new(index));
                app.meshes_changed();
            });
            catalogue::rebuild();
            for key in add {
                with_app(|app| catalogue::add(app, &format!("pack:{key}")));
            }
        }
        Err(why) => {
            let line = format!("sunroom: no furniture packs, models/index.json: {why}");
            web_sys::console::warn_1(&line.into());
        }
    }
}
