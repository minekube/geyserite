//! Ported from: org/geysermc/geyser/item/hashing/MapHasher.java
//! Ported from: org/geysermc/geyser/item/hashing/MapBuilder.java

use std::collections::HashMap;

use nbtx::Value;

use super::encoder::{hash_list, hash_map, HashCode, MinecraftHash};

/// Hashes an object by its fields. Vanilla leaves out the ones that have their default value.
#[derive(Default)]
pub struct MapHasher(HashMap<HashCode, HashCode>);

impl MapHasher {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn accept(mut self, key: &str, value: impl MinecraftHash) -> Self {
        self.0.insert(key.hash_code(), value.hash_code());
        self
    }

    pub fn optional<T: MinecraftHash>(self, key: &str, value: T, default: T) -> Self {
        if value.hash_code() == default.hash_code() {
            self
        } else {
            self.accept(key, value)
        }
    }

    pub fn nullable(self, key: &str, value: Option<impl MinecraftHash>) -> Self {
        match value {
            Some(value) => self.accept(key, value),
            None => self,
        }
    }

    pub fn list<T: MinecraftHash>(self, key: &str, values: impl IntoIterator<Item = T>) -> Self {
        let mut hashes = values.into_iter().map(|value| value.hash_code()).peekable();
        if hashes.peek().is_none() {
            return self;
        }
        self.accept(key, hash_list(hashes))
    }

    /// Adds everything in a compound to this map
    pub fn inline_nbt(mut self, tag: &Value) -> Self {
        if let Value::Compound(tag) = tag {
            self.0.extend(tag.iter().map(|(key, value)| (key.hash_code(), value.hash_code())));
        }
        self
    }

    /// Adds the entries of another map to this one
    pub fn extend(mut self, other: Self) -> Self {
        self.0.extend(other.0);
        self
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn build(self) -> HashCode {
        hash_map(self.0)
    }
}
