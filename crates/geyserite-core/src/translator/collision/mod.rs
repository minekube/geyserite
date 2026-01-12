//! Collision translation for blocks
//!
//! Ported from: org/geysermc/geyser/translator/collision/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/collision
//!
//! Handles player collision with blocks, including position correction
//! to fix anticheat issues with Passable checks.

pub mod block_collision;
pub mod scaffolding_collision;
pub mod solid_collision;

pub use block_collision::{
    BlockCollision, CollisionRemapperConfig, OtherCollision,
    COLLISION_TOLERANCE, MAX_STEP_UP, PLAYER_COLLISION_SIZE,
};
pub use scaffolding_collision::ScaffoldingCollision;
pub use solid_collision::SolidCollision;
