//! Undo and redo as snapshots of the scene. Only the room's content counts: the date, the time
//! and the view settings are never undone, except when the whole room was replaced by a reset.

use sunroom_scene::Scene;

const LIMIT: usize = 100;
/// Edits of one field closer together than this become one entry.
const MERGE_MS: f64 = 1000.0;

#[derive(Default)]
pub struct History {
    /// Snapshots; `true` marks one that is restored whole, date, time and view settings included.
    undo: Vec<(Scene, bool)>,
    redo: Vec<(Scene, bool)>,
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
        self.push(before, false);
        self.last = field.map(|f| (f, now));
    }

    fn push(&mut self, before: Scene, whole: bool) {
        if self.undo.len() >= LIMIT {
            self.undo.remove(0);
        }
        self.undo.push((before, whole));
        self.redo.clear();
    }

    /// An entry that brings back everything, for replacing the whole room.
    pub fn push_whole(&mut self, before: &Scene) {
        (self.pending, self.last) = (None, None);
        self.push(before.clone(), true);
    }

    /// Whether two scenes differ at most in date, time and view settings.
    pub fn same_room(&self, a: &Scene, b: &Scene) -> bool {
        same_content(a, b)
    }

    /// Forgets all entries, for changes that cannot be undone.
    pub fn clear(&mut self) {
        *self = History::default();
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
        let (snapshot, whole) = self.undo.pop()?;
        self.redo.push((current.clone(), whole));
        (self.pending, self.last) = (None, None);
        Some(if whole { snapshot } else { restored(snapshot, current) })
    }

    pub fn redo(&mut self, current: &Scene) -> Option<Scene> {
        let (snapshot, whole) = self.redo.pop()?;
        self.undo.push((current.clone(), whole));
        (self.pending, self.last) = (None, None);
        Some(if whole { snapshot } else { restored(snapshot, current) })
    }
}
