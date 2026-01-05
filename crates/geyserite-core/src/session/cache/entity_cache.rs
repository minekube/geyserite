//! Entity cache - stores entities known to the session
//!
//! Ported from: org/geysermc/geyser/session/cache/EntityCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/EntityCache.java

use std::collections::HashMap;

use uuid::Uuid;

/// Cached entity data (placeholder - full implementation in entity module)
pub struct CachedEntity {
    /// Java entity ID
    pub entity_id: i32,
    /// Geyser runtime entity ID (for Bedrock)
    pub geyser_entity_id: u64,
    /// Entity UUID
    pub uuid: Uuid,
    // TODO: Add full entity data
}

/// Cache of entities known to a session
pub struct EntityCache {
    /// Entities by Java entity ID
    entities_by_id: HashMap<i32, CachedEntity>,
    /// Entity ID mapping: Java ID -> Geyser ID
    java_to_geyser_id: HashMap<i32, u64>,
    /// Entity ID mapping: Geyser ID -> Java ID
    geyser_to_java_id: HashMap<u64, i32>,
    /// Next Geyser entity ID
    next_geyser_id: u64,
}

impl EntityCache {
    pub fn new() -> Self {
        Self {
            entities_by_id: HashMap::new(),
            java_to_geyser_id: HashMap::new(),
            geyser_to_java_id: HashMap::new(),
            // Start at 2 - 1 is reserved for the player
            next_geyser_id: 2,
        }
    }

    /// Generate a new Geyser entity ID
    pub fn next_entity_id(&mut self) -> u64 {
        let id = self.next_geyser_id;
        self.next_geyser_id += 1;
        id
    }

    /// Add an entity to the cache
    pub fn add_entity(&mut self, entity: CachedEntity) {
        self.java_to_geyser_id.insert(entity.entity_id, entity.geyser_entity_id);
        self.geyser_to_java_id.insert(entity.geyser_entity_id, entity.entity_id);
        self.entities_by_id.insert(entity.entity_id, entity);
    }

    /// Remove an entity by Java ID
    pub fn remove_entity(&mut self, entity_id: i32) -> Option<CachedEntity> {
        if let Some(entity) = self.entities_by_id.remove(&entity_id) {
            self.java_to_geyser_id.remove(&entity_id);
            self.geyser_to_java_id.remove(&entity.geyser_entity_id);
            Some(entity)
        } else {
            None
        }
    }

    /// Get an entity by Java ID
    pub fn get_entity(&self, entity_id: i32) -> Option<&CachedEntity> {
        self.entities_by_id.get(&entity_id)
    }

    /// Get Geyser ID from Java ID
    pub fn get_geyser_id(&self, java_id: i32) -> Option<u64> {
        self.java_to_geyser_id.get(&java_id).copied()
    }

    /// Get Java ID from Geyser ID
    pub fn get_java_id(&self, geyser_id: u64) -> Option<i32> {
        self.geyser_to_java_id.get(&geyser_id).copied()
    }

    /// Clear all entities
    pub fn clear(&mut self) {
        self.entities_by_id.clear();
        self.java_to_geyser_id.clear();
        self.geyser_to_java_id.clear();
    }
}

impl Default for EntityCache {
    fn default() -> Self {
        Self::new()
    }
}
