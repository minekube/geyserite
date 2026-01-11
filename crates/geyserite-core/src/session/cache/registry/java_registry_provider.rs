//! Java registry provider trait
//!
//! Ported from: org/geysermc/geyser/session/cache/registry/JavaRegistryProvider.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/registry/JavaRegistryProvider.java

use super::{JavaRegistry, JavaRegistryKey};

/// Functional interface for providing access to Java registries
pub trait JavaRegistryProvider: Send + Sync {
    /// Get a registry by its key
    fn registry<T>(&self, registry_key: &JavaRegistryKey<T>) -> Option<&dyn JavaRegistry<T>>
    where
        T: Clone + Send + Sync + 'static;
}
