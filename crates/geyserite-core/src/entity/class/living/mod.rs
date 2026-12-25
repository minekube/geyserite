//! Everything with health

mod ageable;
mod allay;
mod animal;
mod armor_stand;
mod bat;
pub mod copper_golem;
mod dolphin;
mod fish;
mod iron_golem;
#[allow(clippy::module_inception)]
mod living;
mod merchant;
mod mob;
mod monster;
mod snow_golem;
mod squid;

pub use ageable::AgeableEntity;
pub use allay::AllayEntity;
pub use animal::*;
pub use armor_stand::ArmorStandEntity;
pub use bat::BatEntity;
pub use copper_golem::CopperGolemEntity;
pub use dolphin::DolphinEntity;
pub use fish::*;
pub use iron_golem::IronGolemEntity;
pub use living::LivingEntity;
pub use merchant::*;
pub use mob::MobEntity;
pub use monster::*;
pub use snow_golem::SnowGolemEntity;
pub use squid::*;
