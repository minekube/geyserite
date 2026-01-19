//! Data component hashers for item comparison
//!
//! Ported from: org/geysermc/geyser/item/hashing/DataComponentHashers.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/hashing/DataComponentHashers.java

use std::collections::HashMap;

/// Manages hashers for item data components
pub struct DataComponentHashers {
    hashers: HashMap<String, Box<dyn ComponentHasher>>,
}

impl DataComponentHashers {
    pub fn new() -> Self {
        Self {
            hashers: HashMap::new(),
        }
    }

    pub fn register(&mut self, component_type: impl Into<String>, hasher: Box<dyn ComponentHasher>) {
        self.hashers.insert(component_type.into(), hasher);
    }

    /// Hash component data using the registered hasher for this component type.
    ///
    /// Returns 0 if no hasher is registered for this component type.
    pub fn hash(&self, component_type: &str, data: &[u8]) -> u64 {
        if let Some(hasher) = self.hashers.get(component_type) {
            hasher.hash(data)
        } else {
            0
        }
    }
}

impl Default for DataComponentHashers {
    fn default() -> Self {
        Self::new()
    }
}

/// Trait for hashing item data components
pub trait ComponentHasher: Send + Sync {
    fn hash(&self, data: &[u8]) -> u64;
}
