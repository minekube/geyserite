//! Entity cache - stores entities known to the session
//!
//! Ported from: org/geysermc/geyser/session/cache/EntityCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/EntityCache.java
//!
//! Each session has its own EntityCache to handle entities that may only
//! be visible to that player (e.g., vanished players).

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use bedrock_protocol_rs::packet::RemoveEntityPacket;
use geyserite_protocol_java::data::component::ResolvableProfile;
use geyserite_protocol_java::packets::serverbound::Hand;
use parking_lot::RwLock;
use uuid::Uuid;

use crate::entity::spectate::EntitySpectateHelper;
use crate::entity::{Entity, EntityBase, JavaEntityType, PlayerEntity, Vec3f};
use crate::session::GeyserSession;
use crate::util::player_list_utils::{
    batch_send_player_list_remove, should_limit_player_list_entries,
};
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

    /// The player heads that players wear on their skin right now
    ///
    /// Ported from: `GeyserSession.playerWithCustomHeads`
    custom_heads: RwLock<HashMap<Uuid, ResolvableProfile>>,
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
            custom_heads: RwLock::default(),
        }
    }

    /// The player heads that players wear on their skin right now, by the UUID of the player
    pub fn custom_heads(&self) -> &RwLock<HashMap<Uuid, ResolvableProfile>> {
        &self.custom_heads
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

    /// Marks a cached entity as spawned, and starts ticking it if necessary.
    fn mark_spawned(&self, entity: &dyn Entity) {
        entity.spawn();
        if entity.is_tickable() {
            self.tickable_entity_ids.write().insert(entity.geyser_id());
        }
    }

    /// Remove an entity by Java ID
    ///
    /// Ported from: Java's EntityCache.removeEntity(int).
    pub fn remove_entity_by_java_id(&self, java_id: i32) -> Option<Arc<dyn Entity>> {
        let geyser_id = self.get_geyser_id(java_id)?;
        self.remove_entity_by_geyser_id(geyser_id)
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
            self.custom_heads.write().remove(&entity.uuid());
        }
        entity.despawn();

        // Remove from tickable list if present
        self.tickable_entity_ids.write().remove(&geyser_id);

        Some(entity)
    }

    /// Get all cached entities. Players are only in here while they're spawned.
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

    /// Add a player of the player list. It isn't spawned by that, so it isn't an entity yet.
    ///
    /// Returns whether the player is new. Like on Java, one that already exists is kept.
    ///
    /// Ported from: `EntityCache.addPlayerEntity(PlayerEntity)`
    pub fn add_player_entity(&self, player: Arc<PlayerEntity>) -> bool {
        match self.player_entities.write().entry(player.uuid()) {
            Entry::Occupied(_) => false,
            Entry::Vacant(entry) => {
                entry.insert(player);
                true
            }
        }
    }

    /// Get a player entity by UUID
    pub fn get_player_entity(&self, uuid: &Uuid) -> Option<Arc<PlayerEntity>> {
        self.player_entities.read().get(uuid).cloned()
    }

    /// Remove a player of the player list. The entity stays until the Java server removes it.
    ///
    /// Ported from: `EntityCache.removePlayerEntity(UUID)`
    pub fn remove_player_entity(&self, uuid: &Uuid) -> Option<Arc<PlayerEntity>> {
        self.player_entities.write().remove(uuid)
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
        self.custom_heads.write().clear();
    }

    /// Clears the player list. Spawned players stay until the entities are removed.
    ///
    /// Ported from: `EntityCache.removeAllPlayerEntities()`
    pub fn clear_player_entities(&self) {
        self.player_entities.write().clear();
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

    /// Get the entities that are ticked
    pub fn tickable_entities(&self) -> Vec<Arc<dyn Entity>> {
        let entities = self.entities.read();
        let ids = self.tickable_entity_ids.read();
        ids.iter().filter_map(|id| entities.get(id).cloned()).collect()
    }

    /// Get the number of tickable entities
    pub fn tickable_count(&self) -> usize {
        self.tickable_entity_ids.read().len()
    }
}

/// The parts of `EntityCache` that involve the client or other caches. None of them is called while
/// the entity cache is locked.
impl GeyserSession {
    /// Caches an entity, so that everything it needs is known before it's sent to the client.
    /// The caller does that right after this.
    ///
    /// Returns false if the entity already exists, then it must not be sent.
    ///
    /// Ported from: `EntityCache.spawnEntity(Entity)`
    pub fn spawn_entity(&self, entity: &Arc<dyn Entity>) -> bool {
        if !self.entity_cache().write().cache_entity(entity.clone()) {
            return false;
        }
        // The name it has in its team is part of the spawn packet
        self.scoreboard().entity_registered(self, entity);
        self.entity_cache().read().mark_spawned(entity.as_ref());
        self.waypoint_add_entity(entity.as_ref());
        true
    }

    /// Removes an entity from the client and all caches.
    ///
    /// Ported from: `EntityCache.removeEntity(Entity)` and `Entity.despawnEntity()`
    pub fn remove_entity(&self, entity: &Arc<dyn Entity>) {
        if self.spectated_entity().is_some_and(|spectated| Arc::ptr_eq(&spectated, entity)) {
            EntitySpectateHelper::stop(self);
        }
        // A later teleport for this entity is meant for the player who sat on it
        let player = self.player_entity();
        if entity.base().passengers().contains(&player.geyser_id()) {
            player.set_removed_player_vehicle_id(Some(entity.entity_id()));
        }
        match entity.java_entity_type() {
            Some(JavaEntityType::FishingBobber) => self.remove_local_fishing_hook(entity.entity_id()),
            // Stops the elytra boost if this was the last rocket
            Some(JavaEntityType::FireworkRocket) => self.despawn_firework_rocket(entity.geyser_id()),
            _ => {}
        }

        // Players are only in a limited list because they have been sent together with their skin
        if let Some(player) = entity.clone().as_player() {
            if should_limit_player_list_entries(self) {
                batch_send_player_list_remove(self, vec![player.tab_list_uuid()]);
                self.waypoint_unlist_player(&player);
            }
        }
        if entity.is_spawned() {
            self.send_packet(&RemoveEntityPacket::new(entity.geyser_id() as i64));
        }
        self.entity_cache().write().remove_entity_by_geyser_id(entity.geyser_id());
        self.scoreboard().entity_removed(entity);
        self.waypoint_remove_entity(entity.as_ref());
    }

    /// Ported from: `EntityCache.removeAllEntities()`
    pub fn remove_all_entities(&self) {
        self.world_border().clear_collision();
        let entities = self.entity_cache().read().all_entities();
        for entity in &entities {
            self.remove_entity(entity);
        }
        self.entity_cache().read().custom_heads().write().clear();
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
