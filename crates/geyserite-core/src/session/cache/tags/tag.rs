//! Tag data structure
//!
//! Ported from: org/geysermc/geyser/session/cache/tags/Tag.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/tags/Tag.java

use geyserite_api::util::Identifier;
use super::super::registry::JavaRegistryKey;
use std::hash::Hash;

/// A tag in any of the registries that tags are loaded for by Geyser
///
/// Ported from: org/geysermc/geyser/session/cache/tags/Tag.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/tags/Tag.java
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Tag<T: Clone + Send + Sync + PartialEq + Eq + Hash> {
    /// The registry this tag belongs to
    pub registry: JavaRegistryKey<T>,
    /// The tag identifier
    pub tag: Identifier,
}

impl<T: Clone + Send + Sync + PartialEq + Eq + Hash> Tag<T> {
    /// Create a new tag
    ///
    /// # Parameters
    /// - `registry`: The registry this tag belongs to
    /// - `tag`: The tag identifier
    pub fn new(registry: JavaRegistryKey<T>, tag: Identifier) -> Self {
        Self { registry, tag }
    }
}
