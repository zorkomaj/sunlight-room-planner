//! Imported models in IndexedDB. Where the browser refuses, they are kept in memory for the visit.

use crate::window;
use std::cell::RefCell;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{IdbDatabase, IdbObjectStore, IdbObjectStoreParameters, IdbRequest, IdbTransactionMode};

const DATABASE: &str = "sunroom-planner";
const STORE: &str = "models";

/// Everything needed to build a model again.
#[derive(Clone)]
pub struct Record {
    /// Hash of the main file.
    pub key: String,
    pub name: String,
    /// Name of the main file; its extension says the format.
    pub file: String,
    pub bytes: Vec<u8>,
    pub extras: Vec<(String, Vec<u8>)>,
    pub up_z: bool,
    /// Metres per file unit; `None` guesses.
    pub unit: Option<f32>,
    pub triangles: usize,
}

thread_local! {
    static DB: RefCell<Option<IdbDatabase>> = const { RefCell::new(None) };
    static MEMORY: RefCell<HashMap<String, Record>> = RefCell::new(HashMap::new());
}

fn set(object: &JsValue, name: &str, value: &JsValue) {
    let _ = js_sys::Reflect::set(object, &name.into(), value);
}

pub fn get_field(object: &JsValue, name: &str) -> JsValue {
    js_sys::Reflect::get(object, &name.into()).unwrap_or(JsValue::UNDEFINED)
}

fn bytes_of(value: &JsValue) -> Option<Vec<u8>> {
    Some(value.dyn_ref::<js_sys::Uint8Array>()?.to_vec())
}

fn to_js(record: &Record) -> JsValue {
    let object: JsValue = js_sys::Object::new().into();
    let extras = js_sys::Array::new();
    for (name, bytes) in &record.extras {
        let extra: JsValue = js_sys::Object::new().into();
        set(&extra, "name", &name.into());
        set(&extra, "bytes", &js_sys::Uint8Array::from(bytes.as_slice()));
        extras.push(&extra);
    }
    set(&object, "key", &(&record.key).into());
    set(&object, "name", &(&record.name).into());
    set(&object, "file", &(&record.file).into());
    set(&object, "bytes", &js_sys::Uint8Array::from(record.bytes.as_slice()));
    set(&object, "extras", &extras);
    set(&object, "upZ", &record.up_z.into());
    set(&object, "unit", &record.unit.map_or(JsValue::NULL, |u| f64::from(u).into()));
    set(&object, "triangles", &(record.triangles as f64).into());
    object
}

fn from_js(object: &JsValue) -> Option<Record> {
    let text = |name| get_field(object, name).as_string();
    let extras = get_field(object, "extras").dyn_into::<js_sys::Array>().ok()?;
    Some(Record {
        key: text("key")?,
        name: text("name")?,
        file: text("file")?,
        bytes: bytes_of(&get_field(object, "bytes"))?,
        extras: extras
            .iter()
            .filter_map(|e| Some((get_field(&e, "name").as_string()?, bytes_of(&get_field(&e, "bytes"))?)))
            .collect(),
        up_z: get_field(object, "upZ").as_bool().unwrap_or(false),
        unit: get_field(object, "unit").as_f64().map(|u| u as f32),
        triangles: get_field(object, "triangles").as_f64().unwrap_or(0.0) as usize,
    })
}

/// Opens the database, making the store the first time.
async fn database() -> Result<IdbDatabase, JsValue> {
    if let Some(db) = DB.with_borrow(Clone::clone) {
        return Ok(db);
    }
    let factory = window().indexed_db()?.ok_or(JsValue::NULL)?;
    let request = factory.open_with_u32(DATABASE, 1)?;
    let upgrade = request.clone();
    let create = Closure::once_into_js(move |_: JsValue| {
        if let Ok(db) = upgrade.result().and_then(|r| r.dyn_into::<IdbDatabase>()) {
            let options = IdbObjectStoreParameters::new();
            options.set_key_path(&"key".into());
            let _ = db.create_object_store_with_optional_parameters(STORE, &options);
        }
    });
    request.set_onupgradeneeded(Some(create.unchecked_ref()));
    let opened = js_sys::Promise::new(&mut |resolve, reject| {
        request.set_onsuccess(Some(&resolve));
        request.set_onerror(Some(&reject));
    });
    JsFuture::from(opened).await?;
    let db: IdbDatabase = request.result()?.dyn_into()?;
    DB.with_borrow_mut(|slot| *slot = Some(db.clone()));
    Ok(db)
}

/// Runs one request in its own transaction and gives its result once that has committed.
async fn run(
    mode: IdbTransactionMode,
    make: impl FnOnce(&IdbObjectStore) -> Result<IdbRequest, JsValue>,
) -> Result<JsValue, JsValue> {
    let db = database().await?;
    let transaction = db.transaction_with_str_and_mode(STORE, mode)?;
    let request = make(&transaction.object_store(STORE)?)?;
    let done = js_sys::Promise::new(&mut |resolve, reject| {
        transaction.set_oncomplete(Some(&resolve));
        transaction.set_onerror(Some(&reject));
        transaction.set_onabort(Some(&reject));
    });
    JsFuture::from(done).await?;
    request.result()
}

/// False when the browser would not store it; it is then kept until the page is closed.
pub async fn put(record: &Record) -> bool {
    let value = to_js(record);
    let stored = run(IdbTransactionMode::Readwrite, |store| store.put(&value)).await.is_ok();
    MEMORY.with_borrow_mut(|all| {
        if stored {
            all.remove(&record.key);
        } else {
            all.insert(record.key.clone(), record.clone());
        }
    });
    stored
}

pub async fn get(key: &str) -> Option<Record> {
    if let Some(record) = MEMORY.with_borrow(|all| all.get(key).cloned()) {
        return Some(record);
    }
    let value = run(IdbTransactionMode::Readonly, |store| store.get(&key.into())).await.ok()?;
    from_js(&value)
}

pub async fn delete(key: &str) {
    MEMORY.with_borrow_mut(|all| all.remove(key));
    let _ = run(IdbTransactionMode::Readwrite, |store| store.delete(&key.into())).await;
}

pub async fn keys() -> Vec<String> {
    let Ok(found) = run(IdbTransactionMode::Readonly, IdbObjectStore::get_all_keys).await else {
        return Vec::new();
    };
    js_sys::Array::from(&found).iter().filter_map(|k| k.as_string()).collect()
}
