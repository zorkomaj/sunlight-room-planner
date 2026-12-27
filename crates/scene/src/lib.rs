//! Data model, room geometry and camera maths for the sunlight room planner.
//! Room-local frame: right-handed, Y up, metres, floor at y = 0.

mod camera;
mod geom;
mod scene;

pub use camera::*;
pub use geom::*;
pub use scene::*;

#[cfg(test)]
mod tests;
