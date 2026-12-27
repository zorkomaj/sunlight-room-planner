//! Ray tracing core: a two-level BVH for the CPU, the same BVH packed into a float texture for
//! WebGL2 fragment shaders, and a progressive yearly sun-hours heat map.

mod bvh;
mod gpu;
mod heatmap;

pub use bvh::{Blas, BlasHit, Instance, SceneHit, Tlas};
pub use gpu::{GpuScene, MAX_STEPS, SCENE_WIDTH, T_MIN, TRACE_GLSL, occluded_packed, pack};
pub use heatmap::{Heatmap, HeatmapSpec, Quad, SunSample};

#[cfg(test)]
mod tests;
