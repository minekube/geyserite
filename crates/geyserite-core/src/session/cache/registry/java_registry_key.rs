//! Java registry key and lookup system
//!
//! Ported from: org/geysermc/geyser/session/cache/registry/JavaRegistryKey.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/registry/JavaRegistryKey.java

use geyserite_api::util::Identifier;
use std::fmt;
use std::sync::Arc;

use super::{JavaRegistry, RegistryEntryData};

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
pub struct JavaRegistryKey<T>
where
    T: Clone + Send + Sync,
{
    /// The registry key, as it appears on Java (e.g., "minecraft:dimension_type")
    pub registry_key: Identifier,
    /// Lookup implementation that converts objects to/from network IDs and keys
    pub lookup: Arc<dyn RegistryLookup<T>>,
}

impl<T> JavaRegistryKey<T>
where
    T: Clone + Send + Sync,
{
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
    pub fn network_id(&self, registry: &dyn JavaRegistry<T>, object: &T) -> i32
    where
        T: PartialEq,
    {
        registry.by_value(object)
    }

    /// Converts a registered key to its network ID, or -1 if it is not registered
    pub fn network_id_from_key(&self, registry: &dyn JavaRegistry<T>, key: &Identifier) -> i32 {
        registry.entry_by_key(key).map(|e| e.id).unwrap_or(-1)
    }

    /// Converts an object to its registered key, or None if it is not registered
    pub fn key(&self, registry: &dyn JavaRegistry<T>, object: &T) -> Option<Identifier>
    where
        T: PartialEq,
    {
        registry.entry_by_value(object).map(|e| e.key)
    }

    /// Converts a network ID to its registered key, or None if it is not registered
    pub fn key_from_id(&self, registry: &dyn JavaRegistry<T>, network_id: i32) -> Option<Identifier> {
        registry.entry_by_id(network_id).map(|e| e.key)
    }

    /// Converts a network ID to an object in this registry, or None if it is not registered
    pub fn value(&self, registry: &dyn JavaRegistry<T>, network_id: i32) -> Option<T> {
        registry.by_id(network_id)
    }

    /// Converts a key to an object in this registry, or None if it is not registered
    pub fn value_from_key(&self, registry: &dyn JavaRegistry<T>, key: &Identifier) -> Option<T> {
        registry.by_key(key)
    }
}

impl<T> fmt::Debug for JavaRegistryKey<T>
where
    T: Clone + Send + Sync,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "JavaRegistryKey({})", self.registry_key)
    }
}

impl<T> fmt::Display for JavaRegistryKey<T>
where
    T: Clone + Send + Sync,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Java registry: {}", self.registry_key)
    }
}

impl<T> PartialEq for JavaRegistryKey<T>
where
    T: Clone + Send + Sync,
{
    fn eq(&self, other: &Self) -> bool {
        self.registry_key == other.registry_key
    }
}

impl<T> Eq for JavaRegistryKey<T> where T: Clone + Send + Sync {}

impl<T> std::hash::Hash for JavaRegistryKey<T>
where
    T: Clone + Send + Sync,
{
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

/// A [`RegistryLookup`] for registries that don't have a real [`JavaRegistryProvider`]
/// implementation backing them yet.
///
/// [`JavaRegistryKey<T>`] requires *some* lookup to exist so `GeyserHolderSet<T>` can carry a
/// registry reference (see e.g. `Enchantment::read`, which needs `JavaRegistryKey<Item>` and
/// `JavaRegistryKey<Enchantment>` purely to construct the `supported_items`/`exclusive_set`
/// holder sets). Java resolves those holder sets against a live `RegistryCache` implementing
/// `JavaRegistryProvider` (`GeyserHolderSet.resolve`/`resolveRaw`, see
/// `session/cache/tags/GeyserHolderSet.java`), and the live `crate::item::Item` registry
/// (`Registries.JAVA_ITEMS`, a hardcoded lookup in Java).
///
/// Neither of those exist on the Rust side yet: `RegistryCache`
/// (`session/cache/registry_cache.rs`) does not implement `JavaRegistryProvider`, and
/// `GeyserHolderSet` has no `resolve`/`resolve_raw` methods. Until that infrastructure is
/// ported, this lookup always returns `None` - it does not change what data is captured (the
/// raw network IDs / tag identifiers inside `GeyserHolderSet` are still read correctly), it
/// only means nothing can yet turn those IDs back into concrete `Item`/`Enchantment` values.
/// `[JavaRegistry]` is object-safe, so the same zero-sized type works for every `T`.
///
/// [`JavaRegistryProvider`]: super::JavaRegistryProvider
pub struct UnresolvedRegistryLookup;

impl<T> RegistryLookup<T> for UnresolvedRegistryLookup
where
    T: Clone + Send + Sync,
{
    fn entry_by_id(
        &self,
        _registry: &dyn JavaRegistry<T>,
        _network_id: i32,
    ) -> Option<RegistryEntryData<T>> {
        None
    }

    fn entry_by_key(
        &self,
        _registry: &dyn JavaRegistry<T>,
        _key: &Identifier,
    ) -> Option<RegistryEntryData<T>> {
        None
    }

    fn entry(&self, _registry: &dyn JavaRegistry<T>, _object: &T) -> Option<RegistryEntryData<T>> {
        None
    }
}
