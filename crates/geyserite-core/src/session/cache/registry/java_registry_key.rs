//! Java registry key and lookup system
//!
//! Ported from: org/geysermc/geyser/session/cache/registry/JavaRegistryKey.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/registry/JavaRegistryKey.java

use geyserite_api::util::Identifier;
use std::fmt;
use std::sync::Arc;

use super::{JavaRegistryProvider, RegistryEntryData};
use crate::session::GeyserSession;

/// Defines a Java registry, which can be hardcoded or data-driven.
///
/// This class doesn't store registry contents itself, that is handled by RegistryCache
/// in the case of data-driven registries and other classes in the case of hardcoded registries.
///
/// This class is used when, for a Java registry, data-driven objects and/or tags need to be loaded.
/// Only one instance of this class should be created for each Java registry.
///
/// This class has a few handy utility methods to convert between the various representations of
/// an object in a registry (network ID, resource location/key, value).
///
/// Note: Equality and hashing are based only on the registry_key field, not the lookup implementation.
#[derive(Clone)]
pub struct JavaRegistryKey<T> {
    /// The registry key, as it appears on Java (e.g., "minecraft:dimension_type")
    pub registry_key: Identifier,
    /// Lookup implementation that converts objects to/from network IDs and keys
    pub lookup: Arc<dyn RegistryLookup<T>>,
}

impl<T> JavaRegistryKey<T> {
    /// Create a new registry key
    pub fn new(registry_key: Identifier, lookup: Arc<dyn RegistryLookup<T>>) -> Self {
        Self {
            registry_key,
            lookup,
        }
    }

    /// Create a new registry key from a boxed lookup (converts to Arc)
    pub fn from_box(registry_key: Identifier, lookup: Box<dyn RegistryLookup<T>>) -> Self {
        Self {
            registry_key,
            lookup: lookup.into(),
        }
    }

    /// Converts an object to its network ID, or -1 if it is not registered
    pub fn network_id_from_session(&self, session: &GeyserSession, object: &T) -> i32 {
        self.network_id(session.registry_cache(), object)
    }

    /// Converts an object to its network ID, or -1 if it is not registered
    pub fn network_id<P: JavaRegistryProvider>(&self, registries: &P, object: &T) -> i32 {
        self.entry(registries, object)
            .map(|e| e.id)
            .unwrap_or(-1)
    }

    /// Converts a registered key to its network ID, or -1 if it is not registered
    pub fn network_id_from_key_session(&self, session: &GeyserSession, key: &Identifier) -> i32 {
        self.network_id_from_key(session.registry_cache(), key)
    }

    /// Converts a registered key to its network ID, or -1 if it is not registered
    pub fn network_id_from_key<P: JavaRegistryProvider>(&self, registries: &P, key: &Identifier) -> i32 {
        self.entry_by_key(registries, key)
            .map(|e| e.id)
            .unwrap_or(-1)
    }

    /// Converts an object to its registered key, or None if it is not registered
    pub fn key_from_session(&self, session: &GeyserSession, object: &T) -> Option<Identifier> {
        self.key(session.registry_cache(), object)
    }

    /// Converts an object to its registered key, or None if it is not registered
    pub fn key<P: JavaRegistryProvider>(&self, registries: &P, object: &T) -> Option<Identifier> {
        self.entry(registries, object).map(|e| e.key.clone())
    }

    /// Converts a network ID to its registered key, or None if it is not registered
    pub fn key_from_id_session(&self, session: &GeyserSession, network_id: i32) -> Option<Identifier> {
        self.key_from_id(session.registry_cache(), network_id)
    }

    /// Converts a network ID to its registered key, or None if it is not registered
    pub fn key_from_id<P: JavaRegistryProvider>(&self, registries: &P, network_id: i32) -> Option<Identifier> {
        self.entry_by_id(registries, network_id).map(|e| e.key.clone())
    }

    /// Converts a network ID to an object in this registry, or None if it is not registered
    pub fn value_from_session(&self, session: &GeyserSession, network_id: i32) -> Option<T>
    where
        T: Clone,
    {
        self.value(session.registry_cache(), network_id)
    }

    /// Converts a network ID to an object in this registry, or None if it is not registered
    pub fn value<P: JavaRegistryProvider>(&self, registries: &P, network_id: i32) -> Option<T>
    where
        T: Clone,
    {
        self.entry_by_id(registries, network_id).map(|e| e.data.clone())
    }

    /// Converts a key to an object in this registry, or None if it is not registered
    pub fn value_from_key_session(&self, session: &GeyserSession, key: &Identifier) -> Option<T>
    where
        T: Clone,
    {
        self.value_from_key(session.registry_cache(), key)
    }

    /// Converts a key to an object in this registry, or None if it is not registered
    pub fn value_from_key<P: JavaRegistryProvider>(&self, registries: &P, key: &Identifier) -> Option<T>
    where
        T: Clone,
    {
        self.entry_by_key(registries, key).map(|e| e.data.clone())
    }

    fn entry<P: JavaRegistryProvider>(&self, registries: &P, object: &T) -> Option<RegistryEntryData<T>>
    where
        T: Clone,
    {
        self.lookup.entry(registries, self, object)
    }

    fn entry_by_id<P: JavaRegistryProvider>(&self, registries: &P, network_id: i32) -> Option<RegistryEntryData<T>>
    where
        T: Clone,
    {
        self.lookup.entry_by_id(registries, self, network_id)
    }

    fn entry_by_key<P: JavaRegistryProvider>(&self, registries: &P, key: &Identifier) -> Option<RegistryEntryData<T>>
    where
        T: Clone,
    {
        self.lookup.entry_by_key(registries, self, key)
    }
}

impl<T> fmt::Debug for JavaRegistryKey<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "JavaRegistryKey({})", self.registry_key)
    }
}

impl<T> fmt::Display for JavaRegistryKey<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Java registry: {}", self.registry_key)
    }
}

impl<T> PartialEq for JavaRegistryKey<T> {
    fn eq(&self, other: &Self) -> bool {
        self.registry_key == other.registry_key
    }
}

impl<T> Eq for JavaRegistryKey<T> {}

impl<T> std::hash::Hash for JavaRegistryKey<T> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.registry_key.hash(state);
    }
}

/// Implementations should look up an element in the given registry by its value, network ID, or registered key.
/// Return None if it does not exist.
///
/// Note: In Rust, we pass the registry directly rather than a provider to keep the trait object-safe.
pub trait RegistryLookup<T>: Send + Sync
where
    T: Clone + Send + Sync,
{
    /// Look up an entry by its network ID in the given Java registry
    fn entry_by_id(
        &self,
        registry: &dyn JavaRegistry<T>,
        network_id: i32,
    ) -> Option<RegistryEntryData<T>>;

    /// Look up an entry by its key in the given Java registry
    fn entry_by_key(
        &self,
        registry: &dyn JavaRegistry<T>,
        key: &Identifier,
    ) -> Option<RegistryEntryData<T>>;

    /// Look up an entry by its value object in the given Java registry
    fn entry(
        &self,
        registry: &dyn JavaRegistry<T>,
        object: &T,
    ) -> Option<RegistryEntryData<T>>;
}
