//! Java registry trait
//!
//! Ported from: org/geysermc/geyser/session/cache/registry/JavaRegistry.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/registry/JavaRegistry.java

use geyserite_api::util::Identifier;

use super::RegistryEntryData;

/// A wrapper for a list, holding Java registry values
pub trait JavaRegistry<T>: Send + Sync {
    /// Looks up a registry entry by its ID. The object can be null, or not present.
    fn by_id(&self, id: i32) -> Option<T>
    where
        T: Clone,
    {
        self.entry_by_id(id).map(|e| e.data)
    }

    /// Looks up a registry entry by its ID, and returns it wrapped in RegistryEntryData
    /// so that its registered key is also known. The object can be null, or not present.
    fn entry_by_id(&self, id: i32) -> Option<RegistryEntryData<T>>
    where
        T: Clone,
    {
        let entries = self.entries();
        if id < 0 || id as usize >= entries.len() {
            return None;
        }
        Some(entries[id as usize].clone())
    }

    /// Looks up a registry entry by its key. The object can be null, or not present.
    fn by_key(&self, key: &Identifier) -> Option<T>
    where
        T: Clone,
    {
        self.entry_by_key(key).map(|e| e.data)
    }

    /// Looks up a registry entry by its key, and returns it wrapped in RegistryEntryData.
    /// The object can be null, or not present.
    fn entry_by_key(&self, key: &Identifier) -> Option<RegistryEntryData<T>>
    where
        T: Clone,
    {
        self.entries()
            .iter()
            .find(|entry| &entry.key == key)
            .cloned()
    }

    /// Reverse looks-up an object to return its network ID, or -1.
    fn by_value(&self, value: &T) -> i32
    where
        T: Clone + PartialEq,
    {
        self.entry_by_value(value).map(|e| e.id).unwrap_or(-1)
    }

    /// Reverse looks-up an object to return it wrapped in RegistryEntryData, or None.
    fn entry_by_value(&self, value: &T) -> Option<RegistryEntryData<T>>
    where
        T: Clone + PartialEq,
    {
        self.entries()
            .iter()
            .find(|entry| &entry.data == value)
            .cloned()
    }

    /// All keys of this registry, as a list.
    fn keys(&self) -> Vec<Identifier>
    where
        T: Clone,
    {
        self.entries().iter().map(|e| e.key.clone()).collect()
    }

    /// All values of this registry, as a list.
    fn values(&self) -> Vec<T>
    where
        T: Clone,
    {
        self.entries().iter().map(|e| e.data.clone()).collect()
    }

    /// The amount of values registered in this registry.
    fn size(&self) -> usize {
        self.entries().len()
    }

    /// All entries of this registry, as a list.
    fn entries(&self) -> &[RegistryEntryData<T>];
}
