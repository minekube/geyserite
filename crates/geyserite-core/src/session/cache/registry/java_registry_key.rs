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
        self.entry(registry, object).map(|entry| entry.id).unwrap_or(-1)
    }

    /// Converts a registered key to its network ID, or -1 if it is not registered
    pub fn network_id_from_key(&self, registry: &dyn JavaRegistry<T>, key: &Identifier) -> i32 {
        self.entry_by_key(registry, key)
            .map(|entry| entry.id)
            .unwrap_or(-1)
    }

    /// Converts an object to its registered key, or None if it is not registered
    pub fn key(&self, registry: &dyn JavaRegistry<T>, object: &T) -> Option<Identifier>
    where
        T: PartialEq,
    {
        self.entry(registry, object).map(|entry| entry.key)
    }

    /// Converts a network ID to its registered key, or None if it is not registered
    pub fn key_from_id(&self, registry: &dyn JavaRegistry<T>, network_id: i32) -> Option<Identifier> {
        self.entry_by_id(registry, network_id).map(|entry| entry.key)
    }

    /// Converts a network ID to an object in this registry, or None if it is not registered
    pub fn value(&self, registry: &dyn JavaRegistry<T>, network_id: i32) -> Option<T> {
        self.entry_by_id(registry, network_id).map(|entry| entry.data)
    }

    /// Converts a key to an object in this registry, or None if it is not registered
    pub fn value_from_key(&self, registry: &dyn JavaRegistry<T>, key: &Identifier) -> Option<T> {
        self.entry_by_key(registry, key).map(|entry| entry.data)
    }

    /// Resolves an entry by network ID through this key's lookup strategy.
    fn entry_by_id(
        &self,
        registry: &dyn JavaRegistry<T>,
        network_id: i32,
    ) -> Option<RegistryEntryData<T>> {
        self.lookup.entry_by_id(registry, network_id)
    }

    /// Resolves an entry by registered key through this key's lookup strategy.
    fn entry_by_key(
        &self,
        registry: &dyn JavaRegistry<T>,
        key: &Identifier,
    ) -> Option<RegistryEntryData<T>> {
        self.lookup.entry_by_key(registry, key)
    }

    /// Resolves an entry by value through this key's lookup strategy.
    fn entry(&self, registry: &dyn JavaRegistry<T>, object: &T) -> Option<RegistryEntryData<T>>
    where
        T: PartialEq,
    {
        self.lookup.entry(registry, object)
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
        self.registry_key == other.registry_key && Arc::ptr_eq(&self.lookup, &other.lookup)
    }
}

impl<T> Eq for JavaRegistryKey<T> where T: Clone + Send + Sync {}

impl<T> std::hash::Hash for JavaRegistryKey<T>
where
    T: Clone + Send + Sync,
{
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.registry_key.hash(state);
        std::ptr::hash(Arc::as_ptr(&self.lookup), state);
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
    ) -> Option<RegistryEntryData<T>>
    where
        T: PartialEq;
}

/// Data-driven registry lookup.
///
/// Ported from `JavaRegistries.RegistryCacheLookup`: Java obtains the matching
/// `JavaRegistry<T>` from `JavaRegistryProvider.registry(registryKey)` and delegates the three
/// lookup forms to it. Rust's object-safe registry API receives that already-resolved, typed
/// registry directly, so the delegation below is equivalent without erasing `T`.
pub struct RegistryCacheLookup;

impl<T> RegistryLookup<T> for RegistryCacheLookup
where
    T: Clone + Send + Sync,
{
    fn entry_by_id(
        &self,
        registry: &dyn JavaRegistry<T>,
        network_id: i32,
    ) -> Option<RegistryEntryData<T>> {
        registry.entry_by_id(network_id)
    }

    fn entry_by_key(
        &self,
        registry: &dyn JavaRegistry<T>,
        key: &Identifier,
    ) -> Option<RegistryEntryData<T>> {
        registry.entry_by_key(key)
    }

    fn entry(
        &self,
        registry: &dyn JavaRegistry<T>,
        object: &T,
    ) -> Option<RegistryEntryData<T>>
    where
        T: PartialEq,
    {
        registry.entry_by_value(object)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::cache::registry::SimpleJavaRegistry;

    fn identifier(value: &str) -> Identifier {
        Identifier::parse(value).expect("test identifier must be valid")
    }

    fn registry_key(lookup: Arc<dyn RegistryLookup<String>>) -> JavaRegistryKey<String> {
        JavaRegistryKey::new(identifier("minecraft:test_registry"), lookup)
    }

    fn registry() -> SimpleJavaRegistry<String> {
        let mut registry = SimpleJavaRegistry::new();
        registry.reset(vec![
            RegistryEntryData::new(0, identifier("minecraft:apple"), "apple".to_string()),
            RegistryEntryData::new(1, identifier("minecraft:carrot"), "carrot".to_string()),
        ]);
        registry
    }

    #[test]
    fn registry_cache_lookup_resolves_by_id_key_and_value() {
        let registry = registry();
        let key = registry_key(Arc::new(RegistryCacheLookup));
        let carrot = identifier("minecraft:carrot");

        assert_eq!(key.key_from_id(&registry, 1), Some(carrot.clone()));
        assert_eq!(key.value(&registry, 0), Some("apple".to_string()));
        assert_eq!(key.network_id_from_key(&registry, &carrot), 1);
        assert_eq!(
            key.key(&registry, &"apple".to_string()),
            Some(identifier("minecraft:apple"))
        );
        assert_eq!(key.network_id(&registry, &"carrot".to_string()), 1);
        assert_eq!(key.value_from_key(&registry, &carrot), Some("carrot".to_string()));
    }

    #[test]
    fn registry_cache_lookup_preserves_missing_entry_sentinels() {
        let registry = registry();
        let key = registry_key(Arc::new(RegistryCacheLookup));
        let missing = identifier("minecraft:missing");

        assert_eq!(key.key_from_id(&registry, -1), None);
        assert_eq!(key.value(&registry, 99), None);
        assert_eq!(key.network_id_from_key(&registry, &missing), -1);
        assert_eq!(key.value_from_key(&registry, &missing), None);
        assert_eq!(key.key(&registry, &"missing".to_string()), None);
        assert_eq!(key.network_id(&registry, &"missing".to_string()), -1);
    }

    #[test]
    fn registry_keys_are_identity_safe_and_statically_typed() {
        let lookup: Arc<dyn RegistryLookup<String>> = Arc::new(RegistryCacheLookup);
        let key = registry_key(lookup.clone());
        let same_registry_key = registry_key(lookup);
        let distinct_registry_key = registry_key(Arc::new(RegistryCacheLookup));

        // Clones preserve the one canonical registry-key identity. A separately-created key with
        // the same identifier is not interchangeable, matching Java's reference-keyed cache.
        assert_eq!(key, same_registry_key);
        assert_ne!(key, distinct_registry_key);

        // `JavaRegistryKey<String>` only accepts `JavaRegistry<String>` at compile time; a
        // registry holding another value type cannot be supplied to these lookup methods.
        assert_eq!(key.network_id(&registry(), &"apple".to_string()), 0);
    }
}
