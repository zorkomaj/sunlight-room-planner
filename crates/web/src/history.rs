//! Undo and redo as snapshots of the scene. Only the room's content counts: the date, the time
//! and the view settings are never undone.

use sunroom_scene::Scene;

const LIMIT: usize = 100;
/// Edits of one field closer together than this become one entry.
const MERGE_MS: f64 = 1000.0;

#[derive(Default)]
pub struct History {
    undo: Vec<Scene>,
    redo: Vec<Scene>,
    /// The scene as it was when the current gesture began, not yet known to have changed anything.
    pending: Option<(Option<String>, Scene)>,
    /// Field and time of the newest entry.
    last: Option<(String, f64)>,
}

fn same_content(a: &Scene, b: &Scene) -> bool {
    a.sections == b.sections
        && a.windows == b.windows
        && a.objects == b.objects
        && a.location == b.location
        && a.settings.manual_sun == b.settings.manual_sun
        && a.settings.max_ceiling == b.settings.max_ceiling
}

/// `snapshot` with the date, time and view settings of `now`.
fn restored(mut snapshot: Scene, now: &Scene) -> Scene {
    snapshot.time = now.time.clone();
    let settings = &mut snapshot.settings;
    settings.shadow_mode = now.settings.shadow_mode;
    settings.show_sun = now.settings.show_sun;
    settings.show_heatmap = now.settings.show_heatmap;
    snapshot
}

impl History {
    /// Call before a gesture edits the scene. `field` names an input whose edits may merge.
    pub fn begin(&mut self, field: Option<&str>, scene: &Scene, now: f64) {
        self.pending = None;
        if let (Some(field), Some((last, at))) = (field, &mut self.last)
            && field == last
            && now - *at < MERGE_MS
        {
            *at = now;
            return;
        }
        self.pending = Some((field.map(Into::into), scene.clone()));
    }

    /// Call after each edit: the first one that really changes something makes the entry.
    pub fn commit(&mut self, scene: &Scene, now: f64) {
        if self.pending.as_ref().is_none_or(|(_, before)| same_content(before, scene)) {
            return;
        }
        let Some((field, before)) = self.pending.take() else { return };
        if self.undo.len() >= LIMIT {
            self.undo.remove(0);
        }
        self.undo.push(before);
        self.redo.clear();
        self.last = field.map(|f| (f, now));
    }

    pub fn end(&mut self) {
        self.pending = None;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// The scene to show instead of `current`.
    pub fn undo(&mut self, current: &Scene) -> Option<Scene> {
        let snapshot = self.undo.pop()?;
        self.redo.push(current.clone());
        (self.pending, self.last) = (None, None);
        Some(restored(snapshot, current))
    }

    pub fn redo(&mut self, current: &Scene) -> Option<Scene> {
        let snapshot = self.redo.pop()?;
        self.undo.push(current.clone());
        (self.pending, self.last) = (None, None);
        Some(restored(snapshot, current))
    }
}
