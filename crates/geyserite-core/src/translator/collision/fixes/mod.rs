//! The blocks whose shape differs between Java and Bedrock

mod bell_collision;
mod chest_collision;
mod conduit_collision;
mod door_collision;
mod end_portal_collision;
mod glass_pane_collision;
mod lantern_collision;
mod scaffolding_collision;
mod sea_pickle_collision;
mod trapdoor_collision;
mod turtle_egg_collision;

pub(super) use bell_collision::BellCollision;
pub(super) use chest_collision::ChestCollision;
pub(super) use conduit_collision::ConduitCollision;
pub(super) use door_collision::DoorCollision;
pub(super) use end_portal_collision::EndPortalCollision;
pub(super) use glass_pane_collision::GlassPaneAndBarsCollision;
pub(super) use lantern_collision::LanternCollision;
pub(super) use scaffolding_collision::ScaffoldingCollision;
pub(super) use sea_pickle_collision::SeaPickleCollision;
pub(super) use trapdoor_collision::TrapdoorCollision;
pub(super) use turtle_egg_collision::TurtleEggCollision;
