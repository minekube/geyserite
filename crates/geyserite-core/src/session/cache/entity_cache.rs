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

use geyserite_protocol_java::data::component::ResolvableProfile;
use parking_lot::{Mutex, RwLock};
use uuid::Uuid;

use crate::entity::spectate::EntitySpectateHelper;
use crate::entity::class::Cx;
use crate::entity::{Entity, PlayerEntity, PlayerListing};
use crate::session::GeyserSession;

/// A player of the player list. Most of them are never spawned, and an entity is 20 times as large.
enum KnownPlayer {
    Listed(Arc<PlayerListing>),
    Spawnable(Arc<PlayerEntity>),
}

impl KnownPlayer {
    fn listing(&self) -> &Arc<PlayerListing> {
        match self {
            Self::Listed(listing) => listing,
            Self::Spawnable(entity) => entity.listing(),
        }
    }

    fn entity(&self) -> Option<&Arc<PlayerEntity>> {
        match self {
            Self::Listed(_) => None,
            Self::Spawnable(entity) => Some(entity),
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

    /// Everybody in the player list, by UUID
    players: RwLock<HashMap<Uuid, KnownPlayer>>,

    /// The entities that were spawned and are ticked. The class of an entity decides if that does
    /// anything.
    tickable_entity_ids: RwLock<HashSet<u64>>,

    /// What extensions changed since the last tick, which is sent with the next one
    dirty_entities: Mutex<HashMap<u64, Arc<dyn Entity>>>,

    /// Next Geyser entity ID (atomic for thread safety)
    next_geyser_id: AtomicU64,

    /// The player heads that players wear on their skin right now
    ///
    /// Ported from: `GeyserSession.playerWithCustomHeads`
    custom_heads: RwLock<HashMap<Uuid, ResolvableProfile>>,
    /// The Java ids of leashed entities and of their holders that haven't spawned yet
    delayed_leash_holders: Mutex<HashMap<i32, i32>>,
}

impl EntityCache {
    pub fn new() -> Self {
        Self {
            entities: RwLock::new(HashMap::new()),
            java_to_geyser_id: RwLock::new(HashMap::new()),
            geyser_to_java_id: RwLock::new(HashMap::new()),
            uuid_to_geyser_id: RwLock::new(HashMap::new()),
            players: RwLock::new(HashMap::new()),
            tickable_entity_ids: RwLock::new(HashSet::new()),
            dirty_entities: Mutex::default(),
            // Start at 2 - 1 is reserved for the session player
            next_geyser_id: AtomicU64::new(2),
            custom_heads: RwLock::default(),
            delayed_leash_holders: Mutex::default(),
        }
    }

    /// The player heads that players wear on their skin right now, by the UUID of the player
    pub fn custom_heads(&self) -> &RwLock<HashMap<Uuid, ResolvableProfile>> {
        &self.custom_heads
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
        self.tickable_entity_ids.write().remove(&geyser_id);
        self.dirty_entities.lock().remove(&geyser_id);
        self.delayed_leash_holders.lock().remove(&java_id);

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

    /// Add a player of the player list. It isn't spawned by that, so it isn't an entity yet.
    ///
    /// Returns whether the player is new. Like on Java, one that already exists is kept.
    ///
    /// Ported from: `EntityCache.addPlayerEntity(PlayerEntity)`
    pub fn add_player(&self, player: Arc<PlayerListing>) -> bool {
        self.add_known_player(player.uuid(), KnownPlayer::Listed(player))
    }

    fn add_known_player(&self, uuid: Uuid, player: KnownPlayer) -> bool {
        match self.players.write().entry(uuid) {
            Entry::Occupied(_) => false,
            Entry::Vacant(entry) => {
                entry.insert(player);
                true
            }
        }
    }

    /// Adds a player who has an entity already
    #[cfg(test)]
    pub(crate) fn add_player_entity(&self, player: Arc<PlayerEntity>) -> bool {
        self.add_known_player(player.uuid(), KnownPlayer::Spawnable(player))
    }

    /// A player of the player list
    ///
    /// Ported from: `EntityCache.getPlayerEntity(UUID)`
    pub fn get_player(&self, uuid: &Uuid) -> Option<Arc<PlayerListing>> {
        self.players.read().get(uuid).map(|player| player.listing().clone())
    }

    /// The entity of a player of the player list, which exists once they were spawned
    pub fn get_player_entity(&self, uuid: &Uuid) -> Option<Arc<PlayerEntity>> {
        self.players.read().get(uuid)?.entity().cloned()
    }

    /// The entity of a player of the player list, and whether it was just created. The same one is
    /// used each time they are spawned.
    pub fn spawnable_player(&self, uuid: &Uuid) -> Option<(Arc<PlayerEntity>, bool)> {
        let mut players = self.players.write();
        let player = players.get_mut(uuid)?;
        let listing = match player {
            KnownPlayer::Spawnable(entity) => return Some((entity.clone(), false)),
            KnownPlayer::Listed(listing) => listing.clone(),
        };
        let entity = Arc::new(PlayerEntity::from_listing(listing));
        *player = KnownPlayer::Spawnable(entity.clone());
        Some((entity, true))
    }

    /// Remove a player of the player list. The entity stays until the Java server removes it.
    ///
    /// Ported from: `EntityCache.removePlayerEntity(UUID)`
    pub fn remove_player(&self, uuid: &Uuid) -> Option<Arc<PlayerListing>> {
        self.players.write().remove(uuid).map(|player| player.listing().clone())
    }

    /// Everybody in the player list
    pub fn all_players(&self) -> Vec<Arc<PlayerListing>> {
        self.players.read().values().map(|player| player.listing().clone()).collect()
    }

    /// Everybody in the player list who has an entity
    pub fn all_player_entities(&self) -> Vec<Arc<PlayerEntity>> {
        self.players.read().values().filter_map(KnownPlayer::entity).cloned().collect()
    }

    /// The ids of everybody in the player list with this name
    ///
    /// Ported from: `EntityCache.getPlayersByName(String)`
    pub fn player_ids_by_name(&self, name: &str) -> Vec<u64> {
        let players = self.players.read();
        let players = players.values().map(KnownPlayer::listing);
        players.filter(|player| player.username() == Some(name)).map(|player| player.geyser_id()).collect()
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
        self.entities.write().clear();
        self.java_to_geyser_id.write().clear();
        self.geyser_to_java_id.write().clear();
        self.uuid_to_geyser_id.write().clear();
        self.players.write().clear();
        self.tickable_entity_ids.write().clear();
        self.dirty_entities.lock().clear();
        self.custom_heads.write().clear();
        self.delayed_leash_holders.lock().clear();
    }

    /// Remembers who holds the leash of an entity until the holder spawns. 0 is nobody.
    ///
    /// Ported from: `EntityCache.setDelayedLeashHolder(Entity, int)`
    pub fn set_delayed_leash_holder(&self, leashed_java_id: i32, holder_java_id: i32) {
        let mut holders = self.delayed_leash_holders.lock();
        if holder_java_id == 0 {
            holders.remove(&leashed_java_id);
        } else {
            holders.insert(leashed_java_id, holder_java_id);
        }
    }

    /// The Java ids of the entities that waited for this holder
    fn take_leashed_by(&self, holder_java_id: i32) -> Vec<i32> {
        let mut holders = self.delayed_leash_holders.lock();
        let leashed = holders.iter().filter(|(_, holder)| **holder == holder_java_id).map(|(id, _)| *id).collect();
        holders.retain(|_, holder| *holder != holder_java_id);
        leashed
    }

    /// Clears the player list. Spawned players stay until the entities are removed.
    ///
    /// Ported from: `EntityCache.removeAllPlayerEntities()`
    pub fn clear_players(&self) {
        *self.players.write() = HashMap::new();
    }

    /// Sends the metadata of the entity with the next tick.
    ///
    /// Ported from: `EntityCache.markDirty(Entity)`
    pub fn mark_dirty(&self, entity: Arc<dyn Entity>) {
        self.dirty_entities.lock().insert(entity.geyser_id(), entity);
    }

    /// Everything that was marked since the last time
    ///
    /// Ported from: `EntityCache.getDirtyEntities()`
    pub fn take_dirty_entities(&self) -> Vec<Arc<dyn Entity>> {
        std::mem::take(&mut *self.dirty_entities.lock()).into_values().collect()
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
    /// Adds an entity to the cache and to the client, if it isn't there yet.
    ///
    /// Ported from: `EntityCache.spawnEntity(Entity)`
    pub fn spawn_entity(&self, entity: &Arc<dyn Entity>) -> bool {
        if !self.entity_cache().write().cache_entity(entity.clone()) {
            return false;
        }
        // The name it has in its team is part of the spawn packet
        self.scoreboard().entity_registered(self, entity);
        let cx = Cx::new(self, entity.as_ref());
        cx.class().spawn(cx);
        self.entity_cache().read().tickable_entity_ids.write().insert(entity.geyser_id());
        self.waypoint_add_entity(entity.as_ref());
        self.attach_delayed_leashes(entity.as_ref());
        true
    }

    /// Ported from: `EntityCache.attachDelayedLeashes(Entity)`
    fn attach_delayed_leashes(&self, holder: &dyn Entity) {
        let leashed = self.entity_cache().read().take_leashed_by(holder.entity_id());
        for id in leashed {
            if let Some(leashed) = self.get_entity_by_java_id(id) {
                leashed.cx(self).set_leash_holder(Some(holder.geyser_id()));
            }
        }
    }

    /// Removes an entity from the client and all caches.
    ///
    /// Ported from: `EntityCache.removeEntity(Entity)`
    pub fn remove_entity(&self, entity: &Arc<dyn Entity>) {
        if self.spectated_entity().is_some_and(|spectated| Arc::ptr_eq(&spectated, entity)) {
            // First, so that the camera from before doesn't look at it again
            self.camera_view().on_entity_removed(entity.as_ref());
            EntitySpectateHelper::stop(self);
        }
        if entity.is_valid() {
            let cx = Cx::new(self, entity.as_ref());
            cx.class().despawn(cx);
        }
        self.entity_cache().write().remove_entity_by_geyser_id(entity.geyser_id());
        // From now on the camera can't find it again
        self.camera_view().on_entity_removed(entity.as_ref());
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
    use crate::entity::{JavaEntityType, NetworkEntity, SpawnContext, Vec3f, ENTITY_DEFINITIONS};
    use crate::session::GeyserSession;

    fn create(session: &GeyserSession, entity_type: JavaEntityType, java_id: i32, uuid: Uuid) -> Arc<dyn Entity> {
        let definition = ENTITY_DEFINITIONS.get(entity_type).unwrap();
        let context = SpawnContext { java_id, uuid, ..SpawnContext::new(definition, Vec3f::zero()) };
        NetworkEntity::new(session, context)
    }

    #[tokio::test]
    async fn generic_uuid_lookup_tracks_cache_lifecycle() {
        let session = GeyserSession::for_test().await;
        let cache = session.entity_cache().read();
        let uuid = Uuid::new_v4();
        let entity = create(&session, JavaEntityType::Pig, 7, uuid);

        assert!(cache.cache_entity(entity.clone()));
        assert_eq!(cache.get_entity_by_uuid(&uuid).unwrap().geyser_id(), entity.geyser_id());
        cache.remove_entity_by_java_id(7).unwrap();
        assert!(cache.get_entity_by_uuid(&uuid).is_none());
    }

    #[tokio::test]
    async fn entities_without_java_uuid_do_not_collide() {
        let session = GeyserSession::for_test().await;
        let cache = session.entity_cache().read();
        for java_id in [1, 2] {
            assert!(cache.cache_entity(create(&session, JavaEntityType::Item, java_id, Uuid::nil())));
        }
        assert!(cache.get_entity_by_uuid(&Uuid::nil()).is_none());
        assert_eq!(cache.len(), 2);
    }

    /// The client never shows an entity again that it removed, so a fishing hook that it reeled in
    /// by itself has to be found under a new id.
    #[tokio::test]
    async fn an_entity_can_get_another_id() {
        let session = GeyserSession::for_test().await;
        let cache = session.entity_cache().read();
        let uuid = Uuid::new_v4();
        let entity = create(&session, JavaEntityType::FishingBobber, 7, uuid);
        let old_id = entity.geyser_id();
        assert!(cache.cache_entity(entity.clone()));
        assert!(cache.tickable_entity_ids.write().insert(old_id));

        let new_id = cache.reassign_geyser_id(&entity);

        assert_ne!(new_id, old_id);
        assert_eq!(entity.geyser_id(), new_id);
        assert!(cache.get_entity_by_geyser_id(old_id).is_none());
        assert_eq!(cache.get_entity_by_geyser_id(new_id).unwrap().entity_id(), 7);
        assert_eq!(cache.get_entity_by_java_id(7).unwrap().geyser_id(), new_id);
        assert_eq!(cache.get_entity_by_uuid(&uuid).unwrap().geyser_id(), new_id);
        assert_eq!(*cache.tickable_entity_ids.read(), [new_id].into());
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
