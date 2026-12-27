//! Application state. The controls and the canvas input edit `scene`, `camera` or `selected` and
//! then call [`App::changed`]; everything derived is rebuilt once, in the next frame.

use crate::gfx::{Build, DrawItem, Frame, Gfx, Method};
use crate::heat::HeatRunner;
use crate::history::History;
use crate::input::Drag;
use crate::overlay::Overlay;
use crate::store::{self, Hooks};
use crate::sun::Sun;
use crate::{now, ui};
use glam::{Affine3A, Mat4, Vec2, Vec3, Vec4};
use std::collections::HashMap;
use sunroom_scene::{
    Mesh, Object, ObjectKind, OrbitCamera, Scene, ShadowMode, Shell, build_shell, object_matrix, sun_dir_room,
    unit_box,
};
use sunroom_trace::{Blas, GpuScene, Instance, Tlas, pack};

const SAVE_DELAY_MS: f64 = 500.0;
/// Mesh index of the room shell and of the unit box.
const SHELL: usize = 0;
const BOX: usize = 1;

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

/// Registry key of the mesh an object is drawn with.
pub fn mesh_key(kind: &ObjectKind) -> String {
    match kind {
        ObjectKind::Box => "box".into(),
        ObjectKind::Preset { name } => format!("preset:{name}"),
        ObjectKind::Model { key } => format!("model:{key}"),
    }
}

/// Meshes made on demand, the first time an object needs them; imported models are handed to
/// [`App::register_mesh`] instead.
fn builtin_mesh(key: &str) -> Option<Mesh> {
    sunroom_catalog::preset_mesh(key.strip_prefix("preset:")?)
}

/// Meshes by index: 0 = shell, 1 = unit box, then whatever was registered. The same index is used
/// for the ray tracing structures and the GL buffers.
struct Meshes {
    index: HashMap<String, usize>,
    blases: Vec<Blas>,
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
    pub selected: Option<u32>,
    pub drag: Drag,
    pub play: Option<Play>,
    pub play_speed: f64,
    /// Derived from the scene; up to date after each frame.
    pub shell: Shell,
    pub sun: Sun,
    /// Shown in the panel until replaced.
    pub notice: String,
    pub heat: HeatRunner,
    pub gfx: Gfx,
    /// The graphics context is gone; nothing can be drawn.
    pub lost: bool,
    /// Canvas size in CSS pixels.
    pub view_size: Vec2,
    pub fps_text: String,

    meshes: Meshes,
    tlas: Tlas,
    gpu_scene: GpuScene,
    scene_fits: bool,
    dirty: Dirty,
    redraw: bool,
    ui_dirty: bool,
    save_at: Option<f64>,
    persist: bool,
    day_fraction: f64,
    last_frame: f64,
    /// Whether the previous frame drew, and smoothed intervals between such frames.
    drew_last: bool,
    interval_ms: f64,
    work_ms: f64,
    fps_at: f64,
    first_draw_ms: Option<f64>,
    status: String,
}

impl App {
    pub fn new() -> Result<App, String> {
        let canvas = ui::canvas().ok_or("the page has no #view canvas")?;
        let hooks = Hooks::from_address();
        let saved = if hooks.fresh { None } else { store::load() };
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
            drag: Drag::None,
            play: None,
            play_speed: 1.0,
            shell,
            notice: String::new(),
            heat: HeatRunner::new(),
            gfx,
            lost: false,
            view_size: Vec2::ONE,
            fps_text: String::new(),
            gpu_scene: pack(&blases, &tlas),
            meshes: Meshes { index: HashMap::from([("box".into(), BOX)]), blases },
            tlas,
            scene_fits: true,
            dirty: Dirty { shell: true, objects: true, meshes: true, sun: true },
            redraw: true,
            ui_dirty: true,
            save_at: None,
            persist: !hooks.any,
            day_fraction: 0.0,
            last_frame: now(),
            drew_last: false,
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
        Ok(app)
    }

    /// Call after every edit.
    pub fn changed(&mut self, kind: Change) {
        self.redraw = true;
        if kind == Change::Camera {
            return;
        }
        self.ui_dirty = true;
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
            self.heat.invalidate(now);
        }
        if self.selected.is_some_and(|id| self.scene.object(id).is_none()) {
            self.selected = None;
        }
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
            self.notice = "The room is full: no more objects can be added.".into();
        } else {
            self.selected = Some(id);
        }
    }

    /// Replaces the whole scene.
    pub fn set_scene(&mut self, scene: Scene) {
        self.scene = scene;
        self.selected = None;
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
                let i = self.gfx.add_mesh(mesh)?;
                self.meshes.blases.push(blas);
                self.meshes.index.insert(key.into(), i);
            }
        }
        self.dirty.meshes = true;
        self.dirty.objects = true;
        self.redraw = true;
        self.heat.invalidate(now());
        Ok(())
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
            if let Some(mesh) = builtin_mesh(&key) {
                if let Err(e) = self.register_mesh(&key, &mesh) {
                    self.notice = format!("Could not load {key}: {e}");
                }
            }
        }
    }

    /// Rebuilds whatever is out of date.
    fn update(&mut self) {
        if self.dirty.shell {
            self.shell = build_shell(&self.scene);
            let mesh = &self.shell.mesh;
            self.gfx.replace_mesh(SHELL, mesh);
            self.meshes.blases[SHELL] = Blas::build(&mesh.positions, &mesh.indices);
            self.dirty.meshes = true;
        }
        if self.dirty.objects {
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
        self.changed(Change::Camera);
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

    /// Object seen at a canvas position. Walls hidden by culling are looked through.
    pub fn pick(&self, at: Vec2) -> Option<u32> {
        let (origin, dir) = self.ray(at);
        let mut from = 1e-4;
        for _ in 0..64 {
            let hit = self.tlas.nearest_hit(&self.meshes.blases, origin, dir, from, 1e6, None)?;
            if hit.id != 0 {
                return Some(hit.id);
            }
            if hit.normal.dot(dir) < 0.0 {
                return None;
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
                time.day_of_year = (time.day_of_year - 1 + whole as u32) % 365 + 1;
            }
        }
        self.changed(Change::Sun);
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
                    self.notice = match method {
                        Method::RayTraced => "Ray tracing does not work on this GPU; using the shadow map.",
                        Method::ShadowMap => "The shadow map does not work on this GPU; using ray tracing.",
                    }
                    .into();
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

        if self.scene.settings.show_heatmap {
            let budget = if matches!(self.drag, Drag::None) { 6.0 } else { 2.0 };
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
            self.ui_dirty |= refreshed;
        }

        let drew = self.redraw && self.draw();
        if drew {
            self.redraw = false;
            ui::place_north_label(self.north_label());
            self.measure(dt, now() - begin, time);
        }
        self.drew_last = drew;

        if std::mem::take(&mut self.ui_dirty) {
            ui::refresh(self);
        }
        self.publish_status();
        if self.save_at.is_some_and(|at| begin >= at) {
            self.save_now();
        }
    }

    /// Writes a pending change to the browser storage.
    pub fn save_now(&mut self) {
        if self.save_at.take().is_some() && self.persist && !store::save(&self.scene) {
            self.notice = "The browser refused to save the room.".into();
            self.ui_dirty = true;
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
            self.fps_text = format!(
                "{:.0} fps, {:.1} ms per frame, {:.1} ms CPU",
                1000.0 / self.interval_ms.max(0.1),
                self.interval_ms,
                self.work_ms
            );
            self.ui_dirty = true;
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
        self.add_overlay(&mut overlay, canvas.x / self.view_size.x.max(1.0));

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
                highlight: if selected { Vec4::new(1.0, 0.72, 0.2, 0.22) } else { Vec4::ZERO },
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
            background: Vec3::new(0.20, 0.24, 0.32).lerp(Vec3::new(0.70, 0.81, 0.91), day),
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
        if let Some(object) = self.selected.and_then(|id| self.scene.object(id)) {
            let corners = self.corners(object);
            for a in 0..8usize {
                for bit in [1, 2, 4] {
                    if a & bit == 0 {
                        let color = Vec4::new(1.0, 0.65, 0.05, 1.0);
                        overlay.line(corners[a], corners[a | bit], 2.5 * scale, color, false);
                    }
                }
            }
        }
        if !self.scene.settings.show_sun {
            return;
        }

        let (center, radius) = self.dome();
        let ring = Vec4::new(0.25, 0.31, 0.38, 1.0);
        let red = Vec4::new(0.80, 0.16, 0.12, 1.0);
        let bearing = self.scene.location.bearing_deg;
        let at = |azimuth: u32, r: f32| center + sun_dir_room(bearing, azimuth as f64, 0.0) * radius * r;
        for azimuth in (0..360).step_by(5) {
            overlay.line(at(azimuth, 1.0), at(azimuth + 5, 1.0), 2.0 * scale, ring, false);
            if azimuth % 90 == 0 {
                overlay.line(at(azimuth, 0.95), at(azimuth, 1.05), 3.0 * scale, ring, false);
            } else if azimuth % 30 == 0 {
                overlay.line(at(azimuth, 0.98), at(azimuth, 1.02), 2.0 * scale, ring, false);
            }
        }
        let (north, _) = self.north();
        let side = north.cross(Vec3::Y);
        let foot = center + north * radius * 1.01;
        let wing = side * radius * 0.045;
        overlay.triangle([foot + wing, foot - wing, center + north * radius * 1.12], red);

        let gold = Vec4::new(0.93, 0.58, 0.08, 1.0);
        for run in &self.sun.arc {
            for pair in run.windows(2) {
                overlay.line(center + pair[0] * radius, center + pair[1] * radius, 2.5 * scale, gold, false);
            }
        }
        if let Some(p) = self.sun_marker() {
            let glow = Vec4::new(1.0, 0.80, 0.25, 0.55);
            overlay.disc(p, 26.0 * scale, glow, glow.truncate().extend(0.0));
            overlay.disc(p, 12.0 * scale, Vec4::new(0.95, 0.55, 0.05, 1.0), Vec4::new(0.95, 0.55, 0.05, 1.0));
            overlay.disc(p, 10.0 * scale, Vec4::new(1.0, 0.97, 0.75, 1.0), Vec4::new(1.0, 0.85, 0.30, 1.0));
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
