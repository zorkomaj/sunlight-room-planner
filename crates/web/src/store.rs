//! Saved scene and test hooks in the page address.

use crate::{demo, models, ui, window, with_app};
use sunroom_scene::{Scene, ShadowMode};
use wasm_bindgen_futures::spawn_local;
use web_sys::{StorageEvent, UrlSearchParams};

const KEY: &str = "sunroom-planner:scene:v1";

const BACKUP_KEY: &str = "sunroom-planner:scene:backup";

/// The saved room, and what to tell the user when there is one that cannot be read. Such a one is
/// copied aside, because the next edit overwrites it.
pub fn load() -> (Option<Scene>, Option<&'static str>) {
    let Ok(Some(storage)) = window().local_storage() else { return (None, None) };
    let Ok(Some(text)) = storage.get_item(KEY) else { return (None, None) };
    if let Some(scene) = Scene::from_json(&text) {
        return (Some(scene), None);
    }
    let kept = storage.get_item(BACKUP_KEY).ok().flatten().as_deref() == Some(&text)
        || storage.set_item(BACKUP_KEY, &text).is_ok();
    let notice = if kept {
        "Saved room could not be read; a copy was kept."
    } else {
        "Saved room could not be read, and no copy could be kept."
    };
    (None, Some(notice))
}

/// Follows saves made by other tabs. The browser sends no `storage` event to the tab that wrote.
pub fn watch() {
    ui::listen(&window(), "storage", |e: StorageEvent| {
        if e.key().as_deref() != Some(KEY) {
            return;
        }
        let Some(scene) = e.new_value().and_then(|text| Scene::from_json(&text)) else { return };
        // A visit with test hooks stays as it was asked for.
        let adopted = with_app(|app| {
            if app.persist {
                app.adopt(scene);
            }
            app.persist
        });
        if adopted == Some(true) {
            spawn_local(models::load_referenced());
        }
    });
}

/// Returns false when the browser refused (storage full or disabled).
pub fn save(scene: &Scene) -> bool {
    match window().local_storage() {
        Ok(Some(storage)) => storage.set_item(KEY, &scene.to_json()).is_ok(),
        _ => false,
    }
}

/// Test hooks: `?t=600&day=172&mode=rt&heat=1&sun=0&yaw=30&pitch=35&fresh=1&demo=l&select=0`, and
/// `selsection=0` or `selwindow=0`; `addpack=<pack>/<name>,...` adds pack models.
#[derive(Default)]
pub struct Hooks {
    /// Any hook given: such a visit never writes to the saved scene.
    pub any: bool,
    pub fresh: bool,
    pub yaw_deg: Option<f32>,
    pub pitch_deg: Option<f32>,
    /// Index of the object to select.
    pub select: Option<usize>,
    /// Index of the section or window to select.
    pub sel_section: Option<usize>,
    pub sel_window: Option<usize>,
    /// Pack models to add, as `<pack>/<name>`.
    pub add_pack: Vec<String>,
    demo: bool,
    minutes: Option<f64>,
    day: Option<u32>,
    mode: Option<ShadowMode>,
    heat: Option<bool>,
    sun: Option<bool>,
}

impl Hooks {
    pub fn from_address() -> Hooks {
        let search = window().location().search().unwrap_or_default();
        let Ok(query) = UrlSearchParams::new_with_str(&search) else { return Hooks::default() };
        let number = |key: &str| query.get(key)?.parse::<f64>().ok().filter(|v| v.is_finite());
        let flag = |key: &str| Some(query.get(key)? == "1");
        let mode = match query.get("mode").as_deref() {
            Some("rt") => Some(ShadowMode::RayTraced),
            Some("sm") => Some(ShadowMode::ShadowMap),
            _ => None,
        };
        let known = ["t", "day", "mode", "heat", "sun", "yaw", "pitch", "fresh", "demo", "select", "selsection", "selwindow", "addpack"];
        Hooks {
            any: known.iter().any(|key| query.has(key)),
            fresh: flag("fresh") == Some(true),
            yaw_deg: number("yaw").map(|v| v as f32),
            pitch_deg: number("pitch").map(|v| v as f32),
            select: number("select").map(|v| v as usize),
            sel_section: number("selsection").map(|v| v as usize),
            sel_window: number("selwindow").map(|v| v as usize),
            add_pack: query.get("addpack").map_or(Vec::new(), |list| list.split(',').map(String::from).collect()),
            demo: query.get("demo").as_deref() == Some("l"),
            minutes: number("t"),
            day: number("day").map(|v| v as u32),
            mode,
            heat: flag("heat"),
            sun: flag("sun"),
        }
    }

    /// The room a `demo` hook asks for.
    pub fn demo_room(&self) -> Option<Scene> {
        self.demo.then(demo::l_room)
    }

    pub fn apply(&self, scene: &mut Scene) {
        let settings = &mut scene.settings;
        settings.shadow_mode = self.mode.unwrap_or(settings.shadow_mode);
        settings.show_heatmap = self.heat.unwrap_or(settings.show_heatmap);
        settings.show_sun = self.sun.unwrap_or(settings.show_sun);
        scene.time.minutes = self.minutes.unwrap_or(scene.time.minutes);
        scene.time.day_of_year = self.day.unwrap_or(scene.time.day_of_year);
        scene.sanitize();
    }
}
