//! Collision translation for blocks
//!
//! Ported from: org/geysermc/geyser/translator/collision/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/collision
//!
//! Handles player collision with blocks, including position correction
//! to fix anticheat issues with Passable checks.

pub mod block_collision;
pub mod fixes;
pub mod solid_collision;

pub use block_collision::{
    BlockCollision, CollisionRemapperConfig, OtherCollision, COLLISION_TOLERANCE,
    PLAYER_COLLISION_SIZE,
};
pub use solid_collision::SolidCollision;

// Re-export ScaffoldingCollision from fixes for convenience
pub use fixes::ScaffoldingCollision;
