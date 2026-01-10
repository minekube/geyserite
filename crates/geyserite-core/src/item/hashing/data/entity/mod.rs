//! Entity variant types for item hashing
//!
//! Ported from: org/geysermc/geyser/item/hashing/data/entity/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/item/hashing/data/entity

pub mod axolotl_variant;
pub mod fox_variant;
pub mod horse_variant;
pub mod llama_variant;
pub mod mooshroom_variant;
pub mod parrot_variant;
pub mod rabbit_variant;
pub mod salmon_variant;
pub mod tropical_fish_pattern;
pub mod villager_variant;

pub use axolotl_variant::AxolotlVariant;
pub use fox_variant::FoxVariant;
pub use horse_variant::HorseVariant;
pub use llama_variant::LlamaVariant;
pub use mooshroom_variant::MooshroomVariant;
pub use parrot_variant::ParrotVariant;
pub use rabbit_variant::RabbitVariant;
pub use salmon_variant::SalmonVariant;
pub use tropical_fish_pattern::{TropicalFishBase, TropicalFishPattern};
pub use villager_variant::VillagerVariant;
