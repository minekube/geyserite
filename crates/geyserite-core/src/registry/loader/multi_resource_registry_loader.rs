//! Multi-resource registry loader
//!
//! Ported from: org/geysermc/geyser/registry/loader/MultiResourceRegistryLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/loader/MultiResourceRegistryLoader.java

use super::RegistryLoader;

/// A RegistryLoader that loads data from two different locations, yet with the same input type
///
/// Ported from: org/geysermc/geyser/registry/loader/MultiResourceRegistryLoader.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/loader/MultiResourceRegistryLoader.java
pub trait MultiResourceRegistryLoader<I, V>: RegistryLoader<(I, I), V> {}
