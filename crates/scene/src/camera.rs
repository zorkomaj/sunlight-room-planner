//! Orbit camera and picking rays. Angles in radians.

use glam::camera::rh::{proj::opengl::perspective, view::look_at_mat4};
use glam::{Mat4, Vec3};

#[derive(Clone, Copy, Debug)]
pub struct OrbitCamera {
    pub target: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub fov_y: f32,
    pub aspect: f32,
    pub near: f32,
    pub far: f32,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self::new()
    }
}

impl OrbitCamera {
    pub fn new() -> Self {
        OrbitCamera {
            target: Vec3::new(2.5, 1.0, 2.0),
            yaw: 0.6,
            pitch: 35f32.to_radians(),
            distance: 9.0,
            fov_y: 50f32.to_radians(),
            aspect: 16.0 / 9.0,
            near: 0.05,
            far: 500.0,
        }
    }

    pub fn eye(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        self.target + self.distance * Vec3::new(cp * sy, sp, cp * cy)
    }

    /// Camera (forward, right, up) unit axes.
    fn basis(&self) -> (Vec3, Vec3, Vec3) {
        let f = (self.target - self.eye()).normalize();
        let r = f.cross(Vec3::Y).normalize();
        (f, r, r.cross(f))
    }

    /// Right-handed look-at with +Y up.
    pub fn view(&self) -> Mat4 {
        look_at_mat4(self.eye(), self.target, Vec3::Y)
    }

    /// Right-handed perspective, clip z in -1..1.
    pub fn proj(&self) -> Mat4 {
        perspective(self.fov_y, self.aspect, self.near, self.far)
    }

    pub fn view_proj(&self) -> Mat4 {
        self.proj() * self.view()
    }

    pub fn orbit(&mut self, dx_rad: f32, dy_rad: f32) {
        self.yaw += dx_rad;
        self.pitch = (self.pitch + dy_rad).clamp(-0.2, 1.55);
    }

    pub fn zoom(&mut self, factor: f32) {
        self.distance = (self.distance * factor).clamp(0.5, 80.0);
    }

    /// Drag by screen pixels (y down); the point at target depth follows the cursor.
    pub fn pan(&mut self, dx_pixels: f32, dy_pixels: f32, viewport_h: f32) {
        let per_pixel = 2.0 * self.distance * (self.fov_y / 2.0).tan() / viewport_h.max(1.0);
        let (_, r, u) = self.basis();
        self.target += (u * dy_pixels - r * dx_pixels) * per_pixel;
    }

    /// Aim at the box centre from far enough that its bounding sphere fits.
    pub fn frame(&mut self, bounds_min: Vec3, bounds_max: Vec3) {
        self.target = (bounds_min + bounds_max) / 2.0;
        let radius = (bounds_max - bounds_min).length() / 2.0;
        let half_v = self.fov_y / 2.0;
        let half_h = (half_v.tan() * self.aspect).atan();
        self.distance = (radius / half_v.min(half_h).sin()).clamp(0.5, 80.0);
    }

    /// World-space (origin, unit direction) through NDC (x, y in -1..1, y up).
    pub fn ray(&self, ndc_x: f32, ndc_y: f32) -> (Vec3, Vec3) {
        let (f, r, u) = self.basis();
        let t = (self.fov_y / 2.0).tan();
        let dir = f + r * (ndc_x * t * self.aspect) + u * (ndc_y * t);
        (self.eye(), dir.normalize())
    }
}

/// Intersection with the plane at height `y`; None if parallel or behind.
pub fn ray_plane_y(origin: Vec3, dir: Vec3, y: f32) -> Option<Vec3> {
    if dir.y.abs() < 1e-6 {
        return None;
    }
    let t = (y - origin.y) / dir.y;
    (t >= 0.0).then(|| origin + dir * t)
}

/// Far intersection of the ray with a sphere; None on a miss or if wholly behind.
pub fn ray_sphere_far(origin: Vec3, dir: Vec3, center: Vec3, radius: f32) -> Option<Vec3> {
    let d = dir.normalize_or_zero();
    if d == Vec3::ZERO {
        return None;
    }
    let oc = origin - center;
    let b = oc.dot(d);
    let disc = b * b - (oc.length_squared() - radius * radius);
    if disc < 0.0 {
        return None;
    }
    let t = -b + disc.sqrt();
    (t >= 0.0).then(|| origin + d * t)
}
