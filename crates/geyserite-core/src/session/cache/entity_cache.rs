//! Entity cache - stores entities known to the session
//!
//! Ported from: org/geysermc/geyser/session/cache/EntityCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/EntityCache.java
//!
//! Each session has its own EntityCache to handle entities that may only
//! be visible to that player (e.g., vanished players).

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use geyserite_protocol_java::packets::serverbound::Hand;
use parking_lot::RwLock;
use uuid::Uuid;

use crate::entity::{Entity, EntityBase, JavaEntityType, PlayerEntity, Vec3f};
use crate::session::GeyserSession;
use crate::util::InteractiveTag;

/// A generic cached entity that can represent any entity type
pub struct CachedEntity {
    /// The underlying entity base
    base: EntityBase,
    /// Entity type identifier (string for Bedrock)
    bedrock_type: &'static str,
    /// Java entity type (for metadata translation)
    java_type: Option<JavaEntityType>,
}

impl CachedEntity {
    /// Create a new cached entity
    pub fn new(geyser_id: u64, bedrock_type: &'static str) -> Self {
        Self {
            base: EntityBase::new(geyser_id),
            bedrock_type,
            java_type: None,
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, bedrock_type: &'static str, position: Vec3f) -> Self {
        Self {
            base: EntityBase::with_position(geyser_id, position),
            bedrock_type,
            java_type: None,
        }
    }

    /// Create with Java entity type
    pub fn with_java_type(
        geyser_id: u64,
        bedrock_type: &'static str,
        java_type: JavaEntityType,
    ) -> Self {
        Self {
            base: EntityBase::new(geyser_id),
            bedrock_type,
            java_type: Some(java_type),
        }
    }

    /// Create with position and Java entity type
    pub fn with_position_and_type(
        geyser_id: u64,
        bedrock_type: &'static str,
        position: Vec3f,
        java_type: JavaEntityType,
    ) -> Self {
        Self {
            base: EntityBase::with_position(geyser_id, position),
            bedrock_type,
            java_type: Some(java_type),
        }
    }

    /// Get entity type (Bedrock identifier)
    pub fn entity_type(&self) -> &'static str {
        self.bedrock_type
    }

    /// Set the Java entity type (for metadata translation)
    pub fn set_java_type(&mut self, java_type: JavaEntityType) {
        self.java_type = Some(java_type);
    }
}

impl Entity for CachedEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        self.bedrock_type
    }

    fn java_entity_type(&self) -> Option<JavaEntityType> {
        self.java_type
    }

    /// Test what interaction tag should be shown for this entity
    ///
    /// Handles minecart-specific interactive tags.
    /// Ported from: org/geysermc/geyser/entity/type/MinecartEntity.java testInteraction()
    fn test_interaction(&self, session: &GeyserSession, _: Hand) -> InteractiveTag {
        match self.java_type {
            // Chest and hopper minecarts show "Open Container"
            Some(JavaEntityType::ChestMinecart) | Some(JavaEntityType::HopperMinecart) => {
                InteractiveTag::OpenContainer
            }
            // Regular minecart (rideable)
            Some(JavaEntityType::Minecart) => {
                if session.sneaking() {
                    InteractiveTag::None
                } else if !self.base.passengers().is_empty() {
                    // Can't enter if someone is inside
                    InteractiveTag::None
                } else {
                    // Attempt to enter
                    InteractiveTag::RideMinecart
                }
            }
            // TNT minecart - never show ride suggestion (upstream f14803ab6)
            Some(JavaEntityType::TntMinecart) => InteractiveTag::None,
            // Other minecart types (furnace, spawner, command block) - no interaction
            Some(JavaEntityType::FurnaceMinecart)
            | Some(JavaEntityType::SpawnerMinecart)
            | Some(JavaEntityType::CommandBlockMinecart) => InteractiveTag::None,
            // Default for non-minecart entities
            _ => InteractiveTag::None,
        }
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

    /// Entity UUID mapping: UUID -> Geyser ID. Nil UUIDs represent Java
    /// entities without a UUID and are not registered.
    uuid_to_geyser_id: RwLock<HashMap<Uuid, u64>>,

    /// Player entities by UUID (for player list)
    player_entities: RwLock<HashMap<Uuid, Arc<PlayerEntity>>>,

    /// IDs of entities that need per-tick updates
    ///
    /// Ported from: Java's EntityCache.tickableEntities list
    /// Entities are added when spawned if is_tickable() returns true.
    tickable_entity_ids: RwLock<HashSet<u64>>,

    /// Next Geyser entity ID (atomic for thread safety)
    next_geyser_id: AtomicU64,

    /// The vehicle the player is currently riding (Geyser ID)
    ///
    /// Ported from: Java's PlayerEntity.vehicle field
    /// Set when player mounts a vehicle via SetPassengersPacket
    player_vehicle_geyser_id: RwLock<Option<u64>>,
}

impl EntityCache {
    pub fn new() -> Self {
        Self {
            entities: RwLock::new(HashMap::new()),
            java_to_geyser_id: RwLock::new(HashMap::new()),
            geyser_to_java_id: RwLock::new(HashMap::new()),
            uuid_to_geyser_id: RwLock::new(HashMap::new()),
            player_entities: RwLock::new(HashMap::new()),
            tickable_entity_ids: RwLock::new(HashSet::new()),
            // Start at 2 - 1 is reserved for the session player
            next_geyser_id: AtomicU64::new(2),
            player_vehicle_geyser_id: RwLock::new(None),
        }
    }

    /// Get the Geyser ID of the vehicle the player is currently riding
    pub fn player_vehicle_geyser_id(&self) -> Option<u64> {
        *self.player_vehicle_geyser_id.read()
    }

    /// Set the vehicle the player is riding
    ///
    /// Called when the player mounts/dismounts a vehicle
    pub fn set_player_vehicle(&self, vehicle_id: Option<u64>) {
        *self.player_vehicle_geyser_id.write() = vehicle_id;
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
        if !entity.uuid().is_nil() {
            self.uuid_to_geyser_id
                .write()
                .insert(entity.uuid(), geyser_id);
        }
        self.entities.write().insert(geyser_id, entity);

        true
    }

    /// Moves a cached entity to a fresh Geyser id and returns the new id.
    ///
    /// Ported from: `EntityCache.reassignGeyserId(Entity)` (GeyserMC/Geyser@506f8b179, "Fix:
    /// Respawn the fishing bobber the Bedrock client reels in on its own", #6665). For an entity
    /// the Bedrock client removed on its own while Java still has it: the client ignores a spawn
    /// for an id it already removed, so the entity has to be spawned again under a new one. The
    /// caller stores the id and sends the spawn.
    pub fn reassign_geyser_id(&self, entity: &Arc<dyn Entity>) -> u64 {
        let old_geyser_id = entity.geyser_id();
        let new_geyser_id = self.next_entity_id();
        entity.base().set_geyser_id(new_geyser_id);

        self.entities.write().remove(&old_geyser_id);
        self.entities.write().insert(new_geyser_id, entity.clone());

        let java_id = entity.entity_id();
        self.java_to_geyser_id.write().insert(java_id, new_geyser_id);
        self.geyser_to_java_id.write().remove(&old_geyser_id);
        self.geyser_to_java_id.write().insert(new_geyser_id, java_id);

        if !entity.uuid().is_nil() {
            self.uuid_to_geyser_id
                .write()
                .insert(entity.uuid(), new_geyser_id);
        }

        if self.tickable_entity_ids.write().remove(&old_geyser_id) {
            self.tickable_entity_ids.write().insert(new_geyser_id);
        }

        new_geyser_id
    }

    /// Spawn an entity - caches it and marks as valid
    ///
    /// Returns true if the entity was spawned.
    /// If the entity is tickable, it's added to the tick list.
    ///
    /// Ported from: Java's EntityCache.spawnEntity(). Team-based nametag styling
    /// (`Scoreboard.entityRegistered()` in Java) is applied separately by the caller once
    /// it has a `&GeyserSession` - see `add_entity.rs`'s use of `entity::apply_initial_team_nametag`.
    pub fn spawn_entity(&self, entity: Arc<dyn Entity>) -> bool {
        if self.cache_entity(entity.clone()) {
            entity.spawn();

            // If entity is tickable, add to tick list
            if entity.is_tickable() {
                self.tickable_entity_ids.write().insert(entity.geyser_id());
            }

            true
        } else {
            false
        }
    }

    /// Remove an entity by Java ID
    ///
    /// Ported from: Java's EntityCache.removeEntity(int).
    pub fn remove_entity_by_java_id(&self, java_id: i32) -> Option<Arc<dyn Entity>> {
        let geyser_id = self.java_to_geyser_id.write().remove(&java_id)?;
        self.geyser_to_java_id.write().remove(&geyser_id);
        let entity = self.entities.write().remove(&geyser_id)?;
        if !entity.uuid().is_nil() {
            self.uuid_to_geyser_id.write().remove(&entity.uuid());
        }
        entity.despawn();

        // Remove from tickable list if present
        self.tickable_entity_ids.write().remove(&geyser_id);

        Some(entity)
    }

    /// Remove an entity by Geyser ID
    ///
    /// Ported from: Java's EntityCache.removeEntity(Entity).
    pub fn remove_entity_by_geyser_id(&self, geyser_id: u64) -> Option<Arc<dyn Entity>> {
        let java_id = self.geyser_to_java_id.write().remove(&geyser_id)?;
        self.java_to_geyser_id.write().remove(&java_id);
        let entity = self.entities.write().remove(&geyser_id)?;
        if !entity.uuid().is_nil() {
            self.uuid_to_geyser_id.write().remove(&entity.uuid());
        }
        entity.despawn();

        // Remove from tickable list if present
        self.tickable_entity_ids.write().remove(&geyser_id);

        Some(entity)
    }

    /// Get all cached entities (including player entities, which are also inserted into the
    /// general entity map).
    ///
    /// Ported from: Java's `session.getEntityCache().getEntities().values()`, used by
    /// `Team`/`Scoreboard` to refresh nametag styling for every entity managed by a team.
    pub fn all_entities(&self) -> Vec<Arc<dyn Entity>> {
        self.entities.read().values().cloned().collect()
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

    /// Get any entity by UUID.
    ///
    /// Ported from: Java's `EntityCache.getEntityByUuid(UUID)`.
    pub fn get_entity_by_uuid(&self, uuid: &Uuid) -> Option<Arc<dyn Entity>> {
        let geyser_id = *self.uuid_to_geyser_id.read().get(uuid)?;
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
    ///
    /// Ported from: Java's EntityCache.addPlayerEntity(). Team-based nametag styling is not
    /// relevant here (players' nametags always default to their username; team styling for
    /// players is applied the same way as any other entity, via the scoreboard translator).
    pub fn add_player_entity(&self, player: Arc<PlayerEntity>) {
        let uuid = player.uuid();
        let geyser_id = player.geyser_id();

        // Check if player already exists (putIfAbsent behavior)
        {
            let players = self.player_entities.read();
            if players.contains_key(&uuid) {
                return;
            }
        }

        // Add to player entities map
        self.player_entities.write().insert(uuid, player.clone());
        // Also add to general entity map for ID lookups
        self.entities
            .write()
            .insert(geyser_id, player.clone() as Arc<dyn Entity>);
    }

    /// Get a player entity by UUID
    pub fn get_player_entity(&self, uuid: &Uuid) -> Option<Arc<PlayerEntity>> {
        self.player_entities.read().get(uuid).cloned()
    }

    /// Remove a player entity by UUID
    ///
    /// Returns the removed player entity if found.
    ///
    /// Ported from: Java's EntityCache.removePlayerEntity().
    pub fn remove_player_entity(&self, uuid: &Uuid) -> Option<Arc<PlayerEntity>> {
        let player = self.player_entities.write().remove(uuid)?;
        let geyser_id = player.geyser_id();

        // Also remove from general entity map
        self.entities.write().remove(&geyser_id);
        if !uuid.is_nil() {
            self.uuid_to_geyser_id.write().remove(uuid);
        }

        // Don't remove from ID mappings - the entity wasn't spawned via cache_entity
        // The player entity spawning happens separately from the general entity spawn flow

        Some(player)
    }

    /// Get all player entities (for tab list updates)
    pub fn all_player_entities(&self) -> Vec<Arc<PlayerEntity>> {
        self.player_entities.read().values().cloned().collect()
    }

    /// Get player entities by username
    ///
    /// Ported from: Java's EntityCache.getPlayersByName(String name)
    /// Returns all player entities with the given username.
    pub fn get_players_by_name(&self, name: &str) -> Vec<Arc<PlayerEntity>> {
        self.player_entities
            .read()
            .values()
            .filter(|player| player.username().as_deref() == Some(name))
            .cloned()
            .collect()
    }

    /// Run a function for each cached player entity
    ///
    /// Ported from: Java's EntityCache.forEachPlayerEntity(Consumer<PlayerEntity>)
    /// Iterates over all player entities while holding the lock.
    /// Try to minimize the amount of work done in the callback.
    pub fn for_each_player_entity<F>(&self, mut f: F)
    where
        F: FnMut(&Arc<PlayerEntity>),
    {
        let players = self.player_entities.read();
        for player in players.values() {
            f(player);
        }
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
        self.uuid_to_geyser_id.write().clear();
        self.player_entities.write().clear();
        self.tickable_entity_ids.write().clear();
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
                if !uuid.is_nil() {
                    self.uuid_to_geyser_id.write().remove(&uuid);
                }
            }
        }
    }

    /// Clear all non-player entities (used during dimension change)
    ///
    /// Removes all entities except player entities, as players persist across dimensions.
    pub fn clear_non_player_entities(&mut self) -> Vec<Arc<dyn Entity>> {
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

        // Remove each non-player entity and return it so the session can run
        // cross-cache teardown hooks after releasing this cache lock.
        let mut removed_entities = Vec::with_capacity(entities_to_remove.len());
        for geyser_id in entities_to_remove {
            if let Some(entity) = self.entities.write().remove(&geyser_id) {
                // Despawn the entity
                entity.despawn();

                // Remove from ID mappings
                let java_id = entity.entity_id();
                self.java_to_geyser_id.write().remove(&java_id);
                self.geyser_to_java_id.write().remove(&geyser_id);
                if !entity.uuid().is_nil() {
                    self.uuid_to_geyser_id.write().remove(&entity.uuid());
                }

                // Remove from tickable list
                self.tickable_entity_ids.write().remove(&geyser_id);
                removed_entities.push(entity);
            }
        }

        tracing::debug!("Cleared non-player entities from cache");
        removed_entities
    }

    /// Remove all boss bars
    ///
    /// Note: Boss bars are now managed by BossBarCache, not EntityCache.
    /// Use session.boss_bar_cache() to access boss bars.
    #[deprecated(note = "Use BossBarCache instead")]
    pub fn remove_all_boss_bars(&self) {
        // Boss bars are now managed by BossBarCache
        // This method is kept for backwards compatibility
    }

    /// Tick all tickable entities
    ///
    /// Ported from: Java's GeyserSession.tick() entity loop
    /// Called each game tick to update tickable entities like items and projectiles.
    ///
    /// Parameters:
    /// - `session`: The session reference for sending packets
    /// - `game_should_update`: Whether the game is not frozen (tick() is called)
    pub fn tick_entities(&self, session: &GeyserSession, game_should_update: bool) {
        // Get tickable entity IDs (copy to avoid holding lock during tick)
        let tickable_ids: Vec<u64> = self.tickable_entity_ids.read().iter().copied().collect();

        // Tick each entity
        let entities = self.entities.read();
        for geyser_id in tickable_ids {
            if let Some(entity) = entities.get(&geyser_id) {
                // draw_tick() is called every tick regardless of frozen state
                entity.draw_tick(session);

                // tick() is only called when game is not frozen
                if game_should_update {
                    entity.tick(session);
                }
            }
        }
    }

    /// Get the number of tickable entities
    pub fn tickable_count(&self) -> usize {
        self.tickable_entity_ids.read().len()
    }
}

impl Default for EntityCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generic_uuid_lookup_tracks_cache_lifecycle() {
        let cache = EntityCache::new();
        let uuid = Uuid::new_v4();
        let entity = Arc::new(CachedEntity::new(42, "minecraft:pig"));
        entity.base().set_entity_id(7);
        entity.base().set_uuid(uuid);

        assert!(cache.cache_entity(entity));
        assert_eq!(cache.get_entity_by_uuid(&uuid).unwrap().geyser_id(), 42);
        cache.remove_entity_by_java_id(7).unwrap();
        assert!(cache.get_entity_by_uuid(&uuid).is_none());
    }

    #[test]
    fn entities_without_java_uuid_do_not_collide() {
        let cache = EntityCache::new();
        for (java_id, geyser_id) in [(1, 10), (2, 11)] {
            let entity = Arc::new(CachedEntity::new(geyser_id, "minecraft:item"));
            entity.base().set_entity_id(java_id);
            assert!(cache.cache_entity(entity));
        }
        assert!(cache.get_entity_by_uuid(&Uuid::nil()).is_none());
        assert_eq!(cache.len(), 2);
    }

    #[test]
    fn reassign_geyser_id_moves_entity_to_a_fresh_id() {
        // Covers GeyserMC/Geyser@506f8b179 ("Fix: Respawn the fishing bobber the Bedrock client
        // reels in on its own", #6665): a fishing hook the Bedrock client removed on its own
        // must be findable under a fresh id, and no longer under the old one.
        let cache = EntityCache::new();
        let uuid = Uuid::new_v4();
        let entity: Arc<dyn Entity> = Arc::new(CachedEntity::new(42, "minecraft:fishing_hook"));
        entity.base().set_entity_id(7);
        entity.base().set_uuid(uuid);
        assert!(cache.cache_entity(entity.clone()));
        assert!(cache.tickable_entity_ids.write().insert(42));

        let new_id = cache.reassign_geyser_id(&entity);

        assert_ne!(new_id, 42);
        assert_eq!(entity.geyser_id(), new_id, "the entity's own id must be updated too");
        assert!(cache.get_entity_by_geyser_id(42).is_none(), "old id must no longer resolve");
        assert_eq!(
            cache.get_entity_by_geyser_id(new_id).map(|e| e.entity_id()),
            Some(7)
        );
        assert_eq!(
            cache.get_entity_by_java_id(7).map(|e| e.geyser_id()),
            Some(new_id)
        );
        assert_eq!(
            cache.get_entity_by_uuid(&uuid).map(|e| e.geyser_id()),
            Some(new_id)
        );
        assert!(
            !cache.tickable_entity_ids.read().contains(&42)
                && cache.tickable_entity_ids.read().contains(&new_id),
            "tick registration must follow the entity to its new id"
        );
    }

    #[test]
    fn player_list_entries_are_not_treated_as_spawned_uuid_targets() {
        let cache = EntityCache::new();
        let uuid = Uuid::new_v4();
        cache.add_player_entity(Arc::new(PlayerEntity::new(
            42,
            uuid,
            Some("ListedOnly".to_string()),
            None,
        )));

        assert!(cache.get_player_entity(&uuid).is_some());
        assert!(cache.get_entity_by_uuid(&uuid).is_none());
    }
}
