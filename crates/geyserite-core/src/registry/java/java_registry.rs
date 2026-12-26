//! One registry of Java
//!
//! Ported from: org/geysermc/geyser/registry/java/JavaRegistry.java
//! Ported from: org/geysermc/geyser/registry/java/JavaRegistryLookup.java
//! Ported from: org/geysermc/geyser/registry/java/MutableJavaRegistry.java
//! Ported from: org/geysermc/geyser/registry/java/SimpleJavaRegistry.java
//! Ported from: org/geysermc/geyser/registry/java/RegistryEntryData.java
//! Ported from: org/geysermc/geyser/registry/java/RegistryUnit.java

use std::borrow::Cow;
use std::ops::Deref;
use std::sync::OnceLock;

use crate::util::minecraft_key::with_namespace;

/// The value of registries where only the ids and the keys matter
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegistryUnit;

/// The keys of a registry in the order of their ids. A key is a text like `minecraft:stone`.
#[derive(Debug, Default)]
pub struct Keys {
    /// Has gaps if a mod chose the ids
    keys: Vec<Option<Cow<'static, str>>>,
    /// The ids in the order of the texts, to find one by its key
    by_key: Vec<u32>,
}

impl Keys {
    /// Adds entries after the last one. They are only sorted once, as a server can send very many.
    fn extend(&mut self, keys: impl IntoIterator<Item = impl Into<Cow<'static, str>>>) {
        let start = self.keys.len();
        self.keys.extend(keys.into_iter().map(|key| Some(with_namespace(key))));
        self.by_key.extend(start as u32..self.keys.len() as u32);
        let keys = &self.keys;
        let key = |id: u32| keys[id as usize].as_deref();
        self.by_key.sort_unstable_by_key(|id| (key(*id), *id));
        self.by_key.dedup_by(|id, first| {
            let twice = key(*id) == key(*first);
            if twice {
                // It keeps its place, because the entries after it have the ids that the server means
                tracing::error!("A registry has {} twice", key(*id).unwrap_or_default());
            }
            twice
        });
    }

    fn insert(&mut self, id: usize, key: impl Into<Cow<'static, str>>) {
        let key = with_namespace(key);
        match self.find(&key) {
            Err(place) => self.by_key.insert(place, id as u32),
            Ok(_) => tracing::error!("A registry has {key} twice"),
        }
        if id >= self.keys.len() {
            self.keys.resize(id + 1, None);
        }
        self.keys[id] = Some(key);
    }

    /// Where a key is in `by_key`, or where it belongs
    fn find(&self, key: &str) -> Result<usize, usize> {
        self.by_key.binary_search_by_key(&Some(key), |id| self.keys[*id as usize].as_deref())
    }

    /// The id of an entry. The key may lack the namespace if it is `minecraft`.
    pub fn id(&self, key: &str) -> Option<i32> {
        let place = self.find(&with_namespace(key)).ok()?;
        Some(self.by_key[place] as i32)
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
    /// Gives back what the lists have to spare, once nothing is added anymore
    pub(super) fn shrink_to_fit(&mut self) {
        self.keys.keys.shrink_to_fit();
        self.keys.by_key.shrink_to_fit();
        self.values.shrink_to_fit();
    }

    /// Adds entries whose values are not known yet. The values are read once all registries have
    /// their entries, because an entry can mention those of other registries.
    pub(super) fn register(&mut self, keys: impl IntoIterator<Item = impl Into<Cow<'static, str>>>) {
        self.keys.extend(keys);
        self.values.resize_with(self.keys.len(), OnceLock::new);
    }

    /// Adds an entry with the id that a mod chose for it. Entries that are there already stay.
    pub(super) fn insert(&mut self, id: i32, key: impl Into<Cow<'static, str>>, value: T) {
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

impl<T> FromIterator<(&'static str, T)> for JavaRegistry<T> {
    fn from_iter<I: IntoIterator<Item = (&'static str, T)>>(entries: I) -> Self {
        let (keys, values): (Vec<_>, _) = entries.into_iter().map(|(key, value)| (key, OnceLock::from(value))).unzip();
        let mut registry = Self { keys: Keys::default(), values };
        registry.keys.extend(keys);
        registry.shrink_to_fit();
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
        registry.register(["first", "second"]);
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

    #[test]
    fn a_server_can_send_very_many_entries() {
        const MANY: usize = 300_000;
        let key = |id: usize| format!("other:{:06}", MANY - id);
        let mut registry = JavaRegistry::<()>::default();
        let started = std::time::Instant::now();
        registry.register((0..MANY).map(key).chain([key(0), "last".to_owned()]));
        // If each of them moved the ones before it, it would take a minute
        assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());

        assert_eq!([0, 1, MANY - 1].map(|id| registry.id(&key(id))), [0, 1, MANY as i32 - 1].map(Some));
        assert_eq!((registry.id("last"), registry.len()), (Some(MANY as i32 + 1), MANY + 2));
        assert_eq!(registry.key(MANY as i32), Some(&*key(0)));
    }
}
