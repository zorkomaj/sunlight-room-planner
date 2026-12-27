//! Application state. The controls and the canvas input edit `scene`, `camera` or `selected` and
//! then call [`App::changed`]; everything derived is rebuilt once, in the next frame.

use crate::gfx::{Backdrop, Build, DrawItem, Frame, Gfx, Method};
use crate::heat::HeatRunner;
use crate::history::History;
use crate::models::Library;
use crate::gesture::Drag;
use crate::{edges, handles, labels};
use crate::overlay::Overlay;
use crate::packs::{self, Packs};
use crate::store::{self, Hooks};
use crate::sun::Sun;
use crate::toast::{self, Tone};
use crate::{now, ui};
use glam::{Affine3A, Mat4, Vec2, Vec3, Vec4};
use std::collections::{HashMap, HashSet};
use sunroom_scene::{
    Mesh, Object, ObjectKind, OrbitCamera, Scene, ShadowMode, Shell, Window, build_shell, object_matrix, sun_dir_room,
    unit_box, window_quad,
};
use sunroom_solar::days_in_year;
use sunroom_trace::{Blas, GpuScene, Instance, Tlas, pack};
use wasm_bindgen_futures::spawn_local;

const SAVE_DELAY_MS: f64 = 500.0;
/// Main thread time aimed for per frame, and the heat map's share of it: what is left over,
/// within these limits.
const FRAME_MS: f64 = 13.0;
const HEAT_LEAST_MS: f64 = 1.0;
const HEAT_MOST_MS: f64 = 10.0;
const HEAT_MOVING_MS: f64 = 3.0;
/// The camera counts as moving for this long after it last changed.
const MOVING_MS: f64 = 200.0;
/// Mesh index of the room shell and of the unit box.
const SHELL: usize = 0;
const BOX: usize = 1;

/// Line colours over the 3D view, the same as in style.css: blue is the selection, amber the sun.
pub const BLUE: Vec4 = Vec4::new(0.114, 0.333, 0.647, 1.0);
pub const PAPER: Vec4 = Vec4::new(0.98, 0.973, 0.953, 1.0);
const INK: Vec4 = Vec4::new(0.11, 0.118, 0.125, 1.0);
const SUN: Vec4 = Vec4::new(1.0, 0.79, 0.24, 1.0);
const AMBER: Vec4 = Vec4::new(0.90, 0.62, 0.08, 1.0);

/// What an edit touched.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Change {
    Camera,
    Selection,
    /// Date, time or manual sun.
    Sun,
    /// Objects added, removed, moved, resized or recoloured.
    Objects,
    /// Sections or windows.
    Shell,
    /// Latitude, longitude, clock offset or bearing.
    Location,
    /// Shadow mode, heat map or sun display.
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Play {
    Day,
    Year,
}

/// A part of the room that is selected, as opposed to an object.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RoomSel {
    Section(u32),
    Window(u32),
}

/// Registry key of the mesh an object is drawn with.
pub fn mesh_key(kind: &ObjectKind) -> String {
    match kind {
        ObjectKind::Box => "box".into(),
        ObjectKind::Preset { name } => format!("preset:{name}"),
        ObjectKind::Model { key } => format!("model:{key}"),
        ObjectKind::Pack { pack, name } => format!("pack:{pack}/{name}"),
    }
}

/// Meshes by index: 0 = shell, 1 = unit box, then whatever was registered. The same index is used
/// for the ray tracing structures and the GL buffers.
struct Meshes {
    index: HashMap<String, usize>,
    blases: Vec<Blas>,
    /// Indices of meshes no object uses any more, to be filled again.
    free: Vec<usize>,
}

#[derive(Default)]
struct Dirty {
    shell: bool,
    objects: bool,
    /// The set of meshes changed, so the packed scene has to be built again.
    meshes: bool,
    sun: bool,
}

pub struct App {
    pub scene: Scene,
    pub history: History,
    pub camera: OrbitCamera,
    /// The selected object. Never set together with `room_sel`.
    pub selected: Option<u32>,
    pub room_sel: Option<RoomSel>,
    /// Something was picked in the 3D view: bring its settings into sight.
    reveal: bool,
    pub drag: Drag,
    /// The windows as they were when the held section handle was grabbed.
    pub windows_before: Vec<Window>,
    /// Target and distance the camera is moving to.
    pub camera_goal: Option<(Vec3, f32)>,
    /// The sections or windows changed; see whether the camera should follow.
    framing_due: bool,
    /// Section count and bounds when last looked at.
    framed: (usize, Vec3, Vec3),
    pub play: Option<Play>,
    pub play_speed: f64,
    /// Derived from the scene; up to date after each frame.
    pub shell: Shell,
    edges: Vec<edges::Edge>,
    pub sun: Sun,
    /// Messages to show with the next frame.
    toasts: Vec<(String, Tone)>,
    pub library: Library,
    pub packs: Packs,
    pub heat: HeatRunner,
    pub gfx: Gfx,
    /// The graphics context is gone; nothing can be drawn.
    pub lost: bool,
    /// Canvas size in CSS pixels.
    pub view_size: Vec2,

    meshes: Meshes,
    tlas: Tlas,
    gpu_scene: GpuScene,
    scene_fits: bool,
    dirty: Dirty,
    redraw: bool,
    ui_dirty: bool,
    /// Only the time and the sun changed.
    time_dirty: bool,
    save_at: Option<f64>,
    pub persist: bool,
    day_fraction: f64,
    last_frame: f64,
    /// Whether the previous frame drew, and smoothed intervals between such frames.
    drew_last: bool,
    camera_moved_at: f64,
    interval_ms: f64,
    work_ms: f64,
    fps_at: f64,
    first_draw_ms: Option<f64>,
    status: String,
}

impl App {
    pub fn new() -> Result<App, String> {
        let canvas = ui::canvas().ok_or("the page has no #view canvas")?;
        let mut hooks = Hooks::from_address();
        let (saved, load_failure) = if hooks.fresh { (None, None) } else { store::load() };
        let mut scene = hooks.demo_room().or(saved).unwrap_or_else(Scene::default_room);
        hooks.apply(&mut scene);

        let mut gfx = Gfx::new(canvas)?;
        let shell = build_shell(&scene);
        let cube = unit_box();
        let mut blases = Vec::new();
        for mesh in [&shell.mesh, &cube] {
            gfx.add_mesh(mesh)?;
            blases.push(Blas::build(&mesh.positions, &mesh.indices));
        }
        let tlas = Tlas::build(&blases, &[]);
        let mut app = App {
            history: History::default(),
            sun: Sun::new(&scene),
            camera: OrbitCamera::new(),
            selected: hooks.select.and_then(|i| scene.objects.get(i)).map(|o| o.id),
            room_sel: (hooks.sel_window.and_then(|i| scene.windows.get(i)).map(|w| RoomSel::Window(w.id)))
                .or_else(|| hooks.sel_section.and_then(|i| scene.sections.get(i)).map(|s| RoomSel::Section(s.id))),
            reveal: false,
            drag: Drag::None,
            windows_before: Vec::new(),
            camera_goal: None,
            framing_due: false,
            framed: (scene.sections.len(), shell.bounds_min, shell.bounds_max),
            play: None,
            play_speed: 1.0,
            edges: edges::of(&shell.mesh),
            shell,
            toasts: load_failure.map(|text| (text.into(), Tone::Error)).into_iter().collect(),
            library: Library::default(),
            packs: Packs::default(),
            heat: HeatRunner::new(),
            gfx,
            lost: false,
            view_size: Vec2::ONE,
            gpu_scene: pack(&blases, &tlas),
            meshes: Meshes { index: HashMap::from([("box".into(), BOX)]), blases, free: Vec::new() },
            tlas,
            scene_fits: true,
            dirty: Dirty { shell: true, objects: true, meshes: true, sun: true },
            redraw: true,
            ui_dirty: true,
            time_dirty: true,
            save_at: None,
            persist: !hooks.any,
            day_fraction: 0.0,
            last_frame: now(),
            drew_last: false,
            camera_moved_at: f64::NEG_INFINITY,
            interval_ms: 0.0,
            work_ms: 0.0,
            fps_at: 0.0,
            first_draw_ms: None,
            status: String::new(),
            scene,
        };
        app.resize();
        app.camera.yaw = hooks.yaw_deg.map_or(app.camera.yaw, f32::to_radians);
        app.camera.pitch = hooks.pitch_deg.map_or(app.camera.pitch, f32::to_radians);
        app.frame_room();
        // Read once the app is in place.
        spawn_local(packs::init(std::mem::take(&mut hooks.add_pack)));
        Ok(app)
    }

    /// Call after every edit.
    pub fn changed(&mut self, kind: Change) {
        self.redraw = true;
        if kind == Change::Camera {
            self.camera_moved_at = now();
            return;
        }
        self.time_dirty = true;
        self.ui_dirty |= kind != Change::Sun;
        if kind == Change::Selection {
            return;
        }
        self.scene.sanitize();
        let now = now();
        self.history.commit(&self.scene, now);
        self.save_at = Some(now + SAVE_DELAY_MS);
        match kind {
            Change::Sun => self.dirty.sun = true,
            Change::Objects => self.dirty.objects = true,
            Change::Shell => self.dirty.shell = true,
            Change::Location => self.dirty.sun = true,
            Change::Camera | Change::Selection | Change::Settings => {}
        }
        if matches!(kind, Change::Objects | Change::Shell | Change::Location) {
            self.heat.scene_edited(now, &self.scene);
        }
        if kind == Change::Shell {
            self.framing_due = true;
        }
        if self.selected.is_some_and(|id| self.scene.object(id).is_none()) {
            self.selected = None;
        }
        let gone = match self.room_sel {
            Some(RoomSel::Section(id)) => self.scene.section(id).is_none(),
            Some(RoomSel::Window(id)) => self.scene.window(id).is_none(),
            None => false,
        };
        if gone {
            self.room_sel = None;
        }
    }

    /// Selects an object, a part of the room or nothing.
    pub fn select(&mut self, object: Option<u32>, room: Option<RoomSel>) {
        if (self.selected, self.room_sel) != (object, room) {
            (self.selected, self.room_sel) = (object, room);
            self.changed(Change::Selection);
        }
    }

    /// Like [`App::select`] for a click in the 3D view: the settings follow.
    pub fn select_seen(&mut self, object: Option<u32>, room: Option<RoomSel>) {
        self.reveal = (self.selected, self.room_sel) != (object, room);
        self.select(object, room);
    }

    /// Shows a message with the next frame.
    pub fn tell(&mut self, text: impl Into<String>, tone: Tone) {
        self.toasts.push((text.into(), tone));
    }

    /// Puts the default room in place; one undo brings back everything.
    pub fn reset(&mut self) {
        let fresh = Scene::default_room();
        if self.scene != fresh {
            self.history.push_whole(&self.scene);
        }
        self.drag = Drag::None;
        self.set_scene(fresh);
    }

    /// Runs one change of the room so that it can be undone.
    pub fn edit(&mut self, change: impl FnOnce(&mut App)) {
        self.history.begin(None, &self.scene, now());
        change(self);
        self.history.end();
    }

    /// Like [`App::edit`] for an input: quick edits of the same `field` are undone together.
    pub fn edit_field(&mut self, field: &str, change: impl FnOnce(&mut App)) {
        self.history.begin(Some(field), &self.scene, now());
        change(self);
        self.history.end();
    }

    pub fn undo(&mut self) {
        if let Some(scene) = self.history.undo(&self.scene) {
            self.restore(scene);
        }
    }

    pub fn redo(&mut self) {
        if let Some(scene) = self.history.redo(&self.scene) {
            self.restore(scene);
        }
    }

    /// Takes the room another tab saved. It is not written back, so the two cannot ping-pong.
    pub fn adopt(&mut self, scene: Scene) {
        if self.scene == scene {
            return;
        }
        if !self.history.same_room(&self.scene, &scene) {
            self.history.push_whole(&self.scene);
        }
        self.restore(scene);
        self.save_at = None;
        self.tell("Room updated from another tab.", Tone::Info);
    }

    fn restore(&mut self, scene: Scene) {
        self.scene = scene;
        self.drag = Drag::None;
        for kind in [Change::Shell, Change::Objects, Change::Location, Change::Settings] {
            self.changed(kind);
        }
    }

    /// Selects an object that was just added; `id` 0 means the room is full.
    pub fn select_new(&mut self, id: u32) {
        if id == 0 {
            self.tell("The room is full: no more objects can be added.", Tone::Error);
        } else {
            (self.selected, self.room_sel) = (Some(id), None);
        }
    }

    /// Replaces the whole scene.
    pub fn set_scene(&mut self, scene: Scene) {
        self.scene = scene;
        (self.selected, self.room_sel) = (None, None);
        self.play = None;
        for kind in [Change::Shell, Change::Objects, Change::Location, Change::Settings] {
            self.changed(kind);
        }
        self.update();
        self.frame_room();
    }

    /// Makes a mesh available under `key` (see [`mesh_key`]); an existing one is replaced.
    pub fn register_mesh(&mut self, key: &str, mesh: &Mesh) -> Result<(), String> {
        let blas = Blas::build(&mesh.positions, &mesh.indices);
        match self.meshes.index.get(key) {
            Some(&i) => {
                self.gfx.replace_mesh(i, mesh);
                self.meshes.blases[i] = blas;
            }
            None => {
                let i = match self.meshes.free.pop() {
                    Some(i) => {
                        self.gfx.replace_mesh(i, mesh);
                        self.meshes.blases[i] = blas;
                        i
                    }
                    None => {
                        let i = self.gfx.add_mesh(mesh)?;
                        self.meshes.blases.push(blas);
                        i
                    }
                };
                self.meshes.index.insert(key.into(), i);
            }
        }
        self.dirty.meshes = true;
        self.dirty.objects = true;
        self.redraw = true;
        self.heat.invalidate(now());
        Ok(())
    }

    /// Replaces the mesh under `key` if it is registered.
    pub fn replace_loaded(&mut self, key: &str, mesh: Option<Mesh>) {
        if let Some(mesh) = mesh
            && self.meshes.index.contains_key(key)
            && let Err(e) = self.register_mesh(key, &mesh)
        {
            self.tell(format!("Could not load {key}: {e}"), Tone::Error);
        }
    }

    /// Forgets a loaded model, so that objects using it are drawn as boxes.
    pub fn drop_model(&mut self, key: &str) {
        self.library.meshes.remove(key);
        self.release_mesh(&format!("model:{key}"));
    }

    fn release_mesh(&mut self, key: &str) {
        let Some(i) = self.meshes.index.remove(key) else { return };
        let cube = unit_box();
        self.gfx.replace_mesh(i, &cube);
        self.meshes.blases[i] = Blas::build(&cube.positions, &cube.indices);
        self.meshes.free.push(i);
        (self.dirty.meshes, self.dirty.objects, self.redraw) = (true, true, true);
    }

    /// A mesh the objects may be waiting for has become available.
    pub fn meshes_changed(&mut self) {
        self.dirty.objects = true;
        self.redraw = true;
        self.ui_dirty = true;
        self.heat.invalidate(now());
    }

    /// The mesh for a key: a preset, or a pack or imported model that has been loaded.
    fn source_mesh(&self, key: &str) -> Option<Mesh> {
        if key.starts_with("pack:") {
            return self.packs.mesh(key);
        }
        match key.strip_prefix("model:") {
            Some(model) => self.library.meshes.get(model).cloned(),
            None => sunroom_catalog::preset_mesh(key.strip_prefix("preset:")?),
        }
    }

    /// Frees the meshes no object uses, so that they do not count towards the size of the scene.
    fn release_unused_meshes(&mut self) {
        let used: HashSet<String> = self.scene.objects.iter().map(|o| mesh_key(&o.kind)).collect();
        let unused: Vec<String> =
            self.meshes.index.keys().filter(|key| *key != "box" && !used.contains(*key)).cloned().collect();
        for key in unused {
            self.release_mesh(&key);
        }
    }

    /// Index of the object's mesh; the unit box while its own mesh is missing.
    fn mesh_of(&self, object: &Object) -> usize {
        self.meshes.index.get(&mesh_key(&object.kind)).copied().unwrap_or(BOX)
    }

    fn load_missing_meshes(&mut self) {
        let missing: Vec<String> = self
            .scene
            .objects
            .iter()
            .map(|o| mesh_key(&o.kind))
            .filter(|key| !self.meshes.index.contains_key(key))
            .collect();
        for key in missing {
            if self.meshes.index.contains_key(&key) {
                continue;
            }
            if let Some(mesh) = self.source_mesh(&key) {
                if let Err(e) = self.register_mesh(&key, &mesh) {
                    self.tell(format!("Could not load {key}: {e}"), Tone::Error);
                }
            } else if key.starts_with("pack:")
                && let Some(notice) = self.packs.want(&key)
            {
                self.tell(notice, Tone::Error);
            }
        }
    }

    /// Rebuilds whatever is out of date.
    fn update(&mut self) {
        if self.dirty.shell {
            self.shell = build_shell(&self.scene);
            self.edges = edges::of(&self.shell.mesh);
            let mesh = &self.shell.mesh;
            self.gfx.replace_mesh(SHELL, mesh);
            self.meshes.blases[SHELL] = Blas::build(&mesh.positions, &mesh.indices);
            self.dirty.meshes = true;
        }
        if self.dirty.objects {
            self.release_unused_meshes();
            self.load_missing_meshes();
        }
        if self.dirty.objects || self.dirty.meshes {
            let shell = Instance { blas: SHELL as u32, local_to_world: Affine3A::IDENTITY, id: 0 };
            let objects = self.scene.objects.iter().map(|o| Instance {
                blas: self.mesh_of(o) as u32,
                local_to_world: object_matrix(o),
                id: o.id,
            });
            let instances: Vec<Instance> = std::iter::once(shell).chain(objects).collect();
            self.tlas = Tlas::build(&self.meshes.blases, &instances);
            let rows = if self.dirty.meshes {
                self.gpu_scene = pack(&self.meshes.blases, &self.tlas);
                None
            } else {
                self.gpu_scene.update_tlas(&self.tlas)
            };
            self.scene_fits = self.gfx.upload_scene(&self.gpu_scene, rows);
            self.gfx.shadow_stale = true;
        }
        if self.dirty.sun {
            self.sun = Sun::new(&self.scene);
            self.gfx.shadow_stale = true;
        }
        self.dirty = Dirty::default();
    }

    /// The shadow method in use: the chosen one unless it cannot work here.
    pub fn method(&self) -> Method {
        let wanted = match self.scene.settings.shadow_mode {
            ShadowMode::RayTraced => Method::RayTraced,
            ShadowMode::ShadowMap => Method::ShadowMap,
        };
        if self.usable(wanted) { wanted } else { wanted.other() }
    }

    pub fn usable(&self, method: Method) -> bool {
        let compiled = !matches!(self.gfx.build(method), Build::Failed(_));
        compiled && (method == Method::ShadowMap || self.scene_fits)
    }

    pub fn frame_room(&mut self) {
        let (lo, hi) = (self.shell.bounds_min, self.shell.bounds_max);
        self.camera.frame(lo, hi);
        if self.scene.settings.show_sun {
            self.camera.zoom(1.2);
        }
        self.camera_goal = None;
        self.framing_due = false;
        self.framed = (self.scene.sections.len(), lo, hi);
        self.changed(Change::Camera);
    }

    /// After the room changed shape: moves the view to the room when a section was added, or when
    /// the room grew out of sight.
    fn follow_room(&mut self) {
        let (lo, hi) = (self.shell.bounds_min, self.shell.bounds_max);
        let (count, old_lo, old_hi) = std::mem::replace(&mut self.framed, (self.scene.sections.len(), lo, hi));
        let grown = lo.cmplt(old_lo - 0.01).any() || hi.cmpgt(old_hi + 0.01).any();
        let outside = (0..8).any(|k| {
            let pick = |bit: i32, axis: usize| if k & bit == 0 { lo[axis] } else { hi[axis] };
            let corner = Vec3::new(pick(1, 0), pick(2, 1), pick(4, 2));
            self.to_screen(corner).is_none_or(|p| p.cmplt(Vec2::ZERO).any() || p.cmpgt(self.view_size).any())
        });
        if self.scene.sections.len() > count || (grown && outside) {
            let mut goal = self.camera;
            goal.frame(lo, hi);
            if self.scene.settings.show_sun {
                goal.zoom(1.2);
            }
            self.camera_goal = Some((goal.target, goal.distance.max(self.camera.distance)));
        }
    }

    fn ease_camera(&mut self, dt_ms: f64) {
        let Some((target, distance)) = self.camera_goal else { return };
        let k = 1.0 - (-dt_ms as f32 / 110.0).exp();
        self.camera.target = self.camera.target.lerp(target, k);
        self.camera.distance += (distance - self.camera.distance) * k;
        if self.camera.target.distance(target) < 0.005 && (self.camera.distance - distance).abs() < 0.005 {
            (self.camera.target, self.camera.distance) = (target, distance);
            self.camera_goal = None;
        }
        self.changed(Change::Camera);
    }

    /// Metres that one CSS pixel covers at the depth of `p`.
    pub fn metres_per_pixel(&self, p: Vec3) -> f32 {
        let eye = self.camera.eye();
        let depth = (p - eye).dot((self.camera.target - eye).normalize()).max(0.05);
        2.0 * depth * (self.camera.fov_y / 2.0).tan() / self.view_size.y.max(1.0)
    }

    /// The point drawn at canvas position `at`, as far from the camera as `like`.
    pub fn at_screen(&self, at: Vec2, like: Vec3) -> Vec3 {
        let (origin, dir) = self.ray(at);
        let forward = (self.camera.target - origin).normalize();
        origin + dir * ((like - origin).dot(forward) / dir.dot(forward))
    }

    /// Centre and radius of the dome the sun marker moves on. It stands on the floor, so that
    /// the sun's path meets the compass ring at the horizon.
    pub fn dome(&self) -> (Vec3, f32) {
        let (lo, hi) = (self.shell.bounds_min, self.shell.bounds_max);
        let center = (lo + hi) / 2.0;
        (Vec3::new(center.x, lo.y, center.z), (hi - lo).length() / 2.0 * 1.3)
    }

    /// Position of the sun marker while it is shown.
    pub fn sun_marker(&self) -> Option<Vec3> {
        let (center, radius) = self.dome();
        (self.scene.settings.show_sun && self.sun.up).then(|| center + self.sun.dir * radius)
    }

    /// Room position to CSS pixels on the canvas; None behind the camera.
    pub fn to_screen(&self, p: Vec3) -> Option<Vec2> {
        let c = self.camera.view_proj() * p.extend(1.0);
        let ndc = Vec2::new(c.x, -c.y) / c.w;
        (c.w > 0.01).then(|| (ndc * 0.5 + 0.5) * self.view_size)
    }

    /// Ray through a canvas position in CSS pixels.
    pub fn ray(&self, at: Vec2) -> (Vec3, Vec3) {
        let ndc = at / self.view_size * 2.0 - 1.0;
        self.camera.ray(ndc.x, -ndc.y)
    }

    /// What the ray sees of the objects and of the room. Walls hidden by culling are looked
    /// through. Returns the object id (0 = the room), the distance, the point and the normal.
    pub fn first_hit(&self, origin: Vec3, dir: Vec3) -> Option<(u32, f32, Vec3, Vec3)> {
        let mut from = 1e-4;
        for _ in 0..64 {
            let hit = self.tlas.nearest_hit(&self.meshes.blases, origin, dir, from, 1e6, None)?;
            if hit.id != 0 || hit.normal.dot(dir) < 0.0 {
                return Some((hit.id, hit.t, origin + dir * hit.t, hit.normal));
            }
            from = hit.t + 1e-4;
        }
        None
    }

    fn resize(&mut self) {
        let Some((width, height)) = ui::canvas_size() else { return };
        self.view_size = Vec2::new(width, height);
        let ratio = (crate::window().device_pixel_ratio() as f32).clamp(0.5, 2.0);
        let size = (self.view_size * ratio).round().max(Vec2::ONE);
        if self.gfx.resize(size.x as u32, size.y as u32) {
            self.camera.aspect = size.x / size.y;
            self.redraw = true;
        }
    }

    fn advance_play(&mut self, dt_ms: f64) {
        let seconds = dt_ms / 1000.0 * self.play_speed;
        let time = &mut self.scene.time;
        match self.play {
            None => return,
            Some(Play::Day) => time.minutes = (time.minutes + seconds * 30.0).rem_euclid(1440.0),
            Some(Play::Year) => {
                self.day_fraction += seconds * 15.0;
                let whole = self.day_fraction.floor();
                self.day_fraction -= whole;
                let days = days_in_year(time.year);
                time.day_of_year = (time.day_of_year - 1 + whole as u32) % days + 1;
            }
        }
        // Playback alone is not saved: it would keep moving the deadline of real edits (and
        // flood other tabs). Stopping it saves.
        let pending = self.save_at;
        self.changed(Change::Sun);
        self.save_at = pending;
    }

    fn poll_programs(&mut self) {
        for method in self.gfx.poll_programs() {
            self.redraw = true;
            self.ui_dirty = true;
            match self.gfx.build(method) {
                Build::Ready { ms } => {
                    let line = format!("sunroom: {method:?} program compiled and linked in {ms:.0} ms");
                    web_sys::console::log_1(&line.into());
                }
                Build::Failed(log) => {
                    let line = format!("sunroom: {method:?} program failed: {log}");
                    web_sys::console::error_1(&line.into());
                    let text = match method {
                        Method::RayTraced => "Ray tracing does not work on this GPU; using the shadow map.",
                        Method::ShadowMap => "The shadow map does not work on this GPU; using ray tracing.",
                    };
                    self.tell(text, Tone::Error);
                }
                Build::Pending => {}
            }
        }
    }

    /// One animation frame. Draws only when something changed.
    pub fn frame(&mut self, time: f64) {
        if self.lost {
            return;
        }
        let begin = now();
        let dt = (time - self.last_frame).clamp(0.0, 100.0);
        self.last_frame = time;
        self.poll_programs();
        self.resize();
        self.advance_play(dt);
        self.update();
        if self.framing_due && matches!(self.drag, Drag::None) {
            self.framing_due = false;
            self.follow_room();
        }
        self.ease_camera(dt);

        let drew = self.redraw && self.draw();
        if drew {
            self.redraw = false;
            ui::place_north_label(self.north_label());
            ui::place_labels(&labels::collect(self));
            ui::set_night(self.night_to_day() < 0.5);
            self.measure(dt, now() - begin, time);
        }
        self.drew_last = drew;

        let time = std::mem::take(&mut self.time_dirty);
        if std::mem::take(&mut self.ui_dirty) {
            ui::refresh(self);
        } else if time {
            ui::refresh_time(self);
        }
        if std::mem::take(&mut self.reveal) {
            ui::reveal_selection();
        }
        for (text, tone) in std::mem::take(&mut self.toasts) {
            toast::show(&text, tone);
        }
        self.publish_status();
        if self.save_at.is_some_and(|at| begin >= at) {
            self.save_now();
        }
        // Last, so that the heat map gets only what the rest of this frame left over. A refreshed
        // texture is drawn in the next frame.
        if self.scene.settings.show_heatmap {
            self.step_heat(begin);
        }
    }

    fn step_heat(&mut self, begin: f64) {
        let moving = !matches!(self.drag, Drag::None)
            || self.camera_goal.is_some()
            || begin - self.camera_moved_at < MOVING_MS;
        let most = if moving { HEAT_MOVING_MS } else { HEAT_MOST_MS };
        let budget = (FRAME_MS - (now() - begin)).min(most).max(HEAT_LEAST_MS);
        let refreshed = self.heat.step(
            begin,
            budget,
            &self.scene,
            &self.shell,
            &self.tlas,
            &self.meshes.blases,
            &mut self.gfx,
        );
        self.redraw |= refreshed;
        // Only the legend, not the whole panel.
        ui::heat_legend(self);
    }

    /// Writes a pending change to the browser storage.
    pub fn save_now(&mut self) {
        if self.save_at.take().is_some() && self.persist && !store::save(&self.scene) {
            self.tell("The browser refused to save the room.", Tone::Error);
        }
    }

    fn measure(&mut self, dt: f64, work: f64, time: f64) {
        if !self.drew_last || self.interval_ms == 0.0 {
            // First frame of a burst: the pause before it says nothing about speed.
            self.interval_ms = if self.drew_last { dt } else { self.interval_ms };
            return;
        }
        self.interval_ms += (dt - self.interval_ms) * 0.1;
        self.work_ms += (work - self.work_ms) * 0.1;
        if time - self.fps_at > 250.0 {
            self.fps_at = time;
            ui::frame_time(self.interval_ms, self.work_ms);
        }
    }

    fn draw(&mut self) -> bool {
        let mut method = self.method();
        if matches!(self.gfx.build(method), Build::Pending) {
            // Show the room with whichever program is ready first.
            method = method.other();
        }
        let canvas = self.gfx.canvas_size();
        let view_proj = self.camera.view_proj();
        let mut overlay = Overlay::new(view_proj, canvas);
        let scale = canvas.x / self.view_size.x.max(1.0);
        self.add_overlay(&mut overlay, scale);
        handles::draw(self, &mut overlay, scale);

        let mut items = vec![DrawItem {
            mesh: SHELL,
            model: Mat4::IDENTITY,
            tint: Vec3::ONE,
            highlight: Vec4::ZERO,
            cull: true,
        }];
        let mut bounds = (self.shell.bounds_min, self.shell.bounds_max);
        for o in &self.scene.objects {
            let matrix = object_matrix(o);
            for corner in self.corners(o) {
                bounds = (bounds.0.min(corner), bounds.1.max(corner));
            }
            let selected = self.selected == Some(o.id);
            items.push(DrawItem {
                mesh: self.mesh_of(o),
                model: Mat4::from(matrix),
                tint: Vec3::from(o.color),
                highlight: if selected { BLUE.truncate().extend(0.14) } else { Vec4::ZERO },
                cull: false,
            });
        }
        let day = ((self.sun.elevation_deg as f32 + 6.0) / 16.0).clamp(0.0, 1.0);
        let frame = Frame {
            method,
            view_proj,
            eye: self.camera.eye(),
            sun_dir: self.sun.dir,
            sun_color: self.sun.color(),
            ambient: 0.7 + 0.3 * day,
            backdrop: self.backdrop(),
            items: &items,
            bounds,
            show_heat: self.scene.settings.show_heatmap,
            overlay: &overlay,
        };
        let begin = now();
        let drew = self.gfx.draw(&frame);
        if drew && self.first_draw_ms.is_none() && method == self.method() {
            // Drivers finish shaders at the first use; include that in the status line.
            self.gfx.wait();
            self.first_draw_ms = Some(now() - begin);
        }
        drew
    }

    /// 0 in the dark, 1 once the sun is up.
    fn night_to_day(&self) -> f32 {
        ((self.sun.elevation_deg as f32 + 9.0) / 9.0).clamp(0.0, 1.0)
    }

    /// The surroundings of the room: blue-grey at night, warm at low sun, pale and cool at noon.
    fn backdrop(&self) -> Backdrop {
        let tones = |sky: [f32; 3], horizon: [f32; 3], ground: [f32; 3]| [sky, horizon, ground].map(Vec3::from);
        let night = tones([0.17, 0.20, 0.25], [0.25, 0.28, 0.335], [0.205, 0.235, 0.285]);
        let low = tones([0.90, 0.88, 0.86], [0.975, 0.915, 0.83], [0.905, 0.875, 0.835]);
        let noon = tones([0.895, 0.915, 0.925], [0.955, 0.955, 0.945], [0.915, 0.913, 0.90]);
        let noonward = ((self.sun.elevation_deg as f32 - 4.0) / 22.0).clamp(0.0, 1.0);
        let dawn = self.night_to_day();
        let [sky, horizon, ground] = std::array::from_fn(|i| night[i].lerp(low[i].lerp(noon[i], noonward), dawn));
        let (center, radius) = self.dome();
        let ink = PAPER.lerp(INK, dawn).truncate();
        Backdrop { sky, horizon, ground, ink, center: Vec3::new(center.x, radius, center.z) }
    }

    /// Corners of the object's bounding box in the room, slightly enlarged.
    fn corners(&self, object: &Object) -> [Vec3; 8] {
        let (lo, hi) = self.meshes.blases[self.mesh_of(object)].bounds();
        let matrix = object_matrix(object);
        let grow = 0.006 / Vec3::from(object.size).max(Vec3::splat(0.05));
        let (lo, hi) = (lo - grow, hi + grow);
        std::array::from_fn(|k| {
            let pick = |bit: usize, axis: usize| if k & bit == 0 { lo[axis] } else { hi[axis] };
            matrix.transform_point3(Vec3::new(pick(1, 0), pick(2, 1), pick(4, 2)))
        })
    }

    /// North mark on the compass ring, and where its label goes.
    fn north(&self) -> (Vec3, Vec3) {
        let (center, radius) = self.dome();
        let dir = sun_dir_room(self.scene.location.bearing_deg, 0.0, 0.0);
        (dir, center + dir * radius * 1.17)
    }

    pub fn north_label(&self) -> Option<Vec2> {
        self.to_screen(self.north().1).filter(|_| self.scene.settings.show_sun)
    }

    fn add_overlay(&self, overlay: &mut Overlay, scale: f32) {
        let eye = self.camera.eye();
        edges::draw(&self.edges, overlay, eye, 1.0 * scale, INK.truncate().extend(0.7));
        // A frame around every window that can be seen.
        for opening in &self.shell.openings {
            let inward = opening.u.cross(opening.v).normalize_or_zero();
            if inward.dot(eye - opening.origin) > 0.0 {
                outline(overlay, opening.origin + inward * 0.006, opening.u, opening.v, 1.5 * scale, INK, false);
            }
        }
        match self.room_sel {
            Some(RoomSel::Section(id)) => {
                if let Some(s) = self.scene.section(id) {
                    let (x, z) = (Vec3::X * s.w, Vec3::Z * s.d);
                    let corner = Vec3::new(s.x, 0.006, s.z);
                    outline(overlay, corner, x, z, 2.0 * scale, BLUE, true);
                    let middle = corner + (x + z) / 2.0;
                    overlay.line(middle, middle + Vec3::Y * s.h, 1.0 * scale, BLUE.truncate().extend(0.6), true);
                    outline(overlay, corner + Vec3::Y * (s.h - 0.012), x, z, 1.0 * scale, BLUE, false);
                }
            }
            Some(RoomSel::Window(id)) => {
                if let Some(q) = self.scene.window(id).and_then(|w| window_quad(&self.scene, w)) {
                    outline(overlay, q.origin, q.u, q.v, 2.0 * scale, BLUE, true);
                }
            }
            None => {}
        }
        if let Some(object) = self.selected.and_then(|id| self.scene.object(id)) {
            let corners = self.corners(object);
            for a in 0..8usize {
                for bit in [1, 2, 4] {
                    if a & bit == 0 {
                        overlay.line(corners[a], corners[a | bit], 1.5 * scale, BLUE, false);
                    }
                }
            }
        }
        if !self.scene.settings.show_sun {
            return;
        }

        let (center, radius) = self.dome();
        // Ink on the pale ground of the day, paper on the dark one of the night.
        let ink = PAPER.lerp(INK, self.night_to_day());
        let ring = ink.truncate().extend(0.75);
        let bearing = self.scene.location.bearing_deg;
        let at = |azimuth: u32, r: f32| center + sun_dir_room(bearing, azimuth as f64, 0.0) * radius * r;
        for azimuth in (0..360).step_by(3) {
            overlay.line(at(azimuth, 1.0), at(azimuth + 3, 1.0), 1.0 * scale, ring, false);
        }
        // A scale of degrees, read from the outside like that of a protractor.
        for azimuth in (0..360).step_by(10) {
            let (length, width) = match azimuth {
                a if a % 90 == 0 => (1.07, 2.0),
                a if a % 30 == 0 => (1.04, 1.0),
                _ => (1.02, 1.0),
            };
            overlay.line(at(azimuth, 1.0), at(azimuth, length), width * scale, ring, false);
        }
        // Never hidden, like its label.
        let (north, _) = self.north();
        let side = north.cross(Vec3::Y);
        let foot = center + north * radius * 1.01;
        let wing = side * radius * 0.045;
        overlay.triangle([foot + wing, foot - wing, center + north * radius * 1.12], ink, true);

        for run in &self.sun.arc {
            for pair in run.windows(2) {
                overlay.line(center + pair[0] * radius, center + pair[1] * radius, 2.0 * scale, AMBER, false);
            }
        }
        if let Some(p) = self.sun_marker() {
            let glow = Vec4::new(1.0, 0.78, 0.22, 0.45);
            overlay.disc(p, 24.0 * scale, glow, glow.truncate().extend(0.0));
            overlay.disc(p, 10.0 * scale, INK, INK);
            overlay.disc(p, 9.0 * scale, SUN, SUN);
        }
    }

    /// Once both programs have finished and a frame is on screen, tells the page (for tests).
    fn publish_status(&mut self) {
        let Some(first) = self.first_draw_ms else { return };
        let describe = |method| match self.gfx.build(method) {
            Build::Pending => None,
            Build::Ready { ms } => Some(format!("ok({ms:.0}ms)")),
            Build::Failed(_) => Some("failed".into()),
        };
        let (Some(traced), Some(mapped)) = (describe(Method::RayTraced), describe(Method::ShadowMap)) else {
            return;
        };
        if self.redraw {
            return;
        }
        let mode = match self.method() {
            Method::RayTraced => "rt",
            Method::ShadowMap => "sm",
        };
        let gpu = &self.gfx.gpu_name;
        let status = format!("mode={mode} rt={traced} sm={mapped} first-draw={first:.0}ms gpu={gpu}");
        if status != self.status {
            web_sys::console::log_1(&format!("sunroom: {status}").into());
            ui::set_page_status(&status);
            self.status = status;
        }
    }
}

/// The four edges of a rectangle.
fn outline(overlay: &mut Overlay, origin: Vec3, u: Vec3, v: Vec3, width: f32, color: Vec4, on_top: bool) {
    let corners = [origin, origin + u, origin + u + v, origin + v];
    for i in 0..4 {
        overlay.line(corners[i], corners[(i + 1) % 4], width, color, on_top);
    }
}
