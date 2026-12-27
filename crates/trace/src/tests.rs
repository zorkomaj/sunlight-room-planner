use crate::bvh::{Tri, hit_tri};
use crate::gpu::walk;
use crate::*;
use glam::{Affine3A, EulerRot, Quat, Vec3};
use std::time::Instant;

struct Rng(u64);
impl Rng {
    fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unit()
    }
    fn vec(&mut self, r: f32) -> Vec3 {
        Vec3::new(self.range(-r, r), self.range(-r, r), self.range(-r, r))
    }
    fn dir(&mut self) -> Vec3 {
        loop {
            let v = self.vec(1.0);
            if v.length() > 0.1 && v.length() < 1.0 {
                return v.normalize();
            }
        }
    }
}

type Mesh = (Vec<Vec3>, Vec<u32>);

fn soup(rng: &mut Rng, n: usize, spread: f32, size: f32) -> Mesh {
    let mut p = Vec::new();
    for _ in 0..n {
        let c = rng.vec(spread);
        for _ in 0..3 {
            p.push(c + rng.vec(size));
        }
    }
    let i = (0..p.len() as u32).collect();
    (p, i)
}

fn quad(m: &mut Mesh, a: Vec3, u: Vec3, v: Vec3) {
    let b = m.0.len() as u32;
    m.0.extend([a, a + u, a + u + v, a + v]);
    m.1.extend([0, 1, 2, 0, 2, 3].map(|k| b + k));
}

/// Box from 0 to `s`.
fn cuboid(s: Vec3) -> Mesh {
    let (x, y, z) = (Vec3::X * s.x, Vec3::Y * s.y, Vec3::Z * s.z);
    let mut m = Mesh::default();
    for (a, u, v) in [(Vec3::ZERO, x, y), (z, x, y), (Vec3::ZERO, y, z), (x, y, z), (Vec3::ZERO, x, z), (y, x, z)] {
        quad(&mut m, a, u, v);
    }
    m
}

/// 4 x 2.5 x 4 room, 1 x 1 hole in the wall at x = 4 (y 1..2, z 1.5..2.5).
fn room() -> (Mesh, Quad) {
    let (x, y, z) = (Vec3::X * 4.0, Vec3::Y * 2.5, Vec3::Z * 4.0);
    let mut m = Mesh::default();
    for (a, u, v) in [(Vec3::ZERO, x, z), (y, x, z), (Vec3::ZERO, y, z), (Vec3::ZERO, x, y), (z, x, y)] {
        quad(&mut m, a, u, v);
    }
    for (y0, z0, h, w) in [(0.0, 0.0, 1.0, 4.0), (2.0, 0.0, 0.5, 4.0), (1.0, 0.0, 1.0, 1.5), (1.0, 2.5, 1.0, 1.5)] {
        quad(&mut m, Vec3::new(4.0, y0, z0), Vec3::Y * h, Vec3::Z * w);
    }
    (m, Quad { origin: Vec3::new(4.0, 1.0, 1.5), u: Vec3::Z, v: Vec3::Y })
}

fn blas(m: &Mesh) -> Blas {
    Blas::build(&m.0, &m.1)
}

fn at(blas: u32, id: u32, t: Vec3) -> Instance {
    Instance { blas, local_to_world: Affine3A::from_translation(t), id }
}

/// Nearest hit over plain triangles: (t, triangle).
fn brute(m: &Mesh, ro: Vec3, rd: Vec3, t_min: f32, t_max: f32) -> Option<(f32, u32)> {
    let mut best = None;
    let mut limit = t_max;
    for (i, c) in m.1.chunks_exact(3).enumerate() {
        let [a, b, c] = [0, 1, 2].map(|k| m.0[c[k] as usize]);
        if let Some(t) = hit_tri(&Tri { v0: a, e1: b - a, e2: c - a }, ro, rd, t_min, limit) {
            limit = t;
            best = Some((t, i as u32));
        }
    }
    best
}

#[test]
fn blas_matches_brute_force() {
    let mut rng = Rng(0x9E3779B97F4A7C15);
    let m = soup(&mut rng, 2000, 5.0, 0.5);
    let b = blas(&m);
    assert_eq!(b.triangle_count(), 2000);
    let mut hits = 0;
    for k in 0..2000 {
        let (ro, rd) = (rng.vec(8.0), rng.dir());
        let t_max = if k % 4 == 0 { 3.0 } else { 100.0 };
        let want = brute(&m, ro, rd, 1e-4, t_max);
        let got = b.nearest_hit(ro, rd, 1e-4, t_max);
        assert_eq!(b.any_hit(ro, rd, 1e-4, t_max), want.is_some(), "ray {k}");
        assert_eq!(got.is_some(), want.is_some(), "ray {k}");
        if let (Some(g), Some(w)) = (got, want) {
            hits += 1;
            assert!((g.t - w.0).abs() < 1e-4, "ray {k}");
            assert!(g.tri == w.1 || g.t == w.0, "ray {k}");
        }
    }
    assert!((200..1900).contains(&hits), "{hits} hits is no useful mix");
}

#[test]
fn tlas_and_packed_match_brute_force() {
    let mut rng = Rng(0xD1B54A32D192ED03);
    let meshes = [soup(&mut rng, 60, 1.0, 0.4), cuboid(Vec3::new(1.0, 0.5, 2.0)), soup(&mut rng, 200, 0.7, 0.2)];
    let blases: Vec<Blas> = meshes.iter().map(blas).collect();
    let mut instances = Vec::new();
    let mut world = Mesh::default();
    let mut owner = Vec::new(); // (instance, local triangle) of each world triangle
    for i in 0..30u32 {
        let scale = Vec3::new(rng.range(0.3, 2.5), rng.range(0.3, 2.5), rng.range(0.3, 2.5));
        let rot = Quat::from_euler(EulerRot::XYZ, rng.range(-3.0, 3.0), rng.range(-3.0, 3.0), rng.range(-3.0, 3.0));
        let m = Affine3A::from_scale_rotation_translation(scale, rot, rng.vec(6.0));
        let mesh = &meshes[i as usize % 3];
        instances.push(Instance { blas: i % 3, local_to_world: m, id: 100 + i });
        let base = world.0.len() as u32;
        world.0.extend(mesh.0.iter().map(|&p| m.transform_point3(p)));
        world.1.extend(mesh.1.iter().map(|k| k + base));
        owner.extend((0..mesh.1.len() as u32 / 3).map(|t| (i, t)));
    }
    let tlas = Tlas::build(&blases, &instances);
    let scene = pack(&blases, &tlas);
    assert_eq!(scene.texels.len() as u32, scene.width * scene.height * 4);
    let mut hits = 0;
    for k in 0..3000 {
        let (ro, rd) = (rng.vec(8.0), rng.dir());
        let t_max = if k % 4 == 0 { 3.0 } else { 100.0 };
        let want = brute(&world, ro, rd, T_MIN, t_max);
        let any = tlas.any_hit(&blases, ro, rd, T_MIN, t_max);
        assert_eq!(any, want.is_some(), "ray {k}");
        assert_eq!(occluded_packed(&scene, ro, rd, t_max), any, "packed ray {k}");
        let got = tlas.nearest_hit(&blases, ro, rd, T_MIN, t_max, None);
        assert_eq!(got.is_some(), want.is_some(), "ray {k}");
        let (Some(g), Some(w)) = (got, want) else { continue };
        hits += 1;
        assert!((g.t - w.0).abs() < 1e-3, "ray {k}: {} {}", g.t, w.0);
        let (inst, tri) = owner[w.1 as usize];
        assert!((g.instance, g.tri) == (inst, tri) || (g.t - w.0).abs() < 1e-5, "ray {k}");
        assert_eq!(g.id, 100 + g.instance);
        let c = &world.1[w.1 as usize * 3..];
        let [p0, p1, p2] = [0, 1, 2].map(|j| world.0[c[j] as usize]);
        if (g.instance, g.tri) == (inst, tri) {
            assert!(g.normal.dot((p1 - p0).cross(p2 - p0).normalize()) > 0.999, "ray {k}");
        }
        // Skipping the hit object must give what brute force finds without it.
        let mut rest: Mesh = (world.0.clone(), Vec::new());
        for (t, o) in owner.iter().enumerate() {
            if o.0 != g.instance {
                rest.1.extend(&world.1[t * 3..t * 3 + 3]);
            }
        }
        let want = brute(&rest, ro, rd, T_MIN, t_max);
        let got = tlas.nearest_hit(&blases, ro, rd, T_MIN, t_max, Some(g.id));
        assert_eq!(got.map(|h| h.id == g.id).unwrap_or(false), false);
        assert_eq!(got.is_some(), want.is_some(), "skip ray {k}");
        if let (Some(g), Some(w)) = (got, want) {
            assert!((g.t - w.0).abs() < 1e-3, "skip ray {k}");
        }
    }
    assert!((300..2900).contains(&hits), "{hits} hits is no useful mix");

    // Moving objects updates the packed scene in place and gives the same texels as packing anew.
    for i in &mut instances {
        i.local_to_world.translation.x += 1.0;
    }
    let moved = Tlas::build(&blases, &instances[..20]);
    let mut updated = scene;
    assert!(updated.update_tlas(&moved).is_some());
    let fresh = pack(&blases, &moved);
    assert_eq!(updated.info(), fresh.info());
    for _ in 0..500 {
        let (ro, rd) = (rng.vec(8.0), rng.dir());
        let want = moved.any_hit(&blases, ro, rd, T_MIN, 100.0);
        assert_eq!(occluded_packed(&updated, ro, rd, 100.0), want);
        assert_eq!(occluded_packed(&fresh, ro, rd, 100.0), want);
    }
}

#[test]
fn edge_cases() {
    let flat = (vec![Vec3::ZERO, Vec3::X, Vec3::X * 2.0], vec![0, 1, 2]);
    let blases = [blas(&Mesh::default()), blas(&flat), blas(&cuboid(Vec3::ONE))];
    let check = |instances: &[Instance], ro: Vec3, rd: Vec3, want: bool| {
        let tlas = Tlas::build(&blases, instances);
        assert_eq!(tlas.any_hit(&blases, ro, rd, T_MIN, 100.0), want, "{ro} {rd}");
        assert_eq!(tlas.nearest_hit(&blases, ro, rd, T_MIN, 100.0, None).is_some(), want, "{ro} {rd}");
        assert_eq!(occluded_packed(&pack(&blases, &tlas), ro, rd, 100.0), want, "{ro} {rd}");
    };
    for b in &blases[..2] {
        assert!(!b.any_hit(Vec3::NEG_X, Vec3::X, 0.0, 100.0));
        assert!(b.nearest_hit(Vec3::NEG_X, Vec3::X, 0.0, 100.0).is_none());
    }
    let squashed = |s: Vec3| Instance { blas: 2, local_to_world: Affine3A::from_scale(s), id: 0 };
    let (ro, rd) = (Vec3::new(0.4, 0.3, -1.0), Vec3::Z);
    check(&[], ro, rd, false);
    check(&[at(0, 0, Vec3::ZERO), at(1, 0, Vec3::ZERO), at(9, 0, Vec3::ZERO)], ro, rd, false);
    check(&[squashed(Vec3::ZERO)], ro, rd, false);
    check(&[squashed(Vec3::new(1.0, 0.0, 1.0))], ro, rd, false);
    let cube = [at(2, 0, Vec3::ZERO)];
    for (axis, start) in [(Vec3::X, Vec3::new(-1.0, 0.4, 0.3)), (Vec3::Y, Vec3::new(0.4, -1.0, 0.3)), (Vec3::Z, ro)] {
        check(&cube, start, axis, true);
        check(&cube, start, -axis, false);
        // From a face: outward misses, inward reaches the far face.
        let on_face = start + axis;
        check(&cube, on_face, -axis, false);
        check(&cube, on_face, axis, true);
    }
    check(&cube, Vec3::new(-1.0, 1.5, 0.3), Vec3::X, false);
}

#[test]
fn heatmap_of_a_toy_room() {
    let (shell, opening) = room();
    let blases = [blas(&shell), blas(&cuboid(Vec3::new(1.0, 0.5, 0.5)))];
    let samples: Vec<SunSample> = (0..12)
        .map(|k| {
            let a = -0.5 + k as f32 / 11.0;
            SunSample { dir: Vec3::new(1.0, 0.6 + 0.05 * k as f32, a).normalize(), hours: 10.0 + k as f32 }
        })
        .collect();
    let run = |instances: &[Instance]| {
        let tlas = Tlas::build(&blases, instances);
        let mut h = Heatmap::new(HeatmapSpec {
            floor_rects: vec![[0.0, 0.0, 4.0, 2.0], [0.0, 2.0, 3.0, 4.0]],
            cell: 0.1,
            openings: vec![opening],
            samples: samples.clone(),
        });
        assert_eq!((h.dims(), h.progress()), ((40, 40), 0.0));
        let mut calls = 0;
        assert!(!h.step(&tlas, &blases, &mut || {
            calls += 1;
            calls < 6
        }));
        assert_eq!(h.progress(), 0.5);
        let mut partial = Vec::new();
        h.write_estimate(&mut partial);
        assert!(h.step(&tlas, &blases, &mut || true));
        assert_eq!(h.progress(), 1.0);
        let mut full = Vec::new();
        h.write_estimate(&mut full);
        assert_eq!(h.max_hours(), full.iter().copied().fold(0.0, f32::max));
        (partial, full)
    };
    let (partial, full) = run(&[at(0, 0, Vec3::ZERO)]);
    let (_, boxed) = run(&[at(0, 0, Vec3::ZERO), at(1, 1, Vec3::new(1.5, 0.0, 1.75))]);
    let (mut lit, mut zeroed) = (0, 0);
    for iz in 0..40 {
        for ix in 0..40 {
            let i = iz * 40 + ix;
            let (x, z) = (ix as f32 * 0.1 + 0.05, iz as f32 * 0.1 + 0.05);
            if x > 3.0 && z > 2.0 {
                assert_eq!(full[i], -1.0);
                continue;
            }
            // Where each sun ray crosses the wall at x = 4. `edge` marks cells on a patch border.
            let (mut want, mut edge) = (0.0, false);
            for s in &samples {
                let t = (4.0 - x) / s.dir.x;
                let (y, z) = (0.02 + t * s.dir.y, z + t * s.dir.z);
                let margin = (y - 1.0).min(2.0 - y).min(z - 1.5).min(2.5 - z);
                want += if margin > 0.0 { s.hours } else { 0.0 };
                edge |= margin.abs() < 1e-4;
            }
            assert!(edge || (full[i] - want).abs() < 1e-3, "cell {ix} {iz}: {} {want}", full[i]);
            lit += (want > 0.0) as i32;
            if x > 1.5 && x < 2.5 && z > 1.75 && z < 2.25 {
                assert_eq!(boxed[i], 0.0);
                zeroed += (want > 0.0) as i32;
            }
            assert!(boxed[i] <= full[i]);
        }
    }
    assert!(lit > 100 && zeroed > 10, "{lit} lit, {zeroed} under the box");
    let sum = |v: &[f32]| v.iter().filter(|h| **h > 0.0).sum::<f32>();
    let ratio = sum(&partial) / sum(&full);
    assert!((0.7..1.4).contains(&ratio), "partial / full = {ratio}");
}

/// Speed and step counts; run with `-- --ignored --nocapture`.
#[test]
#[ignore]
fn measure() {
    let mut rng = Rng(0x2545F4914F6CDD1D);
    let mut run = |name: &str, meshes: &[Mesh], instances: &[Instance]| {
        let clock = Instant::now();
        let blases: Vec<Blas> = meshes.iter().map(blas).collect();
        let build = clock.elapsed();
        let clock = Instant::now();
        let tlas = Tlas::build(&blases, instances);
        let top = clock.elapsed();
        let mut scene = pack(&blases, &tlas);
        let clock = Instant::now();
        scene.update_tlas(&tlas);
        let update = clock.elapsed();
        let rays: Vec<(Vec3, Vec3)> = (0..200_000)
            .map(|_| {
                let d = rng.dir();
                (Vec3::new(rng.range(0.0, 4.0), 0.02, rng.range(0.0, 4.0)), Vec3::new(d.x, d.y.abs() + 0.01, d.z))
            })
            .collect();
        let clock = Instant::now();
        let mut blocked = 0;
        for _ in 0..10 {
            blocked += rays.iter().filter(|r| tlas.any_hit(&blases, r.0, r.1, T_MIN, 1e6)).count();
        }
        let rate = 2e6 / clock.elapsed().as_secs_f64();
        let mut steps: Vec<i32> = rays.iter().map(|r| walk(&scene, r.0, r.1, 1e6).1).collect();
        steps.sort();
        println!(
            "{name}: BLAS {build:?}, TLAS {top:?}, texture update {update:?}, height {}, {:.1} M rays/s, {} % blocked, \
             steps median {} p99 {} max {}",
            scene.height, rate / 1e6, blocked / 20_000, steps[100_000], steps[198_000], steps[199_999]
        );
    };
    let shell = room().0;
    let mut place = Rng(77);
    let mut scatter = |n: u32, blas: u32| {
        let mut v = vec![at(0, 0, Vec3::ZERO)];
        for i in 0..n {
            let m = Affine3A::from_rotation_translation(
                Quat::from_rotation_y(place.range(0.0, 6.0)),
                Vec3::new(place.range(0.2, 3.2), 0.0, place.range(0.2, 3.2)),
            );
            v.push(Instance { blas: blas + i % 4, local_to_world: m, id: i + 1 });
        }
        v
    };
    let boxes = [0.3, 0.5, 0.7, 0.9].map(|s| cuboid(Vec3::new(s, s, 0.4)));
    let small: Vec<Mesh> = std::iter::once(shell.clone()).chain(boxes).collect();
    run("shell + 20 boxes", &small, &scatter(20, 1));
    run("shell + 300 boxes", &small, &scatter(300, 1));
    // Bumpy spheres of 75,000 triangles each, without the shell so that rays escape.
    let ball = |seed: f32| {
        let (rows, cols) = (150u32, 250u32);
        let mut m = Mesh::default();
        for r in 0..=rows {
            for c in 0..=cols {
                let (a, b) = (r as f32 / rows as f32 * 3.14159, c as f32 / cols as f32 * 6.28318);
                let bump = 0.4 + 0.05 * (a * 17.0 + seed).sin() * (b * 23.0).cos();
                m.0.push(Vec3::new(a.sin() * b.cos(), a.cos() + 1.0, a.sin() * b.sin()) * bump);
            }
        }
        for r in 0..rows {
            for c in 0..cols {
                let i = r * (cols + 1) + c;
                m.1.extend([i, i + 1, i + cols + 1, i + 1, i + cols + 2, i + cols + 1]);
            }
        }
        m
    };
    let big: Vec<Mesh> = [0.0, 1.0, 2.0, 3.0].map(ball).into();
    let placed = scatter(40, 0);
    run("40 of 4 meshes, 300k triangles", &big, &placed[1..]);
}
