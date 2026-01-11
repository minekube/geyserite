//! Registry unit type
//!
//! Ported from: org/geysermc/geyser/session/cache/registry/RegistryUnit.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/registry/RegistryUnit.java

/// Used with RegistryCache::RegistryReader::UNIT to load registries without loading any data.
///
/// This is usually done when registries need to be loaded to make ID->key or key->ID conversions,
/// but actual data isn't needed.
///
/// Ported from: org/geysermc/geyser/session/cache/registry/RegistryUnit.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/registry/RegistryUnit.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RegistryUnit;
