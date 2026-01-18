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
    fn test_interaction(&self, session: &GeyserSession, _hand: Hand) -> InteractiveTag {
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
        self.entities.write().insert(geyser_id, entity);

        true
    }

    /// Spawn an entity - caches it and marks as valid
    ///
    /// Returns true if the entity was spawned.
    /// If the entity is tickable, it's added to the tick list.
    ///
    /// Note: This version does NOT register with the scoreboard. Use
    /// `spawn_entity_with_scoreboard` when you have access to the scoreboard.
    pub fn spawn_entity(&self, entity: Arc<dyn Entity>) -> bool {
        self.spawn_entity_with_scoreboard(entity, None)
    }

    /// Spawn an entity with optional scoreboard registration
    ///
    /// Ported from: Java's EntityCache.spawnEntity() which also calls scoreboard.entityRegistered().
    /// If a scoreboard is provided, the entity is registered for team tracking.
    ///
    /// Returns true if the entity was spawned.
    pub fn spawn_entity_with_scoreboard(
        &self,
        entity: Arc<dyn Entity>,
        scoreboard: Option<&super::scoreboard::Scoreboard>,
    ) -> bool {
        if self.cache_entity(entity.clone()) {
            // Register with scoreboard for team tracking (before spawn for metadata combining)
            if let Some(sb) = scoreboard {
                if let Some(team_info) = sb.entity_registered(
                    entity.team_identifier().as_deref(),
                    entity.geyser_id(),
                ) {
                    // Update entity nametag with team formatting before spawn
                    // so the formatted name is included in the initial metadata
                    let base_name = entity.base().nametag();
                    if !base_name.is_empty() {
                        let formatted_name = team_info.format_name(&base_name);
                        entity.base().set_nametag(formatted_name);
                        tracing::trace!(
                            "Applied team formatting to entity {}: {}",
                            entity.geyser_id(),
                            base_name
                        );
                    }
                }
            }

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
    /// Note: This version does NOT unregister from the scoreboard. Use
    /// `remove_entity_by_java_id_with_scoreboard` when you have access to the scoreboard.
    pub fn remove_entity_by_java_id(&self, java_id: i32) -> Option<Arc<dyn Entity>> {
        self.remove_entity_by_java_id_with_scoreboard(java_id, None)
    }

    /// Remove an entity by Java ID with optional scoreboard unregistration
    ///
    /// Ported from: Java's EntityCache.removeEntity() which also calls scoreboard.entityRemoved().
    pub fn remove_entity_by_java_id_with_scoreboard(
        &self,
        java_id: i32,
        scoreboard: Option<&super::scoreboard::Scoreboard>,
    ) -> Option<Arc<dyn Entity>> {
        let geyser_id = self.java_to_geyser_id.write().remove(&java_id)?;
        self.geyser_to_java_id.write().remove(&geyser_id);
        let entity = self.entities.write().remove(&geyser_id)?;
        entity.despawn();

        // Unregister from scoreboard
        if let Some(sb) = scoreboard {
            sb.entity_removed(entity.team_identifier().as_deref(), geyser_id);
        }

        // Remove from tickable list if present
        self.tickable_entity_ids.write().remove(&geyser_id);

        Some(entity)
    }

    /// Remove an entity by Geyser ID
    ///
    /// Note: This version does NOT unregister from the scoreboard. Use
    /// `remove_entity_by_geyser_id_with_scoreboard` when you have access to the scoreboard.
    pub fn remove_entity_by_geyser_id(&self, geyser_id: u64) -> Option<Arc<dyn Entity>> {
        self.remove_entity_by_geyser_id_with_scoreboard(geyser_id, None)
    }

    /// Remove an entity by Geyser ID with optional scoreboard unregistration
    pub fn remove_entity_by_geyser_id_with_scoreboard(
        &self,
        geyser_id: u64,
        scoreboard: Option<&super::scoreboard::Scoreboard>,
    ) -> Option<Arc<dyn Entity>> {
        let java_id = self.geyser_to_java_id.write().remove(&geyser_id)?;
        self.java_to_geyser_id.write().remove(&java_id);
        let entity = self.entities.write().remove(&geyser_id)?;
        entity.despawn();

        // Unregister from scoreboard
        if let Some(sb) = scoreboard {
            sb.entity_removed(entity.team_identifier().as_deref(), geyser_id);
        }

        // Remove from tickable list if present
        self.tickable_entity_ids.write().remove(&geyser_id);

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
    ///
    /// Note: This version does NOT register with the scoreboard. Use
    /// `add_player_entity_with_scoreboard` when you have access to the scoreboard.
    pub fn add_player_entity(&self, player: Arc<PlayerEntity>) {
        self.add_player_entity_with_scoreboard(player, None);
    }

    /// Add a player entity to the cache with optional scoreboard registration
    ///
    /// Ported from: Java's EntityCache.addPlayerEntity() which also calls scoreboard.playerRegistered().
    pub fn add_player_entity_with_scoreboard(
        &self,
        player: Arc<PlayerEntity>,
        scoreboard: Option<&super::scoreboard::Scoreboard>,
    ) {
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

        // Register with scoreboard for team tracking
        if let Some(sb) = scoreboard {
            if let Some(username) = player.username() {
                sb.player_registered(&username, geyser_id);
            }
        }
    }

    /// Get a player entity by UUID
    pub fn get_player_entity(&self, uuid: &Uuid) -> Option<Arc<PlayerEntity>> {
        self.player_entities.read().get(uuid).cloned()
    }

    /// Remove a player entity by UUID
    ///
    /// Returns the removed player entity if found.
    ///
    /// Note: This version does NOT unregister from the scoreboard. Use
    /// `remove_player_entity_with_scoreboard` when you have access to the scoreboard.
    pub fn remove_player_entity(&self, uuid: &Uuid) -> Option<Arc<PlayerEntity>> {
        self.remove_player_entity_with_scoreboard(uuid, None)
    }

    /// Remove a player entity by UUID with optional scoreboard unregistration
    ///
    /// Ported from: Java's EntityCache.removePlayerEntity() which also calls scoreboard.playerRemoved().
    pub fn remove_player_entity_with_scoreboard(
        &self,
        uuid: &Uuid,
        scoreboard: Option<&super::scoreboard::Scoreboard>,
    ) -> Option<Arc<PlayerEntity>> {
        let player = self.player_entities.write().remove(uuid)?;
        let geyser_id = player.geyser_id();

        // Also remove from general entity map
        self.entities.write().remove(&geyser_id);

        // Unregister from scoreboard
        if let Some(sb) = scoreboard {
            if let Some(username) = player.username() {
                sb.player_removed(&username, geyser_id);
            }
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

                // Remove from tickable list
                self.tickable_entity_ids.write().remove(&geyser_id);
            }
        }

        tracing::debug!("Cleared non-player entities from cache");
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
