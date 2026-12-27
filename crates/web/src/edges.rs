//! The outline of the room as thin lines, like the edges of a drawn model: the tops and ends of the
//! walls, and where they stand on the floor.

use crate::overlay::Overlay;
use glam::{Vec3, Vec4};
use std::collections::BTreeMap;
use sunroom_scene::{Mesh, TAG_WALL};

pub struct Edge {
    from: Vec3,
    to: Vec3,
    /// Into the room. None for a line on the floor, which also shows below a hidden wall.
    inward: Option<Vec3>,
}

/// Lines lie this far in front of the surface they are on.
const LIFT: f32 = 0.004;

/// A stretch of wall in one plane, and the lowest and highest point of what is built there.
#[derive(Clone, Copy)]
struct Run {
    from: f32,
    to: f32,
    low: f32,
    high: f32,
}

/// The mesh holds every wall as rectangles, split around the windows and where sections meet.
pub fn of(shell: &Mesh) -> Vec<Edge> {
    // Rectangles [along from, along to, low, high] by plane: the axis it cuts, where, facing where.
    let mut planes: BTreeMap<(usize, i32, bool), Vec<[f32; 4]>> = BTreeMap::new();
    for (i, tri) in shell.indices.chunks_exact(3).enumerate() {
        if shell.tri_tags.get(i) != Some(&TAG_WALL) {
            continue;
        }
        let [a, b, c] = [tri[0], tri[1], tri[2]].map(|v| shell.positions[v as usize]);
        let normal = (b - a).cross(c - a);
        let axis = if normal.x.abs() > normal.z.abs() { 0 } else { 2 };
        let (lo, hi) = (a.min(b).min(c), a.max(b).max(c));
        let key = (axis, (a[axis] * 1000.0).round() as i32, normal[axis] > 0.0);
        planes.entry(key).or_default().push([lo[2 - axis], hi[2 - axis], lo.y, hi.y]);
    }
    let mut edges = Vec::new();
    for ((axis, at, positive), parts) in planes {
        let mut inward = Vec3::ZERO;
        inward[axis] = if positive { 1.0 } else { -1.0 };
        let point = |along: f32, y: f32| {
            let mut p = Vec3::new(0.0, y, 0.0);
            p[axis] = at as f32 / 1000.0 + inward[axis] * LIFT;
            p[2 - axis] = along;
            p
        };
        let mut line = |a: Vec3, b: Vec3, inward| edges.push(Edge { from: a, to: b, inward });
        let runs = runs(&parts);
        for (i, &Run { from, to, low, high }) in runs.iter().enumerate() {
            line(point(from, high), point(to, high), Some(inward));
            // Where the wall goes on at another height, only the step between the two shows.
            let before = i.checked_sub(1).map(|i| runs[i]).filter(|r| (r.to - from).abs() < 1e-3);
            match before {
                Some(r) => {
                    line(point(from, low), point(from, r.low), Some(inward));
                    line(point(from, high), point(from, r.high), Some(inward));
                }
                None => line(point(from + LIFT, low), point(from + LIFT, high), Some(inward)),
            }
            if runs.get(i + 1).is_none_or(|r| (r.from - to).abs() >= 1e-3) {
                line(point(to - LIFT, low), point(to - LIFT, high), Some(inward));
            }
            if low > 0.01 {
                line(point(from, low), point(to, low), Some(inward));
            } else {
                line(point(from, LIFT), point(to, LIFT), None);
            }
        }
    }
    edges
}

fn runs(parts: &[[f32; 4]]) -> Vec<Run> {
    let mut stops: Vec<f32> = parts.iter().flat_map(|p| [p[0], p[1]]).collect();
    stops.sort_by(f32::total_cmp);
    stops.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    let mut runs: Vec<Run> = Vec::new();
    for pair in stops.windows(2) {
        let middle = (pair[0] + pair[1]) / 2.0;
        let here = parts.iter().filter(|p| p[0] < middle && p[1] > middle);
        let (low, high) = here.fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p[2]), h.max(p[3])));
        if low > high {
            continue;
        }
        match runs.last_mut() {
            Some(r) if (r.to - pair[0]).abs() < 1e-3 && (r.low - low).abs() < 1e-3 && (r.high - high).abs() < 1e-3 => {
                r.to = pair[1];
            }
            _ => runs.push(Run { from: pair[0], to: pair[1], low, high }),
        }
    }
    runs
}

pub fn draw(edges: &[Edge], overlay: &mut Overlay, eye: Vec3, width: f32, color: Vec4) {
    for e in edges {
        if e.inward.is_none_or(|n| n.dot(eye - e.from) > 0.0) {
            overlay.line(e.from, e.to, width, color, false);
        }
    }
}
