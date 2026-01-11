//! Key producer
//!
//! Ported from: org/geysermc/geyser/util/KeyProducer.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/KeyProducer.java

use std::collections::HashMap;

/// Key producer for generating unique keys
///
/// Ported from: org/geysermc/geyser/util/KeyProducer.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/KeyProducer.java
pub struct KeyProducer<K, V> {
    cache: HashMap<K, V>,
}

impl<K, V> KeyProducer<K, V>
where
    K: std::hash::Hash + Eq,
{
    pub fn new() -> Self {
        Self {
            cache: HashMap::new(),
        }
    }

    pub fn get(&self, key: &K) -> Option<&V> {
        self.cache.get(key)
    }

    pub fn put(&mut self, key: K, value: V) {
        self.cache.insert(key, value);
    }
}

impl<K, V> Default for KeyProducer<K, V>
where
    K: std::hash::Hash + Eq,
{
    fn default() -> Self {
        Self::new()
    }
}
