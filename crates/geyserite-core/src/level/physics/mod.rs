//! Physics and collision handling
//!
//! Ported from: org/geysermc/geyser/level/physics/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/level/physics

mod axis;
mod block_position_iterator;
mod bounding_box;
mod collision_manager;
mod collision_result;
mod direction;
mod piston_behavior;

pub use axis::Axis;
pub use block_position_iterator::BlockPositionIterator;
pub use bounding_box::BoundingBox;
pub(crate) use collision_manager::fluid_collision;
pub use collision_manager::{CollisionManager, COLLISION_TOLERANCE};
pub use collision_result::CollisionResult;
pub use direction::Direction;
pub use piston_behavior::PistonBehavior;
