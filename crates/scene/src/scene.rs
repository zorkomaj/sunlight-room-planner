//! Serializable scene description. Lengths in metres, angles in degrees.

use serde::{Deserialize, Serialize};

pub const SCENE_VERSION: u32 = 1;

const MAX_SECTIONS: usize = 24;
const MAX_WINDOWS: usize = 48;
const MAX_OBJECTS: usize = 200;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scene {
    pub version: u32,
    pub sections: Vec<Section>,
    pub windows: Vec<Window>,
    pub objects: Vec<Object>,
    pub location: Location,
    pub time: TimeState,
    pub settings: Settings,
    pub next_id: u32,
}

/// Axis-aligned rectangular part of the room. (x, z) is the minimum corner;
/// w along +X, d along +Z, h = ceiling height.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Section {
    pub id: u32,
    pub x: f32,
    pub z: f32,
    pub w: f32,
    pub d: f32,
    pub h: f32,
}

/// North = edge at z = section.z (-Z), South = z + d, West = x, East = x + w.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    North,
    East,
    South,
    West,
}

/// Rectangular hole in one side of a section. `offset` runs along the wall in +X
/// (North/South) or +Z (East/West) from the minimum corner; `sill` = bottom height.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Window {
    pub id: u32,
    pub section: u32,
    pub side: Side,
    pub offset: f32,
    pub width: f32,
    pub height: f32,
    pub sill: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ObjectKind {
    Box,
    Preset { name: String },
    Model { key: String },
    /// A model of one of the furniture packs bundled with the app.
    Pack { pack: String, name: String },
}

/// `pos` = centre of the footprint, y = bottom. `size` = full extents. Rotation about +Y.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Object {
    pub id: u32,
    pub name: String,
    pub kind: ObjectKind,
    pub pos: [f32; 3],
    pub rot_y_deg: f32,
    pub size: [f32; 3],
    pub color: [f32; 3],
}

/// Site position and orientation. `bearing_deg` is the compass bearing of the room's -Z axis.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Location {
    pub lat_deg: f64,
    pub lon_deg: f64,
    pub utc_offset_hours: f64,
    pub bearing_deg: f64,
}

/// Local date and time of day (`minutes` since midnight).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TimeState {
    pub year: i32,
    pub day_of_year: u32,
    pub minutes: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShadowMode {
    RayTraced,
    ShadowMap,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub shadow_mode: ShadowMode,
    pub show_sun: bool,
    pub show_heatmap: bool,
    /// Some((azimuth_deg, elevation_deg)) when the user dragged the sun off its computed position.
    pub manual_sun: Option<[f64; 2]>,
    pub max_ceiling: f32,
}

impl Default for Scene {
    /// One plain section, no windows or objects.
    fn default() -> Self {
        Scene {
            version: SCENE_VERSION,
            sections: vec![Section { id: 1, w: 5.0, d: 4.0, ..Section::default() }],
            windows: Vec::new(),
            objects: Vec::new(),
            location: Location::default(),
            time: TimeState::default(),
            settings: Settings::default(),
            next_id: 2,
        }
    }
}

impl Default for Section {
    fn default() -> Self {
        Section { id: 0, x: 0.0, z: 0.0, w: 3.0, d: 3.0, h: 2.6 }
    }
}

impl Default for Window {
    fn default() -> Self {
        Window { id: 0, section: 0, side: Side::South, offset: 0.0, width: 1.2, height: 1.2, sill: 0.9 }
    }
}

impl Default for Object {
    fn default() -> Self {
        Object {
            id: 0,
            name: "Box".into(),
            kind: ObjectKind::Box,
            pos: [0.0; 3],
            rot_y_deg: 0.0,
            size: [0.8; 3],
            color: [0.6, 0.65, 0.7],
        }
    }
}

impl Default for Location {
    fn default() -> Self {
        Location { lat_deg: 51.5074, lon_deg: -0.1278, utc_offset_hours: 0.0, bearing_deg: 0.0 }
    }
}

impl Default for TimeState {
    fn default() -> Self {
        TimeState { year: 2027, day_of_year: 172, minutes: 720.0 }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            shadow_mode: ShadowMode::RayTraced,
            show_sun: true,
            show_heatmap: false,
            manual_sun: None,
            max_ceiling: 6.0,
        }
    }
}

impl Section {
    /// Length of the wall on `side`.
    fn side_len(&self, side: Side) -> f32 {
        match side {
            Side::North | Side::South => self.w,
            Side::East | Side::West => self.d,
        }
    }
}

/// Clamp, replacing non-finite values with `fallback`.
fn fix(v: f32, lo: f32, hi: f32, fallback: f32) -> f32 {
    if v.is_finite() { v.clamp(lo, hi) } else { fallback }
}

fn fix64(v: f64, lo: f64, hi: f64, fallback: f64) -> f64 {
    if v.is_finite() { v.clamp(lo, hi) } else { fallback }
}

/// Wrap degrees to [0, 360); non-finite becomes 0.
fn wrap_deg(v: f64) -> f64 {
    let w = v.rem_euclid(360.0);
    if w < 360.0 { w } else { 0.0 }
}

/// Snap to the 0.05 m grid.
fn snap(v: f32) -> f32 {
    ((v as f64 * 20.0).round() / 20.0) as f32
}

impl Scene {
    pub fn default_room() -> Scene {
        let window = |id, side, offset, width| Window { id, section: 1, side, offset, width, height: 1.3, sill: 0.9 };
        let boxed = |id, name: &str, pos, size, color| Object {
            id,
            name: name.into(),
            pos,
            size,
            color,
            ..Object::default()
        };
        Scene {
            windows: vec![
                window(2, Side::South, (5.0 - 1.6) / 2.0, 1.6),
                window(3, Side::West, (4.0 - 1.2) / 2.0, 1.2),
            ],
            objects: vec![
                boxed(4, "Desk", [2.5, 0.0, 3.55], [1.4, 0.75, 0.7], [0.29, 0.53, 0.66]),
                boxed(5, "Shelf", [3.6, 0.0, 0.2], [0.9, 1.8, 0.35], [0.78, 0.42, 0.33]),
            ],
            next_id: 6,
            ..Scene::default()
        }
    }

    /// Returns `next_id` and increments it.
    pub fn alloc_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    /// Clamp everything into valid ranges, drop orphan windows, fix ids.
    pub fn sanitize(&mut self) {
        self.version = SCENE_VERSION;
        self.settings.max_ceiling = fix(self.settings.max_ceiling, 2.5, 12.0, 6.0);
        let max_h = self.settings.max_ceiling;

        if self.sections.is_empty() {
            self.sections = Scene::default().sections;
        }
        self.sections.truncate(MAX_SECTIONS);
        for s in &mut self.sections {
            s.x = snap(fix(s.x, -30.0, 30.0, 0.0));
            s.z = snap(fix(s.z, -30.0, 30.0, 0.0));
            s.w = snap(fix(s.w, 1.0, 20.0, 3.0));
            s.d = snap(fix(s.d, 1.0, 20.0, 3.0));
            s.h = snap(fix(s.h, 2.0, max_h, 2.5)).min(max_h);
        }

        let sections = &self.sections;
        self.windows.retain(|w| sections.iter().any(|s| s.id == w.section));
        self.windows.truncate(MAX_WINDOWS);
        for w in &mut self.windows {
            let Some(s) = sections.iter().find(|s| s.id == w.section) else { continue };
            let len = s.side_len(w.side);
            w.width = fix(w.width, 0.2, len, len.min(1.2));
            w.height = fix(w.height, 0.2, s.h - 0.1, 1.2);
            w.sill = fix(w.sill, 0.0, (s.h - w.height - 0.05).max(0.0), 0.0);
            w.offset = fix(w.offset, 0.0, (len - w.width).max(0.0), 0.0);
        }

        self.objects.truncate(MAX_OBJECTS);
        for o in &mut self.objects {
            for v in &mut o.size {
                *v = fix(*v, 0.05, 10.0, 0.8);
            }
            o.pos[0] = fix(o.pos[0], -60.0, 60.0, 0.0);
            o.pos[1] = fix(o.pos[1], 0.0, 10.0, 0.0);
            o.pos[2] = fix(o.pos[2], -60.0, 60.0, 0.0);
            o.rot_y_deg = if o.rot_y_deg.is_finite() { o.rot_y_deg } else { 0.0 };
            for c in &mut o.color {
                *c = fix(*c, 0.0, 1.0, 0.5);
            }
        }

        let l = &mut self.location;
        l.lat_deg = fix64(l.lat_deg, -90.0, 90.0, 0.0);
        l.lon_deg = fix64(l.lon_deg, -180.0, 180.0, 0.0);
        l.utc_offset_hours = fix64(l.utc_offset_hours, -12.0, 14.0, 0.0);
        l.bearing_deg = wrap_deg(l.bearing_deg);
        self.time.year = self.time.year.clamp(1, 9999);
        let y = self.time.year;
        let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
        self.time.day_of_year = self.time.day_of_year.clamp(1, if leap { 366 } else { 365 });
        self.time.minutes = fix64(self.time.minutes, 0.0, 1439.99, 720.0);
        self.settings.manual_sun = self
            .settings
            .manual_sun
            .filter(|s| s.iter().all(|v| v.is_finite()))
            .map(|[az, el]| [wrap_deg(az), el.clamp(-90.0, 90.0)]);

        self.fix_ids();
    }

    /// Make `next_id` exceed every id, and give duplicate or zero ids fresh ones.
    /// Windows keep pointing at the first section holding a duplicated id.
    fn fix_ids(&mut self) {
        let ids = self
            .sections
            .iter()
            .map(|s| s.id)
            .chain(self.windows.iter().map(|w| w.id))
            .chain(self.objects.iter().map(|o| o.id));
        let mut next = self.next_id.max(ids.max().unwrap_or(0).saturating_add(1));
        let mut seen = std::collections::BTreeSet::from([0]);
        let ids = self
            .sections
            .iter_mut()
            .map(|s| &mut s.id)
            .chain(self.windows.iter_mut().map(|w| &mut w.id))
            .chain(self.objects.iter_mut().map(|o| &mut o.id));
        for id in ids {
            if !seen.insert(*id) {
                *id = next;
                next = next.saturating_add(1);
                seen.insert(*id);
            }
        }
        self.next_id = next;
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// None on parse failure; the result is sanitized.
    pub fn from_json(s: &str) -> Option<Scene> {
        let mut scene: Scene = serde_json::from_str(s).ok()?;
        scene.sanitize();
        Some(scene)
    }

    pub fn section(&self, id: u32) -> Option<&Section> {
        self.sections.iter().find(|s| s.id == id)
    }

    pub fn section_mut(&mut self, id: u32) -> Option<&mut Section> {
        self.sections.iter_mut().find(|s| s.id == id)
    }

    pub fn object(&self, id: u32) -> Option<&Object> {
        self.objects.iter().find(|o| o.id == id)
    }

    pub fn object_mut(&mut self, id: u32) -> Option<&mut Object> {
        self.objects.iter_mut().find(|o| o.id == id)
    }

    pub fn window(&self, id: u32) -> Option<&Window> {
        self.windows.iter().find(|w| w.id == id)
    }

    pub fn window_mut(&mut self, id: u32) -> Option<&mut Window> {
        self.windows.iter_mut().find(|w| w.id == id)
    }

    /// New 3 x 3 m section touching `side` of section `id`, same height.
    /// Returns 0 if `id` is unknown or the section limit is reached.
    pub fn add_section_beside(&mut self, id: u32, side: Side) -> u32 {
        if self.sections.len() >= MAX_SECTIONS {
            return 0;
        }
        let Some(s) = self.section(id) else { return 0 };
        let (x, z) = match side {
            Side::North => (s.x, s.z - 3.0),
            Side::East => (s.x + s.w, s.z),
            Side::South => (s.x, s.z + s.d),
            Side::West => (s.x - 3.0, s.z),
        };
        let h = s.h;
        let id = self.alloc_id();
        let (x, z) = (snap(x.clamp(-30.0, 30.0)), snap(z.clamp(-30.0, 30.0)));
        self.sections.push(Section { id, x, z, w: 3.0, d: 3.0, h });
        id
    }

    /// 1.2 x 1.2 m window, sill 0.9, centred on the side (shrunk to fit).
    /// Returns 0 if the section is unknown or the window limit is reached.
    pub fn add_window(&mut self, section: u32, side: Side) -> u32 {
        if self.windows.len() >= MAX_WINDOWS {
            return 0;
        }
        let Some(s) = self.section(section) else { return 0 };
        let len = s.side_len(side);
        let width = len.min(1.2);
        let height = (s.h - 0.1).min(1.2);
        let sill = (s.h - height - 0.05).clamp(0.0, 0.9);
        let id = self.alloc_id();
        let offset = (len - width) / 2.0;
        self.windows.push(Window { id, section, side, offset, width, height, sill });
        id
    }

    /// 0.8 m cube at the centre of the first section. Returns 0 at the object limit.
    pub fn add_box(&mut self) -> u32 {
        if self.objects.len() >= MAX_OBJECTS {
            return 0;
        }
        let pos = self.sections.first().map_or([0.0; 3], |s| [s.x + s.w / 2.0, 0.0, s.z + s.d / 2.0]);
        let id = self.alloc_id();
        self.objects.push(Object { id, pos, ..Object::default() });
        id
    }

    /// Adds `object` under a fresh id. Returns 0 at the object limit.
    pub fn add_object(&mut self, object: Object) -> u32 {
        if self.objects.len() >= MAX_OBJECTS {
            return 0;
        }
        let id = self.alloc_id();
        self.objects.push(Object { id, ..object });
        id
    }

    /// A copy of object `id`, moved a little aside. Returns 0 if it is unknown or at the limit.
    pub fn duplicate_object(&mut self, id: u32) -> u32 {
        let Some(mut copy) = self.object(id).cloned() else { return 0 };
        copy.pos[0] += 0.3;
        copy.pos[2] += 0.3;
        self.add_object(copy)
    }

    /// Removes a section and its windows; the last section is never removed.
    pub fn remove_section(&mut self, id: u32) {
        if self.sections.len() > 1 && self.section(id).is_some() {
            self.sections.retain(|s| s.id != id);
            self.windows.retain(|w| w.section != id);
        }
    }

    pub fn remove_window(&mut self, id: u32) {
        self.windows.retain(|w| w.id != id);
    }

    pub fn remove_object(&mut self, id: u32) {
        self.objects.retain(|o| o.id != id);
    }
}
