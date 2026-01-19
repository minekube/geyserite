//! List-based registry implementation
//!
//! Ported from: org/geysermc/geyser/registry/ListRegistry.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/ListRegistry.java
//!
//! # Usage Status
//!
//! This registry type provides index-based access to ordered collections.
//! It is used in Java Geyser for registries where integer indices are the primary key
//! (e.g., block state IDs, item IDs).
//!
//! Currently not actively used in the Rust port - most registries use HashMap-based
//! lookups. This implementation is ready for use when index-based access is needed.

#![allow(dead_code)]

use super::registry::Registry;
use crate::registry::loader::RegistryLoader;

/// A registry backed by a List for index-based access
///
/// Ported from: org/geysermc/geyser/registry/ListRegistry.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/ListRegistry.java
pub struct ListRegistry<M> {
    base: Registry<Vec<M>>,
    frozen: bool,
}

impl<M> ListRegistry<M> {
    /// Creates a new instance with the given input and RegistryLoader
    fn new<I, L>(input: I, registry_loader: L) -> Self
    where
        L: RegistryLoader<I, Vec<M>>,
    {
        Self {
            base: Registry::new(input, registry_loader),
            frozen: false,
        }
    }

    /// Returns the value registered by the given index
    pub fn get(&self, index: usize) -> Option<&M> {
        self.base.mappings.get(index)
    }

    /// Returns the value registered by the given index or the default value if None
    pub fn get_or_default(&self, index: usize, default_value: M) -> M
    where
        M: Clone,
    {
        self.get(index).cloned().unwrap_or(default_value)
    }

    /// Registers a new value into this registry with the given index
    ///
    /// # Panics
    /// Panics if the registry is frozen or if the index is out of bounds
    pub fn register(&mut self, index: usize, value: M) -> Option<M> {
        if self.frozen {
            panic!("Registry should not be modified after frozen!");
        }
        if index >= self.base.mappings.len() {
            return None;
        }
        Some(std::mem::replace(&mut self.base.mappings[index], value))
    }

    /// Registers a new value into this registry with the given index, even if this value
    /// would normally be outside the range of a list
    ///
    /// # Panics
    /// Panics if the registry is frozen
    pub fn register_with_any_index(&mut self, index: usize, value: M, default_value: M) -> Option<M>
    where
        M: Clone,
    {
        if self.frozen {
            panic!("Registry should not be modified after frozen!");
        }
        if self.base.mappings.len() <= index {
            // Extend the list with default values up to the index
            let extend_count = index - self.base.mappings.len() + 1;
            self.base.mappings.extend(std::iter::repeat(default_value).take(extend_count));
        }
        Some(std::mem::replace(&mut self.base.mappings[index], value))
    }

    /// Mark this registry as unsuitable for new additions
    /// The backing list will then be optimized for storage (shrink to fit)
    pub fn freeze(&mut self) {
        if !self.frozen {
            self.frozen = true;
            self.base.mappings.shrink_to_fit();
        }
    }

    /// Get the underlying list
    pub fn get_list(&self) -> &Vec<M> {
        &self.base.mappings
    }

    /// Creates a new list registry with the given RegistryLoader
    /// The input type is not specified here, meaning the loader return type is either
    /// predefined, or the registry is populated at a later point
    pub fn create<I, L>(registry_loader: L) -> Self
    where
        I: Default,
        L: RegistryLoader<I, Vec<M>>,
    {
        Self::new(I::default(), registry_loader)
    }

    /// Creates a new list registry with the given RegistryLoader and input
    pub fn create_with_input<I, L>(input: I, registry_loader: L) -> Self
    where
        L: RegistryLoader<I, Vec<M>>,
    {
        Self::new(input, registry_loader)
    }
}
