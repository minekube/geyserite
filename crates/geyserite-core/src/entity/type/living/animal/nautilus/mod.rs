//! Nautilus entity types
//!
//! Ported from: org/geysermc/geyser/entity/type/living/animal/nautilus/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal/nautilus

pub mod abstract_nautilus_entity;
pub mod nautilus_entity;
pub mod zombie_nautilus_entity;

pub use abstract_nautilus_entity::AbstractNautilusEntity;
pub use nautilus_entity::NautilusEntity;
pub use zombie_nautilus_entity::ZombieNautilusEntity;
