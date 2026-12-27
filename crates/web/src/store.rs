//! Saved scene and test hooks in the page address.

use crate::window;
use sunroom_scene::{Scene, ShadowMode};
use web_sys::UrlSearchParams;

const KEY: &str = "sunroom-planner:scene:v1";

pub fn load() -> Option<Scene> {
    let storage = window().local_storage().ok()??;
    Scene::from_json(&storage.get_item(KEY).ok()??)
}

/// Returns false when the browser refused (storage full or disabled).
pub fn save(scene: &Scene) -> bool {
    match window().local_storage() {
        Ok(Some(storage)) => storage.set_item(KEY, &scene.to_json()).is_ok(),
        _ => false,
    }
}

/// Test hooks: `?t=600&day=172&mode=rt&heat=1&sun=0&yaw=30&pitch=35&fresh=1`.
#[derive(Default)]
pub struct Hooks {
    /// Any hook given: such a visit never writes to the saved scene.
    pub any: bool,
    pub fresh: bool,
    pub yaw_deg: Option<f32>,
    pub pitch_deg: Option<f32>,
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
        let known = ["t", "day", "mode", "heat", "sun", "yaw", "pitch", "fresh"];
        Hooks {
            any: known.iter().any(|key| query.has(key)),
            fresh: flag("fresh") == Some(true),
            yaw_deg: number("yaw").map(|v| v as f32),
            pitch_deg: number("pitch").map(|v| v as f32),
            minutes: number("t"),
            day: number("day").map(|v| v as u32),
            mode,
            heat: flag("heat"),
            sun: flag("sun"),
        }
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
