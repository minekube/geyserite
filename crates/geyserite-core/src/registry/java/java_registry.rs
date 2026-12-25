//! One registry of Java
//!
//! Ported from: org/geysermc/geyser/registry/java/JavaRegistry.java
//! Ported from: org/geysermc/geyser/registry/java/JavaRegistryLookup.java
//! Ported from: org/geysermc/geyser/registry/java/MutableJavaRegistry.java
//! Ported from: org/geysermc/geyser/registry/java/SimpleJavaRegistry.java
//! Ported from: org/geysermc/geyser/registry/java/RegistryEntryData.java
//! Ported from: org/geysermc/geyser/registry/java/RegistryUnit.java

use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::ops::Deref;
use std::sync::{Arc, OnceLock};

use crate::util::minecraft_key::with_namespace;

/// The value of registries where only the ids and the keys matter
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegistryUnit;

/// The keys of a registry in the order of their ids. A key is a text like `minecraft:stone`.
#[derive(Debug, Default)]
pub struct Keys {
    /// Has gaps if a mod chose the ids
    keys: Vec<Option<Arc<str>>>,
    ids: HashMap<Arc<str>, i32>,
}

impl Keys {
    fn insert(&mut self, id: usize, key: &str) {
        let key: Arc<str> = with_namespace(key).into();
        if id >= self.keys.len() {
            self.keys.resize(id + 1, None);
        }
        self.keys[id] = Some(key.clone());
        match self.ids.entry(key) {
            Entry::Vacant(entry) => {
                entry.insert(id as i32);
            }
            // It keeps its place, because the entries after it have the ids that the server means
            Entry::Occupied(entry) => tracing::error!("A registry has {} twice", entry.key()),
        }
    }

    /// The id of an entry. The key may lack the namespace if it is `minecraft`.
    pub fn id(&self, key: &str) -> Option<i32> {
        self.ids.get(&*with_namespace(key)).copied()
    }

    pub fn key(&self, id: i32) -> Option<&str> {
        self.keys.get(usize::try_from(id).ok()?)?.as_deref()
    }

    /// All keys in the order of their ids
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.keys.iter().flatten().map(|key| &**key)
    }

    /// How many ids there are, with the gaps
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }
}

/// The keys of a registry with their values
#[derive(Debug)]
pub struct JavaRegistry<T> {
    keys: Keys,
    /// Empty for an entry that is not read yet or that could not be read
    values: Vec<OnceLock<T>>,
}

impl<T> Default for JavaRegistry<T> {
    fn default() -> Self {
        Self { keys: Keys::default(), values: Vec::new() }
    }
}

impl<T> Deref for JavaRegistry<T> {
    type Target = Keys;

    fn deref(&self) -> &Keys {
        &self.keys
    }
}

impl<T> JavaRegistry<T> {
    /// Adds an entry whose value is not known yet. The values are read once all registries have
    /// their entries, because an entry can mention those of other registries.
    pub(super) fn register(&mut self, key: &str) {
        self.keys.insert(self.values.len(), key);
        self.values.push(OnceLock::new());
    }

    /// Adds an entry with the id that a mod chose for it. Entries that are there already stay.
    pub(super) fn insert(&mut self, id: i32, key: &str, value: T) {
        let Ok(index) = usize::try_from(id) else { return };
        if self.keys.key(id).is_some() {
            return;
        }
        self.keys.insert(index, key);
        self.values.resize_with(self.keys.len(), OnceLock::new);
        self.bind(index, value);
    }

    /// Gives an entry its value, which it keeps
    pub(super) fn bind(&self, id: usize, value: T) {
        // The registry can't have fewer values than keys
        let _ = self.values[id].set(value);
    }

    pub fn get(&self, id: i32) -> Option<&T> {
        self.values.get(usize::try_from(id).ok()?)?.get()
    }

    pub fn get_by_key(&self, key: &str) -> Option<&T> {
        self.get(self.id(key)?)
    }

    /// All entries that have a value, in the order of their ids
    pub fn entries(&self) -> impl Iterator<Item = (i32, &str, &T)> {
        let entries = (0..).zip(&self.keys.keys).zip(&self.values);
        entries.filter_map(|((id, key), value)| Some((id, key.as_deref()?, value.get()?)))
    }
}

impl<'a, T> FromIterator<(&'a str, T)> for JavaRegistry<T> {
    fn from_iter<I: IntoIterator<Item = (&'a str, T)>>(entries: I) -> Self {
        let mut registry = Self::default();
        for (id, (key, value)) in entries.into_iter().enumerate() {
            registry.register(key);
            registry.bind(id, value);
        }
        registry
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_have_an_id_a_key_and_a_value() {
        let registry: JavaRegistry<i32> = [("minecraft:first", 10), ("other:second", 20)].into_iter().collect();
        assert_eq!((registry.get(1), registry.get_by_key("other:second")), (Some(&20), Some(&20)));
        assert_eq!((registry.id("first"), registry.key(1)), (Some(0), Some("other:second")));
        assert_eq!(registry.entries().last(), Some((1, "other:second", &20)));
        assert_eq!(registry.len(), 2);

        assert_eq!((registry.get(2), registry.get(-1), registry.key(-1)), (None, None, None));
        assert_eq!((registry.id("minecraft:second"), registry.get_by_key("third")), (None, None));
    }

    #[test]
    fn values_can_come_later() {
        let mut registry = JavaRegistry::default();
        registry.register("first");
        registry.register("second");
        assert_eq!((registry.id("minecraft:second"), registry.get(1)), (Some(1), None));

        registry.bind(1, "value");
        registry.bind(1, "too late");
        assert_eq!(registry.entries().collect::<Vec<_>>(), [(1, "minecraft:second", &"value")]);
    }

    #[test]
    fn mods_choose_the_ids_of_their_entries() {
        let mut registry: JavaRegistry<i32> = [("first", 1)].into_iter().collect();
        registry.insert(0, "mod:taken", 2);
        registry.insert(-1, "mod:negative", 3);
        registry.insert(3, "mod:last", 4);
        let entries = [(0, "minecraft:first", &1), (3, "mod:last", &4)];
        assert_eq!(registry.entries().collect::<Vec<_>>(), entries);
        assert_eq!(registry.keys().collect::<Vec<_>>(), ["minecraft:first", "mod:last"]);
        assert_eq!((registry.key(2), registry.get(2), registry.len()), (None, None, 4));
    }

    #[test]
    fn a_key_that_comes_twice_belongs_to_the_first_entry() {
        let registry: JavaRegistry<i32> = [("a", 1), ("a", 2), ("b", 3)].into_iter().collect();
        assert_eq!((registry.id("a"), registry.id("b")), (Some(0), Some(2)));
        assert_eq!(registry.get(1), Some(&2));
    }
}
