//! WebGL2 renderer: two lit programs (ray traced and shadow mapped), a depth pass and overlays.

use crate::overlay::{OVERLAY_FLOATS, Overlay};
use glam::{Mat3, Mat4, Vec3, Vec4};
use glow::HasContext;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use sunroom_scene::Mesh;
use sunroom_trace::{GpuScene, TRACE_GLSL};
use wasm_bindgen::JsCast;
use web_sys::{HtmlCanvasElement, WebGl2RenderingContext};

const FRAGMENT_HEAD: &str = "#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
precision highp sampler2DShadow;
uniform vec3 uSunDir;
";
const SHADOW_SIZE: i32 = 4096;

const UNIT_SCENE: u32 = 0;
const UNIT_HEAT: u32 = 1;
const UNIT_SHADOW: u32 = 2;

/// Bytes per vertex: position 3 x f32, normal 4 x i16, colour and tag 4 x u8.
const STRIDE: i32 = 24;

/// Views a float slice as the bytes glow wants.
fn bytes(v: &[f32]) -> &[u8] {
    // SAFETY: every bit pattern is a valid u8, and the length covers the same memory.
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), size_of_val(v)) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Method {
    RayTraced = 0,
    ShadowMap = 1,
}

impl Method {
    pub fn other(self) -> Method {
        match self {
            Method::RayTraced => Method::ShadowMap,
            Method::ShadowMap => Method::RayTraced,
        }
    }
}

pub enum Build {
    Pending,
    Ready { ms: f64 },
    Failed(String),
}

struct Program {
    raw: glow::Program,
    shaders: [glow::Shader; 2],
    started: f64,
    build: Build,
    uniforms: RefCell<HashMap<&'static str, Option<glow::UniformLocation>>>,
}

impl Program {
    /// Hands the sources to the driver; `poll` finds out how it went.
    fn start(gl: &glow::Context, vertex: &str, fragment: &str) -> Result<Program, String> {
        let started = crate::now();
        unsafe {
            let raw = gl.create_program()?;
            let sources = [(glow::VERTEX_SHADER, vertex), (glow::FRAGMENT_SHADER, fragment)];
            let mut shaders = Vec::with_capacity(2);
            for (kind, source) in sources {
                let shader = gl.create_shader(kind)?;
                gl.shader_source(shader, source);
                gl.compile_shader(shader);
                gl.attach_shader(raw, shader);
                shaders.push(shader);
            }
            gl.link_program(raw);
            Ok(Program {
                raw,
                shaders: [shaders[0], shaders[1]],
                started,
                build: Build::Pending,
                uniforms: RefCell::default(),
            })
        }
    }

    /// Blocks until linked. Do not call while a parallel build is still running.
    fn finish(&mut self, gl: &glow::Context) {
        unsafe {
            self.build = if gl.get_program_link_status(self.raw) {
                Build::Ready { ms: crate::now() - self.started }
            } else {
                let mut log = gl.get_program_info_log(self.raw);
                for shader in self.shaders {
                    log.push_str(&gl.get_shader_info_log(shader));
                }
                Build::Failed(log)
            };
            for shader in self.shaders {
                gl.delete_shader(shader);
            }
        }
    }

    fn is_ready(&self) -> bool {
        matches!(self.build, Build::Ready { .. })
    }

    fn at(&self, gl: &glow::Context, name: &'static str) -> Option<glow::UniformLocation> {
        let mut map = self.uniforms.borrow_mut();
        map.entry(name).or_insert_with(|| unsafe { gl.get_uniform_location(self.raw, name) }).clone()
    }

    fn vec3(&self, gl: &glow::Context, name: &'static str, v: Vec3) {
        unsafe { gl.uniform_3_f32(self.at(gl, name).as_ref(), v.x, v.y, v.z) }
    }

    fn vec4(&self, gl: &glow::Context, name: &'static str, v: Vec4) {
        unsafe { gl.uniform_4_f32(self.at(gl, name).as_ref(), v.x, v.y, v.z, v.w) }
    }

    fn mat4(&self, gl: &glow::Context, name: &'static str, m: &Mat4) {
        unsafe { gl.uniform_matrix_4_f32_slice(self.at(gl, name).as_ref(), false, &m.to_cols_array()) }
    }

    fn int(&self, gl: &glow::Context, name: &'static str, v: i32) {
        unsafe { gl.uniform_1_i32(self.at(gl, name).as_ref(), v) }
    }
}

pub struct GpuMesh {
    vao: glow::VertexArray,
    buffer: glow::Buffer,
    count: i32,
}

struct HeatTexture {
    texture: glow::Texture,
    /// Floor area covered: origin xz, 1 / size xz.
    rect: Vec4,
}

/// One placed mesh.
pub struct DrawItem {
    /// Index given by `Gfx::add_mesh`.
    pub mesh: usize,
    pub model: Mat4,
    pub tint: Vec3,
    /// rgb and strength.
    pub highlight: Vec4,
    /// Hide faces that point away from the camera.
    pub cull: bool,
}

/// The colours behind the room, sRGB.
pub struct Backdrop {
    pub sky: Vec3,
    pub horizon: Vec3,
    pub ground: Vec3,
    pub ink: Vec3,
    /// x and z of the middle of the room; y is the radius of the compass ring.
    pub center: Vec3,
}

pub struct Frame<'a> {
    pub method: Method,
    pub view_proj: Mat4,
    pub eye: Vec3,
    pub sun_dir: Vec3,
    /// Black when the sun is down.
    pub sun_color: Vec3,
    pub ambient: f32,
    pub backdrop: Backdrop,
    pub items: &'a [DrawItem],
    /// Room-space box that holds everything casting or receiving shadows.
    pub bounds: (Vec3, Vec3),
    pub show_heat: bool,
    pub overlay: &'a Overlay,
}

pub struct Gfx {
    gl: glow::Context,
    canvas: HtmlCanvasElement,
    pub gpu_name: String,
    pub max_texture: u32,
    parallel: bool,
    lit: [Program; 2],
    depth: Program,
    backdrop: Program,
    /// Without buffers: the backdrop's shader makes its own corners.
    empty: glow::VertexArray,
    overlay: Program,
    overlay_mesh: (glow::VertexArray, glow::Buffer),
    meshes: Vec<GpuMesh>,
    scene_texture: glow::Texture,
    scene_height: u32,
    scene_info: [i32; 4],
    shadow_texture: glow::Texture,
    shadow_target: glow::Framebuffer,
    light: Mat4,
    /// Texel size and depth range in metres.
    light_scale: (f32, f32),
    /// The depth map no longer matches the scene.
    pub shadow_stale: bool,
    heat: Option<HeatTexture>,
    blank: glow::Texture,
}

impl Gfx {
    pub fn new(canvas: HtmlCanvasElement) -> Result<Gfx, String> {
        let options = js_sys::Object::new();
        let set = |key: &str, value: wasm_bindgen::JsValue| {
            let _ = js_sys::Reflect::set(&options, &key.into(), &value);
        };
        set("antialias", true.into());
        set("alpha", false.into());
        set("powerPreference", "high-performance".into());
        let raw: WebGl2RenderingContext = canvas
            .get_context_with_context_options("webgl2", &options)
            .ok()
            .flatten()
            .and_then(|c| c.dyn_into().ok())
            .ok_or("this browser or graphics driver does not offer WebGL2")?;

        const UNMASKED_RENDERER_WEBGL: u32 = 0x9246;
        let unmasked = matches!(raw.get_extension("WEBGL_debug_renderer_info"), Ok(Some(_)));
        let name = raw.get_parameter(if unmasked { UNMASKED_RENDERER_WEBGL } else { glow::RENDERER });
        let gpu_name = name.ok().and_then(|v| v.as_string()).unwrap_or_else(|| "unknown GPU".into());

        let gl = glow::Context::from_webgl2_context(raw);
        let parallel = gl.supported_extensions().contains("KHR_parallel_shader_compile");
        let vertex = include_str!("shaders/lit.vert");
        let body = include_str!("shaders/lit.frag");
        let traced = [FRAGMENT_HEAD, TRACE_GLSL, include_str!("shaders/shadow_rt.glsl"), body].concat();
        let mapped = [FRAGMENT_HEAD, include_str!("shaders/shadow_sm.glsl"), body].concat();
        let mut depth =
            Program::start(&gl, include_str!("shaders/depth.vert"), include_str!("shaders/depth.frag"))?;
        let mut overlay =
            Program::start(&gl, include_str!("shaders/overlay.vert"), include_str!("shaders/overlay.frag"))?;
        let lit = [Program::start(&gl, vertex, &traced)?, Program::start(&gl, vertex, &mapped)?];
        let mut backdrop =
            Program::start(&gl, include_str!("shaders/backdrop.vert"), include_str!("shaders/backdrop.frag"))?;
        for p in [&mut depth, &mut overlay, &mut backdrop] {
            p.finish(&gl);
            if let Build::Failed(log) = &p.build {
                return Err(format!("a basic shader failed to compile: {log}"));
            }
        }

        unsafe {
            let max_texture = gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE).max(0) as u32;
            let scene_texture = new_texture(&gl, glow::NEAREST)?;
            let blank = new_texture(&gl, glow::NEAREST)?;
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                1,
                1,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&[0; 4])),
            );

            let shadow_texture = new_texture(&gl, glow::LINEAR)?;
            gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::DEPTH_COMPONENT24, SHADOW_SIZE, SHADOW_SIZE);
            let compare = glow::COMPARE_REF_TO_TEXTURE as i32;
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_COMPARE_MODE, compare);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_COMPARE_FUNC, glow::LEQUAL as i32);
            let shadow_target = gl.create_framebuffer()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(shadow_target));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::DEPTH_ATTACHMENT,
                glow::TEXTURE_2D,
                Some(shadow_texture),
                0,
            );
            gl.draw_buffers(&[glow::NONE]);
            gl.read_buffer(glow::NONE);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);

            let overlay_mesh = (gl.create_vertex_array()?, gl.create_buffer()?);
            gl.bind_vertex_array(Some(overlay_mesh.0));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(overlay_mesh.1));
            let stride = (OVERLAY_FLOATS * 4) as i32;
            for (index, offset) in [(0, 0), (1, 16)] {
                gl.enable_vertex_attrib_array(index);
                gl.vertex_attrib_pointer_f32(index, 4, glow::FLOAT, false, stride, offset);
            }
            gl.bind_vertex_array(None);

            Ok(Gfx {
                canvas,
                gpu_name,
                max_texture,
                parallel,
                lit,
                depth,
                backdrop,
                empty: gl.create_vertex_array()?,
                overlay,
                overlay_mesh,
                meshes: Vec::new(),
                scene_texture,
                scene_height: 0,
                scene_info: [-1, 0, 0, 0],
                shadow_texture,
                shadow_target,
                light: Mat4::IDENTITY,
                light_scale: (1.0, 1.0),
                shadow_stale: true,
                heat: None,
                blank,
                gl,
            })
        }
    }

    /// Checks on programs still compiling. Returns those that finished just now.
    pub fn poll_programs(&mut self) -> Vec<Method> {
        let mut finished = Vec::new();
        for method in [Method::ShadowMap, Method::RayTraced] {
            let p = &mut self.lit[method as usize];
            if !matches!(p.build, Build::Pending) {
                continue;
            }
            if self.parallel && !unsafe { self.gl.get_program_completion_status(p.raw) } {
                continue;
            }
            p.finish(&self.gl);
            finished.push(method);
        }
        finished
    }

    pub fn build(&self, method: Method) -> &Build {
        &self.lit[method as usize].build
    }

    /// Matches the drawing buffer to the element. Returns true when the size changed.
    pub fn resize(&mut self, width: u32, height: u32) -> bool {
        if (self.canvas.width(), self.canvas.height()) == (width, height) {
            return false;
        }
        self.canvas.set_width(width);
        self.canvas.set_height(height);
        true
    }

    /// Drawing buffer size in pixels.
    pub fn canvas_size(&self) -> glam::Vec2 {
        glam::Vec2::new(self.canvas.width() as f32, self.canvas.height() as f32)
    }

    /// Uploads a mesh; the result is its index for `DrawItem::mesh`.
    pub fn add_mesh(&mut self, mesh: &Mesh) -> Result<usize, String> {
        let gpu = unsafe {
            let gl = &self.gl;
            let (vao, buffer) = (gl.create_vertex_array()?, gl.create_buffer()?);
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            let attributes = [
                (0, 3, glow::FLOAT, false, 0),
                (1, 4, glow::SHORT, true, 12),
                (2, 4, glow::UNSIGNED_BYTE, true, 20),
            ];
            for (index, size, kind, normalized, offset) in attributes {
                gl.enable_vertex_attrib_array(index);
                gl.vertex_attrib_pointer_f32(index, size, kind, normalized, STRIDE, offset);
            }
            gl.bind_vertex_array(None);
            GpuMesh { vao, buffer, count: 0 }
        };
        self.meshes.push(gpu);
        let index = self.meshes.len() - 1;
        self.replace_mesh(index, mesh);
        Ok(index)
    }

    pub fn replace_mesh(&mut self, index: usize, mesh: &Mesh) {
        let mut data: Vec<u8> = Vec::with_capacity(mesh.indices.len() * STRIDE as usize);
        let mut count = 0;
        for (i, tri) in mesh.indices.chunks_exact(3).enumerate() {
            let get = |k: usize| mesh.positions.get(tri[k] as usize).copied();
            let (Some(a), Some(b), Some(c)) = (get(0), get(1), get(2)) else { continue };
            let n = (b - a).cross(c - a).normalize_or_zero();
            if n == Vec3::ZERO {
                continue;
            }
            let color = mesh.tri_colors.get(i).copied().unwrap_or([1.0; 3]);
            let tag = mesh.tri_tags.get(i).copied().unwrap_or(sunroom_scene::TAG_OBJECT);
            for p in [a, b, c] {
                data.extend(p.to_array().into_iter().flat_map(f32::to_le_bytes));
                for v in [n.x, n.y, n.z, 0.0] {
                    data.extend(((v * 32767.0).round() as i16).to_le_bytes());
                }
                data.extend(color.map(|v| (v * 255.0).round() as u8));
                data.push(tag);
            }
            count += 3;
        }
        let gpu = &mut self.meshes[index];
        gpu.count = count;
        unsafe {
            self.gl.bind_buffer(glow::ARRAY_BUFFER, Some(gpu.buffer));
            self.gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &data, glow::STATIC_DRAW);
        }
        self.shadow_stale = true;
    }

    /// Uploads the packed scene, or only `rows` of it. Returns false when it cannot fit.
    pub fn upload_scene(&mut self, scene: &GpuScene, rows: Option<Range<u32>>) -> bool {
        self.scene_info = scene.info();
        if scene.height > self.max_texture {
            self.scene_info[0] = -1;
            return false;
        }
        let gl = &self.gl;
        let width = scene.width as i32;
        unsafe {
            gl.active_texture(glow::TEXTURE0 + UNIT_SCENE);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.scene_texture));
            match rows {
                Some(rows) if scene.height == self.scene_height => {
                    let row = scene.width as usize * 4;
                    let part = &scene.texels[rows.start as usize * row..rows.end as usize * row];
                    gl.tex_sub_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        0,
                        rows.start as i32,
                        width,
                        rows.len() as i32,
                        glow::RGBA,
                        glow::FLOAT,
                        glow::PixelUnpackData::Slice(Some(bytes(part))),
                    );
                }
                _ => {
                    self.scene_height = scene.height;
                    gl.tex_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        glow::RGBA32F as i32,
                        width,
                        scene.height as i32,
                        0,
                        glow::RGBA,
                        glow::FLOAT,
                        glow::PixelUnpackData::Slice(Some(bytes(&scene.texels))),
                    );
                }
            }
        }
        true
    }

    /// Replaces the heat map: premultiplied RGBA8 cells, rows along +z.
    pub fn set_heat(&mut self, rgba: &[u8], dims: (u32, u32), origin: [f32; 2], cell: f32) -> Result<(), String> {
        let gl = &self.gl;
        unsafe {
            gl.active_texture(glow::TEXTURE0 + UNIT_HEAT);
            let texture = match &self.heat {
                Some(h) => h.texture,
                None => new_texture(gl, glow::LINEAR)?,
            };
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                dims.0 as i32,
                dims.1 as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(rgba)),
            );
            let size = (dims.0 as f32 * cell, dims.1 as f32 * cell);
            let rect = Vec4::new(origin[0], origin[1], 1.0 / size.0, 1.0 / size.1);
            self.heat = Some(HeatTexture { texture, rect });
        }
        Ok(())
    }

    /// Fits an orthographic light camera around the box and draws the depth map.
    fn draw_shadow_map(&mut self, frame: &Frame) {
        let toward = frame.sun_dir;
        let helper = if toward.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
        let right = helper.cross(toward).normalize();
        let up = toward.cross(right);
        let (lo, hi) = frame.bounds;
        let (mut min, mut max) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for k in 0..8 {
            let pick = |bit: i32, axis: usize| if k & bit == 0 { lo[axis] } else { hi[axis] };
            let corner = Vec3::new(pick(1, 0), pick(2, 1), pick(4, 2));
            let p = Vec3::new(right.dot(corner), up.dot(corner), toward.dot(corner));
            min = min.min(p);
            max = max.max(p);
        }
        min -= 0.05;
        max += 0.05;
        let (half, mid) = ((max - min) / 2.0, (max + min) / 2.0);
        // Clip z runs from -1 at the sun's side to 1 at the far side.
        let row = |axis: Vec3, scale: f32, offset: f32| (axis * scale).extend(offset);
        let rows = Mat4::from_cols(
            row(right, 1.0 / half.x, -mid.x / half.x),
            row(up, 1.0 / half.y, -mid.y / half.y),
            row(toward, -1.0 / half.z, mid.z / half.z),
            Vec4::W,
        );
        self.light = rows.transpose();
        self.light_scale = (2.0 * half.x.max(half.y) / SHADOW_SIZE as f32, 2.0 * half.z);

        let gl = &self.gl;
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.shadow_target));
            gl.viewport(0, 0, SHADOW_SIZE, SHADOW_SIZE);
            gl.enable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.disable(glow::BLEND);
            gl.clear(glow::DEPTH_BUFFER_BIT);
            gl.use_program(Some(self.depth.raw));
            self.depth.mat4(gl, "uViewProj", &self.light);
            self.depth.vec3(gl, "uSunDir", toward);
            let push = self.depth.at(gl, "uPush");
            let (texel, range) = self.light_scale;
            for item in frame.items {
                // Only the room shell is drawn culled.
                let texels = if item.cull { 16.0 } else { 0.0 };
                gl.uniform_1_f32(push.as_ref(), texels * texel * 2.0 / range);
                self.depth.mat4(gl, "uModel", &item.model);
                self.draw_mesh(item.mesh);
            }
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
        self.shadow_stale = false;
    }

    fn draw_mesh(&self, index: usize) {
        let mesh = &self.meshes[index];
        unsafe {
            self.gl.bind_vertex_array(Some(mesh.vao));
            self.gl.draw_arrays(glow::TRIANGLES, 0, mesh.count);
        }
    }

    /// Draws a frame. Returns false when the wanted program is not usable yet.
    pub fn draw(&mut self, frame: &Frame) -> bool {
        if !self.lit[frame.method as usize].is_ready() {
            return false;
        }
        let sun_up = frame.sun_color.x > 0.0;
        if frame.method == Method::ShadowMap && sun_up && self.shadow_stale {
            self.draw_shadow_map(frame);
        }
        let gl = &self.gl;
        let p = &self.lit[frame.method as usize];
        unsafe {
            gl.viewport(0, 0, self.canvas.width() as i32, self.canvas.height() as i32);
            gl.clear(glow::DEPTH_BUFFER_BIT);
            gl.disable(glow::BLEND);
            gl.disable(glow::CULL_FACE);
            gl.disable(glow::DEPTH_TEST);
            let b = &frame.backdrop;
            gl.use_program(Some(self.backdrop.raw));
            self.backdrop.mat4(gl, "uUnproject", &frame.view_proj.inverse());
            for (name, v) in [
                ("uEye", frame.eye),
                ("uSky", b.sky),
                ("uHorizon", b.horizon),
                ("uGround", b.ground),
                ("uInk", b.ink),
                ("uCenter", b.center),
            ] {
                self.backdrop.vec3(gl, name, v);
            }
            gl.bind_vertex_array(Some(self.empty));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.enable(glow::DEPTH_TEST);

            gl.use_program(Some(p.raw));
            let heat = self.heat.as_ref().filter(|_| frame.show_heat);
            gl.active_texture(glow::TEXTURE0 + UNIT_HEAT);
            gl.bind_texture(glow::TEXTURE_2D, Some(heat.map_or(self.blank, |h| h.texture)));
            p.int(gl, "uHeat", UNIT_HEAT as i32);
            p.int(gl, "uHeatOn", heat.is_some() as i32);
            p.vec4(gl, "uHeatRect", heat.map_or(Vec4::ZERO, |h| h.rect));
            match frame.method {
                Method::RayTraced => {
                    gl.active_texture(glow::TEXTURE0 + UNIT_SCENE);
                    gl.bind_texture(glow::TEXTURE_2D, Some(self.scene_texture));
                    p.int(gl, "uScene", UNIT_SCENE as i32);
                    let [x, y, z, w] = self.scene_info;
                    gl.uniform_4_i32(p.at(gl, "uSceneInfo").as_ref(), x, y, z, w);
                }
                Method::ShadowMap => {
                    gl.active_texture(glow::TEXTURE0 + UNIT_SHADOW);
                    gl.bind_texture(glow::TEXTURE_2D, Some(self.shadow_texture));
                    p.int(gl, "uShadow", UNIT_SHADOW as i32);
                    p.mat4(gl, "uLightViewProj", &self.light);
                    let (texel, range) = self.light_scale;
                    p.vec3(gl, "uShadowTexel", Vec3::new(1.0 / SHADOW_SIZE as f32, texel, range));
                }
            }
            p.mat4(gl, "uViewProj", &frame.view_proj);
            p.vec3(gl, "uEye", frame.eye);
            p.vec3(gl, "uSunDir", frame.sun_dir);
            p.vec3(gl, "uSunColor", frame.sun_color);
            gl.uniform_1_f32(p.at(gl, "uAmbient").as_ref(), frame.ambient);
            for item in frame.items {
                if item.cull {
                    gl.enable(glow::CULL_FACE);
                } else {
                    gl.disable(glow::CULL_FACE);
                }
                p.mat4(gl, "uModel", &item.model);
                let normal = Mat3::from_mat4(item.model).inverse().transpose();
                let at = p.at(gl, "uNormalMat");
                gl.uniform_matrix_3_f32_slice(at.as_ref(), false, &normal.to_cols_array());
                p.vec3(gl, "uTint", item.tint);
                p.vec4(gl, "uHighlight", item.highlight);
                self.draw_mesh(item.mesh);
            }

            gl.disable(glow::CULL_FACE);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            gl.use_program(Some(self.overlay.raw));
            gl.bind_vertex_array(Some(self.overlay_mesh.0));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.overlay_mesh.1));
            for (data, tested) in [(&frame.overlay.tested, true), (&frame.overlay.on_top, false)] {
                if data.is_empty() {
                    continue;
                }
                if !tested {
                    gl.disable(glow::DEPTH_TEST);
                }
                gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(data), glow::STREAM_DRAW);
                gl.draw_arrays(glow::TRIANGLES, 0, (data.len() / OVERLAY_FLOATS) as i32);
            }
            gl.bind_vertex_array(None);
        }
        true
    }

    /// Waits for the GPU, so that a caller can time a frame. Slow; for measurements only.
    pub fn wait(&self) {
        let mut pixel = [0u8; 4];
        let target = glow::PixelPackData::Slice(Some(&mut pixel));
        unsafe { self.gl.read_pixels(0, 0, 1, 1, glow::RGBA, glow::UNSIGNED_BYTE, target) }
    }
}

/// Creates and binds a texture, clamped, without mipmaps.
fn new_texture(gl: &glow::Context, filter: u32) -> Result<glow::Texture, String> {
    unsafe {
        let texture = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        let clamp = glow::CLAMP_TO_EDGE;
        for (name, value) in [
            (glow::TEXTURE_MIN_FILTER, filter),
            (glow::TEXTURE_MAG_FILTER, filter),
            (glow::TEXTURE_WRAP_S, clamp),
            (glow::TEXTURE_WRAP_T, clamp),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
        }
        Ok(texture)
    }
}
