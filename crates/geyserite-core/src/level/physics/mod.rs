//! Physics and collision handling
//!
//! Ported from: org/geysermc/geyser/level/physics/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/level/physics

mod axis;
mod bounding_box;
mod collision_manager;

pub use axis::Axis;
pub use bounding_box::BoundingBox;
pub use collision_manager::CollisionManager;
