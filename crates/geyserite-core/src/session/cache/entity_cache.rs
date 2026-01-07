//! Entity cache - stores entities known to the session
//!
//! Ported from: org/geysermc/geyser/session/cache/EntityCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/EntityCache.java
//!
//! Each session has its own EntityCache to handle entities that may only
//! be visible to that player (e.g., vanished players).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use parking_lot::RwLock;
use uuid::Uuid;

use crate::entity::{Entity, EntityBase, PlayerEntity, Vec3f};

/// A generic cached entity that can represent any entity type
pub struct CachedEntity {
    /// The underlying entity base
    base: EntityBase,
    /// Entity type identifier
    entity_type: String,
}

impl CachedEntity {
    /// Create a new cached entity
    pub fn new(geyser_id: u64, entity_type: impl Into<String>) -> Self {
        Self {
            base: EntityBase::new(geyser_id),
            entity_type: entity_type.into(),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, entity_type: impl Into<String>, position: Vec3f) -> Self {
        Self {
            base: EntityBase::with_position(geyser_id, position),
            entity_type: entity_type.into(),
        }
    }

    /// Get entity type
    pub fn entity_type(&self) -> &str {
        &self.entity_type
    }
}

impl Entity for CachedEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        // We can't return a reference to self.entity_type due to lifetime issues
        // This is a simplified version - in production we'd use an enum
        "minecraft:entity"
    }
}

/// Cache of entities known to a session
///
/// The cache maps between Java entity IDs and Geyser runtime IDs,
/// and stores entity data for entities in the player's view.
pub struct EntityCache {
    /// Entities by Geyser runtime ID
    entities: RwLock<HashMap<u64, Arc<dyn Entity>>>,

    /// Entity ID mapping: Java ID -> Geyser ID
    java_to_geyser_id: RwLock<HashMap<i32, u64>>,

    /// Entity ID mapping: Geyser ID -> Java ID
    geyser_to_java_id: RwLock<HashMap<u64, i32>>,

    /// Player entities by UUID (for player list)
    player_entities: RwLock<HashMap<Uuid, Arc<PlayerEntity>>>,

    /// Next Geyser entity ID (atomic for thread safety)
    next_geyser_id: AtomicU64,
}

impl EntityCache {
    pub fn new() -> Self {
        Self {
            entities: RwLock::new(HashMap::new()),
            java_to_geyser_id: RwLock::new(HashMap::new()),
            geyser_to_java_id: RwLock::new(HashMap::new()),
            player_entities: RwLock::new(HashMap::new()),
            // Start at 2 - 1 is reserved for the session player
            next_geyser_id: AtomicU64::new(2),
        }
    }

    /// Generate a new Geyser entity ID
    pub fn next_entity_id(&self) -> u64 {
        self.next_geyser_id.fetch_add(1, Ordering::Relaxed)
    }

    /// Add an entity to the cache
    ///
    /// Returns true if the entity was added, false if it already exists
    pub fn cache_entity(&self, entity: Arc<dyn Entity>) -> bool {
        let java_id = entity.entity_id();
        let geyser_id = entity.geyser_id();

        // Check if entity already exists
        if self.java_to_geyser_id.read().contains_key(&java_id) {
            return false;
        }

        // Add to maps
        self.java_to_geyser_id.write().insert(java_id, geyser_id);
        self.geyser_to_java_id.write().insert(geyser_id, java_id);
        self.entities.write().insert(geyser_id, entity);

        true
    }

    /// Spawn an entity - caches it and marks as valid
    ///
    /// Returns true if the entity was spawned
    pub fn spawn_entity(&self, entity: Arc<dyn Entity>) -> bool {
        if self.cache_entity(entity.clone()) {
            // TODO: Register with scoreboard
            entity.spawn();
            true
        } else {
            false
        }
    }

    /// Remove an entity by Java ID
    pub fn remove_entity_by_java_id(&self, java_id: i32) -> Option<Arc<dyn Entity>> {
        let geyser_id = self.java_to_geyser_id.write().remove(&java_id)?;
        self.geyser_to_java_id.write().remove(&geyser_id);
        let entity = self.entities.write().remove(&geyser_id)?;
        entity.despawn();
        Some(entity)
    }

    /// Remove an entity by Geyser ID
    pub fn remove_entity_by_geyser_id(&self, geyser_id: u64) -> Option<Arc<dyn Entity>> {
        let java_id = self.geyser_to_java_id.write().remove(&geyser_id)?;
        self.java_to_geyser_id.write().remove(&java_id);
        let entity = self.entities.write().remove(&geyser_id)?;
        entity.despawn();
        Some(entity)
    }

    /// Get an entity by Java ID
    pub fn get_entity_by_java_id(&self, java_id: i32) -> Option<Arc<dyn Entity>> {
        let geyser_id = *self.java_to_geyser_id.read().get(&java_id)?;
        self.entities.read().get(&geyser_id).cloned()
    }

    /// Get an entity by Geyser runtime ID
    pub fn get_entity_by_geyser_id(&self, geyser_id: u64) -> Option<Arc<dyn Entity>> {
        self.entities.read().get(&geyser_id).cloned()
    }

    /// Get Geyser ID from Java ID
    pub fn get_geyser_id(&self, java_id: i32) -> Option<u64> {
        self.java_to_geyser_id.read().get(&java_id).copied()
    }

    /// Get Java ID from Geyser ID
    pub fn get_java_id(&self, geyser_id: u64) -> Option<i32> {
        self.geyser_to_java_id.read().get(&geyser_id).copied()
    }

    /// Find an entity at a specific block position
    ///
    /// Used for item frames which are entities in Java but appear as blocks in Bedrock.
    /// Returns the first entity found at the given block coordinates.
    pub fn get_entity_at_position(&self, x: i32, y: i32, z: i32) -> Option<Arc<dyn Entity>> {
        let entities = self.entities.read();
        for entity in entities.values() {
            let pos = entity.base().position();
            // Check if entity is at this block position (within 1 block tolerance)
            if (pos.x as i32 == x || (pos.x as i32 - 1) == x)
                && (pos.y as i32 == y || (pos.y as i32 - 1) == y)
                && (pos.z as i32 == z || (pos.z as i32 - 1) == z)
            {
                return Some(entity.clone());
            }
        }
        None
    }

    /// Add a player entity to the cache
    ///
    /// This stores the player in both the general entity cache and the
    /// player-specific cache for UUID lookup.
    pub fn add_player_entity(&self, player: Arc<PlayerEntity>) {
        let uuid = player.uuid();
        let geyser_id = player.geyser_id();

        // Add to player entities map
        self.player_entities.write().insert(uuid, player.clone());

        // Also add to general entity map for ID lookups
        self.entities.write().insert(geyser_id, player as Arc<dyn Entity>);
    }

    /// Get a player entity by UUID
    pub fn get_player_entity(&self, uuid: &Uuid) -> Option<Arc<PlayerEntity>> {
        self.player_entities.read().get(uuid).cloned()
    }

    /// Remove a player entity by UUID
    ///
    /// Returns the removed player entity if found.
    pub fn remove_player_entity(&self, uuid: &Uuid) -> Option<Arc<PlayerEntity>> {
        let player = self.player_entities.write().remove(uuid)?;
        let geyser_id = player.geyser_id();

        // Also remove from general entity map
        self.entities.write().remove(&geyser_id);

        // Don't remove from ID mappings - the entity wasn't spawned via cache_entity
        // The player entity spawning happens separately from the general entity spawn flow

        Some(player)
    }

    /// Get all player entities (for tab list updates)
    pub fn all_player_entities(&self) -> Vec<Arc<PlayerEntity>> {
        self.player_entities.read().values().cloned().collect()
    }

    /// Get the number of cached entities
    pub fn len(&self) -> usize {
        self.entities.read().len()
    }

    /// Check if the cache is empty
    pub fn is_empty(&self) -> bool {
        self.entities.read().is_empty()
    }

    /// Clear all entities
    pub fn clear(&self) {
        // Despawn all entities
        for entity in self.entities.read().values() {
            entity.despawn();
        }

        self.entities.write().clear();
        self.java_to_geyser_id.write().clear();
        self.geyser_to_java_id.write().clear();
        self.player_entities.write().clear();
    }

    /// Clear only player entities (used during configuration phase transition)
    pub fn clear_player_entities(&mut self) {
        use crate::entity::Entity;

        // Remove player entities from the entities map
        let player_uuids: Vec<_> = self.player_entities.read().keys().cloned().collect();

        for uuid in player_uuids {
            if let Some(player_entity) = self.player_entities.write().remove(&uuid) {
                // Despawn the entity
                player_entity.despawn();

                // Remove from ID mappings
                let java_id = player_entity.base().entity_id();
                let geyser_id = player_entity.geyser_id();

                self.java_to_geyser_id.write().remove(&java_id);
                self.geyser_to_java_id.write().remove(&geyser_id);
                self.entities.write().remove(&geyser_id);
            }
        }
    }

    /// Clear all non-player entities (used during dimension change)
    ///
    /// Removes all entities except player entities, as players persist across dimensions.
    pub fn clear_non_player_entities(&mut self) {
        use crate::entity::Entity;

        // Get all non-player entity IDs
        let player_geyser_ids: std::collections::HashSet<_> = self
            .player_entities
            .read()
            .values()
            .map(|e| e.geyser_id())
            .collect();

        // Collect non-player entity IDs to remove
        let entities_to_remove: Vec<_> = self
            .entities
            .read()
            .iter()
            .filter(|(id, _)| !player_geyser_ids.contains(*id))
            .map(|(id, _)| *id)
            .collect();

        // Remove each non-player entity
        for geyser_id in entities_to_remove {
            if let Some(entity) = self.entities.write().remove(&geyser_id) {
                // Despawn the entity
                entity.despawn();

                // Remove from ID mappings
                let java_id = entity.entity_id();
                self.java_to_geyser_id.write().remove(&java_id);
                self.geyser_to_java_id.write().remove(&geyser_id);
            }
        }

        tracing::debug!("Cleared non-player entities from cache");
    }

    /// Remove all boss bars
    pub fn remove_all_boss_bars(&self) {
        // TODO: Implement boss bar removal when boss bars are added
    }

    /// Tick all tickable entities
    ///
    /// Currently a no-op. Entity ticking would be needed for:
    /// - ItemFrame/Painting visibility updates
    /// - Armor stand pose animations
    /// Most entities are updated via Java protocol packets rather than ticking.
    pub fn tick(&self) {
        // No-op: entity updates come from Java server packets
    }
}

impl Default for EntityCache {
    fn default() -> Self {
        Self::new()
    }
}
