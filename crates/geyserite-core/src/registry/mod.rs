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
//! - `ListRegistry<T>`: List-based registry with index lookup
//! - `VersionedRegistry<T>`: Protocol version-specific registry

mod biome;
mod block;
pub mod custom_types;
mod effect;
mod item;
mod list_registry;
pub mod loader;
pub mod mappings;
mod particle;
pub mod populator;
mod registries;
mod registry;
mod sound;
pub mod r#type;
mod types;

pub use biome::{BiomeIdentifiers, BiomeDefinitions};
pub use block::{BlockRegistries, DEFAULT_BEDROCK_PROTOCOL};
pub use populator::BlockRegistryPopulator;
pub use effect::sound_level_event;
pub use item::ItemRegistries;
pub use particle::ParticleRegistries;
pub use registries::Registries;
pub use sound::SoundRegistries;
pub use types::*;

use std::collections::HashMap;
use std::hash::Hash;

use parking_lot::RwLock;

/// Trait for all registries
pub trait Registry {
    /// Load the registry data
    fn load(&self);

    /// Check if the registry is loaded
    fn is_loaded(&self) -> bool;
}

/// Some of the Java block states, as one bit for each
#[derive(Default)]
pub struct StateSet(RwLock<Vec<u64>>);

impl StateSet {
    pub const fn new() -> Self {
        Self(RwLock::new(Vec::new()))
    }

    pub fn insert(&self, java_id: i32) {
        let Ok(java_id) = usize::try_from(java_id) else { return };
        let mut words = self.0.write();
        if words.len() <= java_id / 64 {
            words.resize(java_id / 64 + 1, 0);
        }
        words[java_id / 64] |= 1 << (java_id % 64);
    }

    pub fn contains(&self, java_id: i32) -> bool {
        let Ok(java_id) = usize::try_from(java_id) else { return false };
        self.0.read().get(java_id / 64).is_some_and(|word| word >> (java_id % 64) & 1 == 1)
    }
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
    versions: RwLock<HashMap<i32, T>>,
    loaded: RwLock<bool>,
}

impl<T> VersionedRegistry<T> {
    /// Create a new empty versioned registry
    pub fn new() -> Self {
        Self {
            versions: RwLock::new(HashMap::new()),
            loaded: RwLock::new(false),
        }
    }

    /// Get data for a specific protocol version
    pub fn get(&self, version: i32) -> Option<T>
    where
        T: Clone,
    {
        self.versions.read().get(&version).cloned()
    }

    /// Get data for a version, falling back to nearest lower version
    pub fn get_or_lower(&self, version: i32) -> Option<T>
    where
        T: Clone,
    {
        let versions = self.versions.read();

        // Try exact match first
        if let Some(data) = versions.get(&version) {
            return Some(data.clone());
        }

        // Find nearest lower version
        let mut best_version = None;
        for &v in versions.keys() {
            if v <= version && (best_version.is_none() || v > best_version.unwrap()) {
                best_version = Some(v);
            }
        }

        best_version.and_then(|v| versions.get(&v).cloned())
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
