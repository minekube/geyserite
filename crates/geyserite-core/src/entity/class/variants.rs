//! The variants of animals that Bedrock has. The server gives each of them an ID in a registry.
//!
//! The indexes of these names are the values of the registries, see `JavaRegistries`.
//!
//! Ported from: org/geysermc/geyser/entity/type/living/animal/VariantHolder.java
//! Ported from: org/geysermc/geyser/entity/type/living/animal/TemperatureVariantAnimal.java
//! Ported from: org/geysermc/geyser/entity/type/living/animal/FrogEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/animal/nautilus/ZombieNautilusEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/animal/tameable/CatEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/animal/tameable/WolfEntity.java

use super::Cx;
use crate::registry::java::JavaRegistryKey;

/// The index is the number on Bedrock
pub const CAT: [&str; 11] = [
    "white",
    "black",
    "red",
    "siamese",
    "british_shorthair",
    "calico",
    "persian",
    "ragdoll",
    "tabby",
    "all_black",
    "jellie",
];
pub const BLACK_CAT: usize = 1;

/// The index is the number on Bedrock
pub const FROG: [&str; 3] = ["temperate", "cold", "warm"];

/// The index is the number on Bedrock
pub const WOLF: [&str; 9] =
    ["pale", "ashen", "black", "chestnut", "rusty", "snowy", "spotted", "striped", "woods"];

/// Animals that look different in cold and warm biomes
pub const TEMPERATURE: [&str; 3] = ["temperate", "warm", "cold"];

/// Bedrock calls them `default` and `coral`
pub const ZOMBIE_NAUTILUS: [&str; 2] = ["temperate", "warm"];

impl Cx<'_> {
    /// The index of a variant, `None` if the server didn't tell what this ID is
    pub fn variant(self, registry: JavaRegistryKey<usize>, id: i32) -> Option<usize> {
        self.session.java_registries().registry(registry).get(id).copied()
    }
}
