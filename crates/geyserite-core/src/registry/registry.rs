//! Base registry trait and implementation
//!
//! Ported from:
//! - org/geysermc/geyser/registry/IRegistry.java
//! - org/geysermc/geyser/registry/Registry.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/registry

use crate::registry::loader::RegistryLoader;

/// Represents a registry that holds a value
///
/// Ported from: org/geysermc/geyser/registry/IRegistry.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/IRegistry.java
///
/// TODO: Wire up when registry system is fully integrated
#[allow(dead_code)]
pub trait IRegistry<M> {
    /// Gets the underlying value held by this registry
    fn get(&self) -> &M;

    /// Sets the underlying value held by this registry
    /// Clears any existing data associated with the previous value
    fn set(&mut self, mappings: M);

    /// Registers what is specified in the given closure into the underlying value
    fn register<F>(&mut self, consumer: F)
    where
        F: FnOnce(&mut M);
}

/// A wrapper around a value which is loaded based on the output from the provided RegistryLoader
///
/// Ported from: org/geysermc/geyser/registry/Registry.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/Registry.java
pub struct Registry<M> {
    /// The underlying mappings held by this registry
    pub(crate) mappings: M,
}

impl<M> Registry<M> {
    /// Creates a new instance of this class with the given input and RegistryLoader
    ///
    /// The input specified is what the registry loader needs to take in
    /// TODO: Wire up when registry system is fully integrated
    #[allow(dead_code)]
    pub fn new<I, L>(input: I, registry_loader: L) -> Self
    where
        L: RegistryLoader<I, M>,
    {
        Self {
            mappings: registry_loader.load(input),
        }
    }
}

impl<M> IRegistry<M> for Registry<M> {
    fn get(&self) -> &M {
        &self.mappings
    }

    fn set(&mut self, mappings: M) {
        self.mappings = mappings;
    }

    fn register<F>(&mut self, consumer: F)
    where
        F: FnOnce(&mut M),
    {
        consumer(&mut self.mappings);
    }
}
