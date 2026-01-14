//! Wrapper for temporarily storing entity metadata
//!
//! Ported from: org/geysermc/geyser/entity/GeyserDirtyMetadata.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/GeyserDirtyMetadata.java

use std::collections::HashMap;

// Placeholder for EntityDataValue
// TODO: Use bedrock-protocol-rs types when they're exported
#[derive(Debug, Clone)]
pub enum EntityDataValue {
    Byte(i8),
    Short(i16),
    Int(i32),
    Float(f32),
    String(String),
    // Add other types as needed
}

// Placeholder for EntityDataMap
// TODO: Use bedrock-protocol-rs::types::entity_data::EntityDataMap when exported
#[derive(Debug, Default)]
pub struct EntityDataMap {
    pub entries: HashMap<u32, EntityDataValue>,
}

impl EntityDataMap {
    pub fn set(&mut self, id: u32, value: EntityDataValue) {
        self.entries.insert(id, value);
    }

    pub fn extend<I>(&mut self, iter: I)
    where
        I: IntoIterator<Item = (u32, EntityDataValue)>,
    {
        self.entries.extend(iter);
    }
}

/// A wrapper for temporarily storing entity metadata that will be sent to Bedrock
#[derive(Debug)]
pub struct GeyserDirtyMetadata {
    metadata: HashMap<u32, EntityDataValue>,
}

impl GeyserDirtyMetadata {
    pub fn new() -> Self {
        Self {
            metadata: HashMap::new(),
        }
    }

    pub fn put(&mut self, entity_data_id: u32, value: EntityDataValue) {
        self.metadata.insert(entity_data_id, value);
    }

    /// Applies the contents of the dirty metadata into the input and clears the contents of our map
    pub fn apply(&mut self, map: &mut EntityDataMap) {
        map.extend(self.metadata.drain());
    }

    pub fn has_entries(&self) -> bool {
        !self.metadata.is_empty()
    }

    /// Intended for testing purposes only
    pub fn get(&self, entity_data_id: u32) -> Option<&EntityDataValue> {
        self.metadata.get(&entity_data_id)
    }
}

impl Default for GeyserDirtyMetadata {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for GeyserDirtyMetadata {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.metadata)
    }
}
