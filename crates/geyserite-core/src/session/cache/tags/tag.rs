//! Names a tag of a registry
//!
//! Ported from: org/geysermc/geyser/session/cache/tags/Tag.java

use std::borrow::Cow;

use crate::registry::java::JavaRegistryKey;

/// A group of entries of a registry, like all blocks that are made of wool
pub struct Tag<T: 'static> {
    pub registry: JavaRegistryKey<T>,
    pub key: Cow<'static, str>,
}

impl<T> Tag<T> {
    pub const fn new(registry: JavaRegistryKey<T>, key: &'static str) -> Self {
        Self { registry, key: Cow::Borrowed(key) }
    }
}

impl<T> Clone for Tag<T> {
    fn clone(&self) -> Self {
        Self { registry: self.registry, key: self.key.clone() }
    }
}

impl<T> PartialEq for Tag<T> {
    fn eq(&self, other: &Self) -> bool {
        self.registry == other.registry && self.key == other.key
    }
}

impl<T> std::fmt::Debug for Tag<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{} of {}", self.key, self.registry.name)
    }
}
