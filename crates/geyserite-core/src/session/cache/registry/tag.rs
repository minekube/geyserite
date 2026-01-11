//! Tag reference for registry elements
//!
//! Ported from: org/geysermc/geyser/session/cache/tags/Tag.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/tags/Tag.java

use geyserite_api::util::Identifier;

use super::JavaRegistryKey;

/// A tag in any of the registries that tags are loaded for by Geyser
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Tag<T>
where
    T: Clone + Send + Sync,
{
    /// The registry this tag belongs to
    pub registry: JavaRegistryKey<T>,
    /// The tag identifier (e.g., "minecraft:wool")
    pub tag: Identifier,
}

impl<T> Tag<T>
where
    T: Clone + Send + Sync,
{
    /// Create a new tag reference
    pub fn new(registry: JavaRegistryKey<T>, tag: Identifier) -> Self {
        Self { registry, tag }
    }
}
