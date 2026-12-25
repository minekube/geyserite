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
    keys: Vec<Arc<str>>,
    ids: HashMap<Arc<str>, i32>,
}

impl Keys {
    fn push(&mut self, key: &str) {
        let key: Arc<str> = with_namespace(key).into();
        let id = self.keys.len() as i32;
        self.keys.push(key.clone());
        match self.ids.entry(key) {
            Entry::Vacant(entry) => {
                entry.insert(id);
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
        self.keys.get(usize::try_from(id).ok()?).map(|key| &**key)
    }

    /// All keys in the order of their ids
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.keys.iter().map(|key| &**key)
    }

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
        self.keys.push(key);
        self.values.push(OnceLock::new());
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
        let entries = (0..).zip(self.keys.keys()).zip(&self.values);
        entries.filter_map(|((id, key), value)| Some((id, key, value.get()?)))
    }
}

impl<'a, T> FromIterator<(&'a str, T)> for JavaRegistry<T> {
    fn from_iter<I: IntoIterator<Item = (&'a str, T)>>(entries: I) -> Self {
        let mut registry = Self::default();
        for (key, value) in entries {
            registry.keys.push(key);
            registry.values.push(OnceLock::from(value));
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
    fn a_key_that_comes_twice_belongs_to_the_first_entry() {
        let registry: JavaRegistry<i32> = [("a", 1), ("a", 2), ("b", 3)].into_iter().collect();
        assert_eq!((registry.id("a"), registry.id("b")), (Some(0), Some(2)));
        assert_eq!(registry.get(1), Some(&2));
    }
}
