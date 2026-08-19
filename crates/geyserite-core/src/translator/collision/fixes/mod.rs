//! Block-specific collision fixes
//!
//! Ported from: org/geysermc/geyser/translator/collision/fixes/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/collision/fixes
//!
//! Each module handles collision differences between Java and Bedrock for specific block types.
//! These are "fixes" that push the player out of blocks where Bedrock and Java collision
//! shapes differ slightly.

pub mod bell_collision;
pub mod chest_collision;
pub mod conduit_collision;
pub mod door_collision;
pub mod end_portal_collision;
pub mod glass_pane_collision;
pub mod lantern_collision;
pub mod scaffolding_collision;
pub mod sea_pickle_collision;
pub mod trapdoor_collision;

pub use bell_collision::BellCollision;
pub use chest_collision::ChestCollision;
pub use conduit_collision::ConduitCollision;
pub use door_collision::DoorCollision;
pub use end_portal_collision::EndPortalCollision;
pub use glass_pane_collision::GlassPaneAndIronBarsCollision;
pub use lantern_collision::LanternCollision;
pub use scaffolding_collision::ScaffoldingCollision;
pub use sea_pickle_collision::SeaPickleCollision;
pub use trapdoor_collision::TrapdoorCollision;
