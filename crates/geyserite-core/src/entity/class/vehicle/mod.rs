//! Boats and minecarts

mod boat;
mod default_block_minecart;
mod minecart;

pub use boat::{BoatEntity, BoatVariant, ChestBoatEntity};
pub use default_block_minecart::{CommandBlockMinecartEntity, FurnaceMinecartEntity, SpawnerMinecartEntity};
pub use minecart::MinecartEntity;
