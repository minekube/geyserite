//! Item hashing data types
//!
//! Ported from: org/geysermc/geyser/item/hashing/data/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/item/hashing/data

pub mod entity;
pub mod firework_explosion_shape;
pub mod item_container_slot;

pub use entity::{
    AxolotlVariant, FoxVariant, HorseVariant, LlamaVariant, MooshroomVariant, ParrotVariant,
    RabbitVariant, SalmonVariant, TropicalFishBase, TropicalFishPattern, VillagerVariant,
};
pub use firework_explosion_shape::FireworkExplosionShape;
pub use item_container_slot::ItemContainerSlot;
