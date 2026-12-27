//! Registry system - manages all protocol mappings
//!
//! Ported from: org/geysermc/geyser/registry/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/registry
//!
//! The registry system stores mappings between Java and Bedrock:
//! - Block IDs and states
//! - Item IDs
//! - Entity types
//! - Sounds and particles
//! - Biomes
//! - Recipes
//!
//! ## Registry Types
//!
//! - `MappedRegistry<K, V>`: Key-value mapping registry
//! - `VersionedRegistry<T>`: Protocol version-specific registry

mod bedrock_blocks;
pub(crate) mod bedrock_items;
mod biome;
mod block;
pub mod custom_types;
mod effect;
mod item;
pub mod java;
pub mod loader;
pub mod mappings;
mod particle;
pub mod populator;
mod registries;
mod sound;
pub mod r#type;
mod types;

pub use bedrock_blocks::{BedrockBlock, BedrockBlockStates, BlockMappings, CustomBlockStates};
pub use biome::{vanilla_biomes, BiomeIdentifiers};
pub use block::{BlockRegistries, DEFAULT_BEDROCK_PROTOCOL};
pub use populator::BlockRegistryPopulator;
pub use effect::sound_level_event;
pub use bedrock_items::{ItemMapping, ItemMappings, ItemPackets};
pub use item::ItemRegistries;
pub use particle::particle_mapping;
pub use registries::{Registries, ResourcePackRegistry};
pub use sound::SoundRegistries;
pub use types::*;

use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;

use parking_lot::RwLock;

/// Trait for all registries
pub trait Registry {
    /// Load the registry data
    fn load(&self);

    /// Check if the registry is loaded
    fn is_loaded(&self) -> bool;
}

/// A simple key-value mapping registry
///
/// Based on Java's SimpleMappedRegistry
pub struct MappedRegistry<K: Eq + Hash, V> {
    data: RwLock<HashMap<K, V>>,
    loaded: RwLock<bool>,
}

impl<K: Eq + Hash, V> MappedRegistry<K, V> {
    /// Create a new empty mapped registry
    pub fn new() -> Self {
        Self {
            data: RwLock::new(HashMap::new()),
            loaded: RwLock::new(false),
        }
    }

    /// Create a mapped registry with initial data
    pub fn with_data(data: HashMap<K, V>) -> Self {
        Self {
            data: RwLock::new(data),
            loaded: RwLock::new(true),
        }
    }

    /// Get a value by key
    pub fn get(&self, key: &K) -> Option<V>
    where
        V: Clone,
    {
        self.data.read().get(key).cloned()
    }

    /// Check if a key exists
    pub fn contains(&self, key: &K) -> bool {
        self.data.read().contains_key(key)
    }

    /// Insert a key-value pair
    pub fn insert(&self, key: K, value: V) -> Option<V> {
        self.data.write().insert(key, value)
    }

    /// Register a key-value pair (alias for insert)
    pub fn register(&self, key: K, value: V) {
        self.data.write().insert(key, value);
    }

    /// Get the number of entries
    pub fn len(&self) -> usize {
        self.data.read().len()
    }

    /// Check if empty
    pub fn is_empty(&self) -> bool {
        self.data.read().is_empty()
    }

    /// Set the data directly
    pub fn set_data(&self, data: HashMap<K, V>) {
        *self.data.write() = data;
        *self.loaded.write() = true;
    }

    /// Iterate over all keys
    pub fn iter_keys(&self) -> Vec<K>
    where
        K: Clone,
    {
        self.data.read().keys().cloned().collect()
    }
}

impl<K: Eq + Hash, V> Default for MappedRegistry<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Eq + Hash, V> Registry for MappedRegistry<K, V> {
    fn load(&self) {
        *self.loaded.write() = true;
    }

    fn is_loaded(&self) -> bool {
        *self.loaded.read()
    }
}

/// A list-based registry with index lookup
///
/// Based on Java's ListRegistry
pub struct ListRegistry<T> {
    data: RwLock<Vec<T>>,
    loaded: RwLock<bool>,
}

impl<T> ListRegistry<T> {
    /// Create a new empty list registry
    pub fn new() -> Self {
        Self {
            data: RwLock::new(Vec::new()),
            loaded: RwLock::new(false),
        }
    }

    /// Create a list registry with initial data
    pub fn with_data(data: Vec<T>) -> Self {
        Self {
            data: RwLock::new(data),
            loaded: RwLock::new(true),
        }
    }

    /// Get a value by index
    pub fn get(&self, index: usize) -> Option<T>
    where
        T: Clone,
    {
        self.data.read().get(index).cloned()
    }

    /// Push a value
    pub fn push(&self, value: T) {
        self.data.write().push(value);
    }

    /// Get the number of entries
    pub fn len(&self) -> usize {
        self.data.read().len()
    }

    /// Check if empty
    pub fn is_empty(&self) -> bool {
        self.data.read().is_empty()
    }

    /// Set the data directly
    pub fn set_data(&self, data: Vec<T>) {
        *self.data.write() = data;
        *self.loaded.write() = true;
    }
}

impl<T> Default for ListRegistry<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Registry for ListRegistry<T> {
    fn load(&self) {
        *self.loaded.write() = true;
    }

    fn is_loaded(&self) -> bool {
        *self.loaded.read()
    }
}

/// A protocol version-specific registry
///
/// Based on Java's VersionedRegistry
/// Stores different data for different protocol versions.
pub struct VersionedRegistry<T> {
    /// Map of protocol version to data
    versions: RwLock<BTreeMap<i32, T>>,
    loaded: RwLock<bool>,
}

impl<T> VersionedRegistry<T> {
    /// Create a new empty versioned registry
    pub fn new() -> Self {
        Self {
            versions: RwLock::new(BTreeMap::new()),
            loaded: RwLock::new(false),
        }
    }

    /// The data of the newest version at or below the given one
    ///
    /// Ported from: `VersionedRegistry.forVersion`
    pub fn get(&self, version: i32) -> Option<T>
    where
        T: Clone,
    {
        self.versions.read().range(..=version).next_back().map(|(_, data)| data.clone())
    }

    /// Insert data for a protocol version
    pub fn insert(&self, version: i32, data: T) -> Option<T> {
        self.versions.write().insert(version, data)
    }

    /// Register data for a protocol version (alias for insert)
    pub fn register(&self, version: i32, data: T) {
        self.versions.write().insert(version, data);
    }

    /// Check if a version exists
    pub fn contains(&self, version: i32) -> bool {
        self.versions.read().contains_key(&version)
    }

    /// Get all supported versions
    pub fn versions(&self) -> Vec<i32> {
        self.versions.read().keys().copied().collect()
    }
}

impl<T> Default for VersionedRegistry<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Registry for VersionedRegistry<T> {
    fn load(&self) {
        *self.loaded.write() = true;
    }

    fn is_loaded(&self) -> bool {
        *self.loaded.read()
    }
}
