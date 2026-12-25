//! Everything that flies through the world. Java only sends where it starts, so its way is
//! simulated for Bedrock.

mod arrow;
mod fireball;
mod firework;
mod fishing_hook;
mod item;
#[allow(clippy::module_inception)]
mod projectile;
mod thrown_potion;
mod throwable_egg;
mod throwable_item;
mod wither_skull;

pub use arrow::{AbstractArrowEntity, ArrowEntity};
pub use fireball::FireballEntity;
pub use firework::FireworkEntity;
pub use fishing_hook::FishingHookEntity;
pub use item::ItemEntity;
pub use projectile::ProjectileEntity;
pub use thrown_potion::ThrownPotionEntity;
pub use throwable_egg::ThrowableEggEntity;
pub use throwable_item::{AbstractWindChargeEntity, ThrowableItemEntity};
pub use wither_skull::{WitherSkullEntity, DANGEROUS_SKULL};
