//! Animal entity types
//!
//! Ported from: org/geysermc/geyser/entity/type/living/animal/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal

pub mod nautilus;
pub mod variant_holder;
pub mod variant_int_holder;

pub use variant_holder::{BuiltIn, VariantHolder};
pub use variant_int_holder::VariantIntHolder;
