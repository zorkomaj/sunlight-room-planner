//! Two-level BVH. Nodes are in depth-first order (the first child of an interior node is the next
//! node) and carry a miss link, so traversal needs no stack.

use glam::{Affine3A, Vec3};

/// Miss link meaning "traversal finished".
pub(crate) const END: i32 = -1;
/// `Node::code` of an interior node.
pub(crate) const INTERIOR: i32 = -1;
/// Largest number of triangles in a leaf.
const MAX_LEAF: usize = 4;
const BINS: usize = 16;
/// Slack on the exit distance of the slab test, against rounding.
pub(crate) const SLAB_SLACK: f32 = 1.000002;
/// Barycentric slack, so rays cannot slip through the shared edge of two triangles.
pub(crate) const EDGE_EPS: f32 = 1e-6;

/// `code`: `INTERIOR`; `first * 8 + count` for a triangle leaf; `-2 - instance` for a TLAS leaf.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Node {
    pub min: Vec3,
    pub miss: i32,
    pub max: Vec3,
    pub code: i32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Tri {
    pub v0: Vec3,
    pub e1: Vec3,
    pub e2: Vec3,
}

#[derive(Clone, Copy)]
struct Aabb {
    min: Vec3,
    max: Vec3,
}

impl Aabb {
    const EMPTY: Aabb = Aabb { min: Vec3::INFINITY, max: Vec3::NEG_INFINITY };

    fn union(self, o: Aabb) -> Aabb {
        Aabb { min: self.min.min(o.min), max: self.max.max(o.max) }
    }

    fn add(self, p: Vec3) -> Aabb {
        Aabb { min: self.min.min(p), max: self.max.max(p) }
    }

    fn half_area(&self) -> f32 {
        let d = self.max - self.min;
        if d.x < 0.0 { 0.0 } else { d.x * d.y + d.y * d.z + d.z * d.x }
    }

    /// Grown a little so that rounding in the slab test never loses a triangle.
    fn padded(self, pad: f32) -> Aabb {
        Aabb { min: self.min - pad, max: self.max + pad }
    }

    fn max_abs(&self) -> f32 {
        self.min.abs().max(self.max.abs()).max_element()
    }
}

/// Inverse direction with zero components replaced by a tiny number: always finite, so the slab
/// test never sees `0 * infinity`.
#[inline(always)]
pub(crate) fn safe_inverse(d: Vec3) -> Vec3 {
    let f = |c: f32| 1.0 / if c.abs() < 1e-20 { 1e-20 } else { c };
    Vec3::new(f(d.x), f(d.y), f(d.z))
}

#[inline(always)]
pub(crate) fn hit_box(min: Vec3, max: Vec3, ro: Vec3, inv: Vec3, t_min: f32, t_max: f32) -> bool {
    // Plain comparisons compile to single instructions; `f32::min` also handles NaN, which
    // cannot occur here.
    let less = |a: f32, b: f32| if a < b { a } else { b };
    let more = |a: f32, b: f32| if a > b { a } else { b };
    let (x0, x1) = ((min.x - ro.x) * inv.x, (max.x - ro.x) * inv.x);
    let (y0, y1) = ((min.y - ro.y) * inv.y, (max.y - ro.y) * inv.y);
    let (z0, z1) = ((min.z - ro.z) * inv.z, (max.z - ro.z) * inv.z);
    let near = more(more(less(x0, x1), less(y0, y1)), more(less(z0, z1), t_min));
    let far = less(less(more(x0, x1), more(y0, y1)), less(more(z0, z1), t_max));
    near <= far * SLAB_SLACK
}

/// Double-sided Moller-Trumbore. Returns t when it lies strictly between `t_min` and `t_max`.
#[inline(always)]
pub(crate) fn hit_tri(tri: &Tri, ro: Vec3, rd: Vec3, t_min: f32, t_max: f32) -> Option<f32> {
    let p = rd.cross(tri.e2);
    let det = tri.e1.dot(p);
    if det.abs() < 1e-30 {
        return None;
    }
    let f = 1.0 / det;
    let s = ro - tri.v0;
    let u = s.dot(p) * f;
    let q = s.cross(tri.e1);
    let v = rd.dot(q) * f;
    let t = tri.e2.dot(q) * f;
    let inside = u >= -EDGE_EPS && v >= -EDGE_EPS && u + v <= 1.0 + EDGE_EPS;
    (inside && t > t_min && t < t_max).then_some(t)
}

/// Binned SAH build over boxes. Returns depth-first nodes and the order of the primitives; leaf
/// codes refer to positions in that order. Iterative, so deep trees cannot overflow the stack.
fn build_tree(boxes: &[Aabb], max_leaf: usize) -> (Vec<Node>, Vec<u32>) {
    struct Job {
        start: usize,
        end: usize,
        /// Set for the second child: the parent that needs to learn this node's index.
        second_of: Option<usize>,
    }
    let mut order: Vec<u32> = (0..boxes.len() as u32).collect();
    let mut nodes: Vec<Node> = Vec::with_capacity(boxes.len());
    let mut second: Vec<usize> = Vec::with_capacity(boxes.len());
    if boxes.is_empty() {
        return (nodes, order);
    }
    let centre = |i: u32| (boxes[i as usize].min + boxes[i as usize].max) * 0.5;
    let mut jobs = vec![Job { start: 0, end: boxes.len(), second_of: None }];
    while let Some(Job { start, end, second_of }) = jobs.pop() {
        let index = nodes.len();
        if let Some(parent) = second_of {
            second[parent] = index;
        }
        let prims = &mut order[start..end];
        let n = prims.len();
        let mut bounds = Aabb::EMPTY;
        let mut centres = Aabb::EMPTY;
        for &i in prims.iter() {
            bounds = bounds.union(boxes[i as usize]);
            centres = centres.add(centre(i));
        }
        nodes.push(Node { min: bounds.min, miss: END, max: bounds.max, code: INTERIOR });
        second.push(0);

        // (cost, axis, first bin of the right side)
        let mut best: Option<(f32, usize, usize)> = None;
        let extent = centres.max - centres.min;
        let bin_of = |i: u32, axis: usize| {
            let x = (centre(i)[axis] - centres.min[axis]) / extent[axis] * BINS as f32;
            (x as usize).min(BINS - 1)
        };
        if n > 1 {
            for axis in 0..3 {
                if extent[axis] <= 0.0 {
                    continue;
                }
                let mut bins = [(Aabb::EMPTY, 0usize); BINS];
                for &i in prims.iter() {
                    let b = &mut bins[bin_of(i, axis)];
                    b.0 = b.0.union(boxes[i as usize]);
                    b.1 += 1;
                }
                let mut right = [(0.0f32, 0usize); BINS];
                let (mut acc, mut count) = (Aabb::EMPTY, 0);
                for k in (1..BINS).rev() {
                    acc = acc.union(bins[k].0);
                    count += bins[k].1;
                    right[k] = (acc.half_area(), count);
                }
                let (mut acc, mut count) = (Aabb::EMPTY, 0);
                for k in 1..BINS {
                    acc = acc.union(bins[k - 1].0);
                    count += bins[k - 1].1;
                    if count == 0 || right[k].1 == 0 {
                        continue;
                    }
                    let cost = acc.half_area() * count as f32 + right[k].0 * right[k].1 as f32;
                    if best.is_none_or(|b| cost < b.0) {
                        best = Some((cost, axis, k));
                    }
                }
            }
        }
        if n <= max_leaf {
            let area = bounds.half_area();
            if n == 1 || best.is_none_or(|b| area + b.0 >= area * n as f32) {
                nodes[index].code = (start * 8 + n) as i32;
                continue;
            }
        }
        let mid = match best {
            Some((_, axis, k)) => {
                let mut m = 0;
                for j in 0..n {
                    if bin_of(prims[j], axis) < k {
                        prims.swap(j, m);
                        m += 1;
                    }
                }
                m
            }
            None => n / 2, // all centres coincide
        };
        let area = |p: &[u32]| {
            p.iter().fold(Aabb::EMPTY, |a, &i| a.union(boxes[i as usize])).half_area()
        };
        // Visit the larger side first: it is the likelier blocker for any-hit rays.
        let (a, b) = ((start, start + mid), (start + mid, end));
        let (first, then) = if area(&prims[..mid]) >= area(&prims[mid..]) { (a, b) } else { (b, a) };
        jobs.push(Job { start: then.0, end: then.1, second_of: Some(index) });
        jobs.push(Job { start: first.0, end: first.1, second_of: None });
    }
    // Parents precede children, so one forward pass resolves every miss link.
    for i in 0..nodes.len() {
        if nodes[i].code == INTERIOR {
            nodes[i + 1].miss = second[i] as i32;
            nodes[second[i]].miss = nodes[i].miss;
        }
    }
    (nodes, order)
}

/// BVH over the triangles of one mesh, in the mesh's local space.
pub struct Blas {
    pub(crate) nodes: Vec<Node>,
    pub(crate) tris: Vec<Tri>,
    /// Original triangle index of each entry of `tris`.
    source: Vec<u32>,
    min: Vec3,
    max: Vec3,
}

/// Nearest hit within one mesh.
#[derive(Clone, Copy, Debug)]
pub struct BlasHit {
    pub t: f32,
    /// Index of the triangle in the original index buffer.
    pub tri: u32,
    /// Geometric normal in local space, not normalised.
    pub normal: Vec3,
}

impl Blas {
    /// Triangles that are degenerate, non-finite or have an index out of range are left out.
    pub fn build(positions: &[Vec3], indices: &[u32]) -> Blas {
        let mut tris = Vec::with_capacity(indices.len() / 3);
        let mut source = Vec::with_capacity(indices.len() / 3);
        let mut boxes = Vec::with_capacity(indices.len() / 3);
        let mut bounds = Aabb::EMPTY;
        for (i, c) in indices.chunks_exact(3).enumerate() {
            let get = |k: usize| positions.get(c[k] as usize).copied();
            let (Some(v0), Some(v1), Some(v2)) = (get(0), get(1), get(2)) else { continue };
            let (e1, e2) = (v1 - v0, v2 - v0);
            let area = e1.normalize_or_zero().cross(e2.normalize_or_zero()).length();
            let finite = v0.is_finite() && v1.is_finite() && v2.is_finite();
            if !finite || area.is_nan() || area <= 1e-6 {
                continue;
            }
            let b = Aabb::EMPTY.add(v0).add(v1).add(v2);
            bounds = bounds.union(b);
            boxes.push(b);
            tris.push(Tri { v0, e1, e2 });
            source.push(i as u32);
        }
        if tris.is_empty() {
            bounds = Aabb { min: Vec3::ZERO, max: Vec3::ZERO };
        }
        let pad = bounds.max_abs() * 1e-6;
        for b in &mut boxes {
            *b = b.padded(pad);
        }
        let (nodes, order) = build_tree(&boxes, MAX_LEAF);
        Blas {
            nodes,
            tris: order.iter().map(|&i| tris[i as usize]).collect(),
            source: order.iter().map(|&i| source[i as usize]).collect(),
            min: bounds.min,
            max: bounds.max,
        }
    }

    /// Is anything hit with t strictly between `t_min` and `t_max`?
    pub fn any_hit(&self, ro: Vec3, rd: Vec3, t_min: f32, t_max: f32) -> bool {
        if self.nodes.is_empty() {
            return false;
        }
        let inv = safe_inverse(rd);
        let mut i = 0;
        while i != END {
            let node = &self.nodes[i as usize];
            if !hit_box(node.min, node.max, ro, inv, t_min, t_max) {
                i = node.miss;
            } else if node.code == INTERIOR {
                i += 1;
            } else {
                let first = (node.code >> 3) as usize;
                let leaf = &self.tris[first..first + (node.code & 7) as usize];
                if leaf.iter().any(|t| hit_tri(t, ro, rd, t_min, t_max).is_some()) {
                    return true;
                }
                i = node.miss;
            }
        }
        false
    }

    /// Nearest hit with t strictly between `t_min` and `t_max`.
    pub fn nearest_hit(&self, ro: Vec3, rd: Vec3, t_min: f32, t_max: f32) -> Option<BlasHit> {
        if self.nodes.is_empty() {
            return None;
        }
        let inv = safe_inverse(rd);
        let mut best: Option<(f32, usize)> = None;
        let mut i = 0;
        while i != END {
            let limit = best.map_or(t_max, |b| b.0);
            let node = &self.nodes[i as usize];
            if !hit_box(node.min, node.max, ro, inv, t_min, limit) {
                i = node.miss;
            } else if node.code == INTERIOR {
                i += 1;
            } else {
                let first = (node.code >> 3) as usize;
                for k in first..first + (node.code & 7) as usize {
                    let limit = best.map_or(t_max, |b| b.0);
                    if let Some(t) = hit_tri(&self.tris[k], ro, rd, t_min, limit) {
                        best = Some((t, k));
                    }
                }
                i = node.miss;
            }
        }
        best.map(|(t, k)| BlasHit {
            t,
            tri: self.source[k],
            normal: self.tris[k].e1.cross(self.tris[k].e2),
        })
    }

    /// Local bounding box (both corners zero for an empty mesh).
    pub fn bounds(&self) -> (Vec3, Vec3) {
        (self.min, self.max)
    }

    /// Number of triangles kept, that is without degenerate ones.
    pub fn triangle_count(&self) -> usize {
        self.tris.len()
    }
}

/// One placed mesh.
#[derive(Clone, Copy, Debug)]
pub struct Instance {
    pub blas: u32,
    pub local_to_world: Affine3A,
    pub id: u32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Placed {
    pub world_to_local: Affine3A,
    pub blas: u32,
    id: u32,
    source: u32,
}

/// BVH over instances, one instance per leaf. Cheap to rebuild.
pub struct Tlas {
    pub(crate) nodes: Vec<Node>,
    pub(crate) placed: Vec<Placed>,
}

/// Nearest hit within the scene.
#[derive(Clone, Copy, Debug)]
pub struct SceneHit {
    pub t: f32,
    /// Index into the instances slice given to `Tlas::build`.
    pub instance: u32,
    pub id: u32,
    pub tri: u32,
    /// World space, unit length.
    pub normal: Vec3,
}

impl Tlas {
    /// Skips instances with a singular transform, an empty mesh or a mesh index out of range.
    pub fn build(blases: &[Blas], instances: &[Instance]) -> Tlas {
        let mut placed = Vec::with_capacity(instances.len());
        let mut boxes = Vec::with_capacity(instances.len());
        for (i, inst) in instances.iter().enumerate() {
            let Some(blas) = blases.get(inst.blas as usize) else { continue };
            let m = inst.local_to_world;
            let size = m.matrix3.x_axis.length() * m.matrix3.y_axis.length() * m.matrix3.z_axis.length();
            let det = m.matrix3.determinant().abs();
            let world_to_local = m.inverse();
            // Written so that NaN is skipped too.
            let regular = det > size * 1e-6 && m.is_finite() && world_to_local.is_finite();
            if blas.nodes.is_empty() || !regular {
                continue;
            }
            let mut b = Aabb::EMPTY;
            for k in 0..8 {
                let pick = |bit: usize, a: f32, b: f32| if k & bit == 0 { a } else { b };
                b = b.add(m.transform_point3(Vec3::new(
                    pick(1, blas.min.x, blas.max.x),
                    pick(2, blas.min.y, blas.max.y),
                    pick(4, blas.min.z, blas.max.z),
                )));
            }
            boxes.push(b.padded(b.max_abs() * 2e-6 + 1e-6));
            placed.push(Placed { world_to_local, blas: inst.blas, id: inst.id, source: i as u32 });
        }
        let (mut nodes, order) = build_tree(&boxes, 1);
        for n in &mut nodes {
            if n.code != INTERIOR {
                n.code = -2 - (n.code >> 3);
            }
        }
        Tlas { nodes, placed: order.iter().map(|&i| placed[i as usize]).collect() }
    }

    /// Is anything hit with t strictly between `t_min` and `t_max`?
    pub fn any_hit(&self, blases: &[Blas], ro: Vec3, rd: Vec3, t_min: f32, t_max: f32) -> bool {
        if self.nodes.is_empty() {
            return false;
        }
        let inv = safe_inverse(rd);
        let mut i = 0;
        while i != END {
            let node = &self.nodes[i as usize];
            if !hit_box(node.min, node.max, ro, inv, t_min, t_max) {
                i = node.miss;
            } else if node.code == INTERIOR {
                i += 1;
            } else {
                let p = &self.placed[(-2 - node.code) as usize];
                let o = p.world_to_local.transform_point3(ro);
                let d = p.world_to_local.transform_vector3(rd);
                if blases[p.blas as usize].any_hit(o, d, t_min, t_max) {
                    return true;
                }
                i = node.miss;
            }
        }
        false
    }

    /// Nearest hit. `skip_id`: ignore instances with this id (used while dragging an object).
    pub fn nearest_hit(
        &self,
        blases: &[Blas],
        ro: Vec3,
        rd: Vec3,
        t_min: f32,
        t_max: f32,
        skip_id: Option<u32>,
    ) -> Option<SceneHit> {
        if self.nodes.is_empty() {
            return None;
        }
        let inv = safe_inverse(rd);
        let mut best: Option<(BlasHit, &Placed)> = None;
        let mut i = 0;
        while i != END {
            let limit = best.map_or(t_max, |b| b.0.t);
            let node = &self.nodes[i as usize];
            if !hit_box(node.min, node.max, ro, inv, t_min, limit) {
                i = node.miss;
            } else if node.code == INTERIOR {
                i += 1;
            } else {
                let p = &self.placed[(-2 - node.code) as usize];
                if skip_id != Some(p.id) {
                    let o = p.world_to_local.transform_point3(ro);
                    let d = p.world_to_local.transform_vector3(rd);
                    if let Some(h) = blases[p.blas as usize].nearest_hit(o, d, t_min, limit) {
                        best = Some((h, p));
                    }
                }
                i = node.miss;
            }
        }
        best.map(|(h, p)| SceneHit {
            t: h.t,
            instance: p.source,
            id: p.id,
            tri: h.tri,
            // Normals transform by the inverse transpose; normalise first to avoid underflow.
            normal: (p.world_to_local.matrix3.transpose() * h.normal.normalize_or_zero())
                .normalize_or_zero(),
        })
    }
}
