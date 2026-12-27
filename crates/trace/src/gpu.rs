//! The BVH packed into one RGBA32F texture, and the shader code that walks it.
//!
//! The texture is `SCENE_WIDTH` texels wide; texel `i` is at `(i % SCENE_WIDTH, i / SCENE_WIDTH)`.
//! Every integer below is stored as a float.
//!
//! | region        | first texel      | texels per item | contents                                  |
//! |---------------|------------------|-----------------|-------------------------------------------|
//! | BLAS nodes    | 0                | 2               | all meshes, one after the other           |
//! | triangles     | `tri_base`       | 3               | all meshes, one after the other           |
//! | (padding)     |                  |                 | up to the start of row `dynamic_row`      |
//! | TLAS nodes    | `tlas_root * 2`  | 2               | `tlas_count` nodes                        |
//! | instances     | `inst_base`      | 4               | one per TLAS leaf                         |
//! | (padding)     |                  |                 | up to a whole number of rows              |
//!
//! | item     | texel | xyz                          | w                                        |
//! |----------|-------|------------------------------|------------------------------------------|
//! | node     | 0     | box minimum                  | miss link: node index, -1 = finished     |
//! |          | 1     | box maximum                  | code, see below                          |
//! | triangle | 0     | corner v0                    | 0                                        |
//! |          | 1     | edge v1 - v0                 | 0                                        |
//! |          | 2     | edge v2 - v0                 | 0                                        |
//! | instance | 0..2  | rows of the world-to-local matrix (xyz linear part, w translation)      ||
//! |          | 3     | x = root node of its BLAS, yzw = 0                                      ||
//!
//! Node indices are global: node `n` starts at texel `2 * n`, for BLAS and TLAS nodes alike.
//! Triangle indices are global too: triangle `k` starts at texel `tri_base + 3 * k`.
//! Node code: `-1` interior (first child is the next node), `>= 0` triangle leaf
//! (`first * 8 + count`, count 1 to 4), `<= -2` TLAS leaf (instance `-2 - code`).
//!
//! Limits: leaf codes must stay below 2^24, so at most 2 million triangles in total. 300,000
//! triangles need roughly 700 rows; the 2048 rows every WebGL2 device offers hold about 900,000.
//!
//! Everything that changes when an object moves sits in the rows from `dynamic_row` on; see
//! [`GpuScene::update_tlas`].

use crate::bvh::{Blas, EDGE_EPS, INTERIOR, Node, SLAB_SLACK, Tlas, Tri, safe_inverse};
use glam::{Vec3, Vec4, Vec4Swizzles};
use std::ops::Range;

/// Texture width in texels. The GLSL has it built in as a mask and a shift.
pub const SCENE_WIDTH: u32 = 2048;
/// Smallest hit distance that counts; callers offset the origin along the surface normal.
pub const T_MIN: f32 = 1e-4;

macro_rules! max_steps {
    () => {
        2048
    };
}
/// Most nodes one ray may visit. A ray that runs out counts as not blocked.
pub const MAX_STEPS: i32 = max_steps!();

/// Packed scene. Upload `texels` as RGBA32F with NEAREST filtering and no mipmaps, and set
/// `uSceneInfo` to [`GpuScene::info`].
pub struct GpuScene {
    /// Row-major, `width * height * 4` floats.
    pub texels: Vec<f32>,
    pub width: u32,
    pub height: u32,
    /// Node index of the TLAS root, -1 when nothing is placed.
    pub tlas_root: i32,
    /// Number of TLAS nodes.
    pub tlas_count: i32,
    /// First texel of the instance records.
    pub inst_base: i32,
    /// First texel of the triangles.
    pub tri_base: i32,
    /// First row holding TLAS and instance data; rows above it depend on the meshes only.
    pub dynamic_row: u32,
    /// Root node of each BLAS.
    blas_roots: Vec<i32>,
}

impl GpuScene {
    /// Value of the `uSceneInfo` uniform: TLAS root, instance base, triangle base, TLAS count.
    pub fn info(&self) -> [i32; 4] {
        [self.tlas_root, self.inst_base, self.tri_base, self.tlas_count]
    }

    /// Replaces the TLAS and instances after objects moved; the meshes must be those given to
    /// `pack`. Returns the rows to upload again, or `None` when `height` changed and the whole
    /// texture must be reallocated. Set `uSceneInfo` again in both cases.
    pub fn update_tlas(&mut self, tlas: &Tlas) -> Option<Range<u32>> {
        let start = (self.dynamic_row * self.width) as usize;
        let row = self.width as usize;
        let used = tlas.nodes.len() * 2 + tlas.placed.len() * 4;
        // At least two rows (512 instances) so that adding objects rarely reallocates.
        let rows = used.div_ceil(row).max(2) as u32;
        let height = self.height.max(self.dynamic_row + rows);
        let grown = height != self.height;
        self.height = height;
        self.texels.resize(height as usize * row * 4, 0.0);

        let root = (start / 2) as i32;
        self.tlas_root = if tlas.nodes.is_empty() { -1 } else { root };
        self.tlas_count = tlas.nodes.len() as i32;
        self.inst_base = (start + tlas.nodes.len() * 2) as i32;
        let mut at = start * 4;
        for n in &tlas.nodes {
            put_node(&mut self.texels, &mut at, n, root, 0);
        }
        for p in &tlas.placed {
            let m = p.world_to_local;
            for r in 0..3 {
                let v = m.matrix3.row(r);
                put(&mut self.texels, &mut at, Vec3::from(v), m.translation[r]);
            }
            let blas_root = self.blas_roots[p.blas as usize] as f32;
            put(&mut self.texels, &mut at, Vec3::new(blas_root, 0.0, 0.0), 0.0);
        }
        (!grown).then(|| self.dynamic_row..self.dynamic_row + rows)
    }
}

fn put(texels: &mut [f32], at: &mut usize, xyz: Vec3, w: f32) {
    texels[*at..*at + 4].copy_from_slice(&[xyz.x, xyz.y, xyz.z, w]);
    *at += 4;
}

/// Writes a node with its miss link moved by `node_base` and its triangles by `tri_first`.
fn put_node(texels: &mut [f32], at: &mut usize, n: &Node, node_base: i32, tri_first: i32) {
    let miss = if n.miss < 0 { -1 } else { n.miss + node_base };
    let code = if n.code >= 0 { n.code + tri_first * 8 } else { n.code };
    put(texels, at, n.min, miss as f32);
    put(texels, at, n.max, code as f32);
}

/// Packs all meshes, whether placed or not, and the TLAS.
pub fn pack(blases: &[Blas], tlas: &Tlas) -> GpuScene {
    let node_count: usize = blases.iter().map(|b| b.nodes.len()).sum();
    let tri_count: usize = blases.iter().map(|b| b.tris.len()).sum();
    let tri_base = node_count * 2;
    let width = SCENE_WIDTH as usize;
    let dynamic_row = (tri_base + tri_count * 3).div_ceil(width);
    let mut texels = vec![0.0; dynamic_row * width * 4];
    let mut blas_roots = Vec::with_capacity(blases.len());
    let (mut node_at, mut tri_at) = (0, tri_base * 4);
    let (mut root, mut first) = (0i32, 0i32);
    for b in blases {
        blas_roots.push(if b.nodes.is_empty() { -1 } else { root });
        for n in &b.nodes {
            put_node(&mut texels, &mut node_at, n, root, first);
        }
        for t in &b.tris {
            put(&mut texels, &mut tri_at, t.v0, 0.0);
            put(&mut texels, &mut tri_at, t.e1, 0.0);
            put(&mut texels, &mut tri_at, t.e2, 0.0);
        }
        root += b.nodes.len() as i32;
        first += b.tris.len() as i32;
    }
    let mut scene = GpuScene {
        texels,
        width: SCENE_WIDTH,
        height: dynamic_row as u32,
        tlas_root: -1,
        tlas_count: 0,
        inst_base: 0,
        tri_base: tri_base as i32,
        dynamic_row: dynamic_row as u32,
        blas_roots,
    };
    scene.update_tlas(tlas);
    scene
}

/// GLSL ES 3.00 source (no `#version`, no `precision` line) with the uniforms `uScene` and
/// `uSceneInfo` and the function `bool sceneOccluded(vec3 ro, vec3 rd, float tMax)`.
/// Other names it defines start with `trace` or `TRACE_`.
pub const TRACE_GLSL: &str = concat!(
    r#"
uniform highp sampler2D uScene;
// x: TLAS root node (-1 = empty), y: first instance texel, z: first triangle texel, w: TLAS node count
uniform highp ivec4 uSceneInfo;

const highp int TRACE_MAX_STEPS = "#,
    max_steps!(),
    r#";
const highp float TRACE_T_MIN = 1.0e-4;

highp vec4 traceFetch(highp int i) {
    return texelFetch(uScene, ivec2(i & 2047, i >> 11), 0);
}

highp float traceSafe(highp float c) {
    return abs(c) < 1.0e-20 ? 1.0e-20 : c;
}

highp vec3 traceInverse(highp vec3 d) {
    return vec3(1.0 / traceSafe(d.x), 1.0 / traceSafe(d.y), 1.0 / traceSafe(d.z));
}

bool traceTriangle(highp int texel, highp vec3 o, highp vec3 d, highp float tMax) {
    highp vec3 v0 = traceFetch(texel).xyz;
    highp vec3 e1 = traceFetch(texel + 1).xyz;
    highp vec3 e2 = traceFetch(texel + 2).xyz;
    highp vec3 p = cross(d, e2);
    highp float det = dot(e1, p);
    if (abs(det) < 1.0e-30) {
        return false;
    }
    highp float f = 1.0 / det;
    highp vec3 s = o - v0;
    highp float u = dot(s, p) * f;
    highp vec3 q = cross(s, e1);
    highp float v = dot(d, q) * f;
    highp float t = dot(e2, q) * f;
    return u >= -1.0e-6 && v >= -1.0e-6 && u + v <= 1.000001 && t > TRACE_T_MIN && t < tMax;
}

// True when anything lies on the ray between TRACE_T_MIN and tMax. rd need not be normalised.
bool sceneOccluded(highp vec3 ro, highp vec3 rd, highp float tMax) {
    highp vec3 worldInv = traceInverse(rd);
    highp vec3 o = ro;
    highp vec3 d = rd;
    highp vec3 inv = worldInv;
    highp int node = uSceneInfo.x;
    highp int resume = -1; // TLAS node to continue with after the current BLAS
    bool hit = false;
    for (highp int iter = 0; iter < TRACE_MAX_STEPS; iter++) {
        if (node < 0) {
            if (resume < 0) {
                break;
            }
            node = resume;
            resume = -1;
            o = ro;
            d = rd;
            inv = worldInv;
        }
        highp vec4 a = traceFetch(node * 2);
        highp vec4 b = traceFetch(node * 2 + 1);
        highp vec3 t0 = (a.xyz - o) * inv;
        highp vec3 t1 = (b.xyz - o) * inv;
        highp vec3 lo = min(t0, t1);
        highp vec3 hi = max(t0, t1);
        highp float tNear = max(max(lo.x, lo.y), max(lo.z, TRACE_T_MIN));
        highp float tFar = min(min(hi.x, hi.y), min(hi.z, tMax));
        highp int miss = int(a.w);
        highp int code = int(b.w);
        if (tNear > tFar * 1.000002) {
            node = miss;
        } else if (code == -1) {
            node = node + 1;
        } else if (code >= 0) {
            highp int first = uSceneInfo.z + (code >> 3) * 3;
            highp int count = code & 7;
            for (int k = 0; k < 4; k++) {
                if (!hit && k < count) {
                    hit = traceTriangle(first + k * 3, o, d, tMax);
                }
            }
            if (hit) {
                break;
            }
            node = miss;
        } else {
            highp int texel = uSceneInfo.y + (-2 - code) * 4;
            highp vec4 r0 = traceFetch(texel);
            highp vec4 r1 = traceFetch(texel + 1);
            highp vec4 r2 = traceFetch(texel + 2);
            resume = miss;
            node = int(traceFetch(texel + 3).x);
            o = vec3(dot(r0.xyz, ro) + r0.w, dot(r1.xyz, ro) + r1.w, dot(r2.xyz, ro) + r2.w);
            d = vec3(dot(r0.xyz, rd), dot(r1.xyz, rd), dot(r2.xyz, rd));
            inv = traceInverse(d);
        }
    }
    return hit;
}
"#
);

/// CPU mirror of the GLSL: walks only the packed texels, statement for statement.
pub fn occluded_packed(scene: &GpuScene, ro: Vec3, rd: Vec3, t_max: f32) -> bool {
    walk(scene, ro, rd, t_max).0
}

/// `occluded_packed` plus the number of loop iterations used.
pub(crate) fn walk(scene: &GpuScene, ro: Vec3, rd: Vec3, t_max: f32) -> (bool, i32) {
    let info = scene.info();
    let fetch = |i: i32| Vec4::from_slice(&scene.texels[i as usize * 4..]);
    let triangle = |texel: i32, o: Vec3, d: Vec3| {
        let tri = Tri { v0: fetch(texel).xyz(), e1: fetch(texel + 1).xyz(), e2: fetch(texel + 2).xyz() };
        let p = d.cross(tri.e2);
        let det = tri.e1.dot(p);
        if det.abs() < 1e-30 {
            return false;
        }
        let f = 1.0 / det;
        let s = o - tri.v0;
        let u = s.dot(p) * f;
        let q = s.cross(tri.e1);
        let v = d.dot(q) * f;
        let t = tri.e2.dot(q) * f;
        u >= -EDGE_EPS && v >= -EDGE_EPS && u + v <= 1.0 + EDGE_EPS && t > T_MIN && t < t_max
    };
    let world_inv = safe_inverse(rd);
    let (mut o, mut d, mut inv) = (ro, rd, world_inv);
    let mut node = info[0];
    let mut resume = -1;
    let mut hit = false;
    let mut iter = 0;
    while iter < MAX_STEPS {
        if node < 0 {
            if resume < 0 {
                break;
            }
            node = resume;
            resume = -1;
            o = ro;
            d = rd;
            inv = world_inv;
        }
        let a = fetch(node * 2);
        let b = fetch(node * 2 + 1);
        let t0 = (a.xyz() - o) * inv;
        let t1 = (b.xyz() - o) * inv;
        let lo = t0.min(t1);
        let hi = t0.max(t1);
        let near = lo.x.max(lo.y).max(lo.z.max(T_MIN));
        let far = hi.x.min(hi.y).min(hi.z.min(t_max));
        let miss = a.w as i32;
        let code = b.w as i32;
        if near > far * SLAB_SLACK {
            node = miss;
        } else if code == INTERIOR {
            node += 1;
        } else if code >= 0 {
            let first = info[2] + (code >> 3) * 3;
            let count = code & 7;
            for k in 0..4 {
                if !hit && k < count {
                    hit = triangle(first + k * 3, o, d);
                }
            }
            if hit {
                break;
            }
            node = miss;
        } else {
            let texel = info[1] + (-2 - code) * 4;
            let (r0, r1, r2) = (fetch(texel), fetch(texel + 1), fetch(texel + 2));
            resume = miss;
            node = fetch(texel + 3).x as i32;
            o = Vec3::new(r0.xyz().dot(ro) + r0.w, r1.xyz().dot(ro) + r1.w, r2.xyz().dot(ro) + r2.w);
            d = Vec3::new(r0.xyz().dot(rd), r1.xyz().dot(rd), r2.xyz().dot(rd));
            inv = safe_inverse(d);
        }
        iter += 1;
    }
    (hit, iter)
}
