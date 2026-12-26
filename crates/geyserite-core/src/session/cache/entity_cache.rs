//! Entity cache - stores entities known to the session
//!
//! Ported from: org/geysermc/geyser/session/cache/EntityCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/EntityCache.java
//!
//! Each session has its own EntityCache to handle entities that may only
//! be visible to that player (e.g., vanished players).

use std::collections::HashSet;
use std::hash::{BuildHasher, RandomState};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use geyserite_protocol_java::data::component::ResolvableProfile;
// The entities are looked up for every packet about one, and the hash of the standard library takes longer for that
use hashbrown::{DefaultHashBuilder, HashMap, HashTable};
use parking_lot::{Mutex, RwLock};
use uuid::Uuid;

use crate::entity::spectate::EntitySpectateHelper;
use crate::entity::base::short_id;
use crate::entity::class::Cx;
use crate::entity::player::PLAYER_GEYSER_ID;
use crate::entity::{Entity, PlayerEntity, PlayerListing};
use crate::session::GeyserSession;

/// The entities, by the id that Bedrock knows and by the one of Java. A player can see a lot of them, so the
/// id of Bedrock is only in the entity itself. It must not change while the entity is in here.
#[derive(Default)]
struct Entities {
    by_geyser_id: HashTable<Arc<dyn Entity>>,
    /// The id of Java and the one of Bedrock. The entity can have another one of Java by now, see
    /// [`EntityCache::remove_entity_by_geyser_id`].
    geyser_ids: HashTable<(i32, u32)>,
    hasher: DefaultHashBuilder,
}

impl Entities {
    fn get(&self, geyser_id: u64) -> Option<&Arc<dyn Entity>> {
        self.by_geyser_id.find(self.hasher.hash_one(geyser_id), |entity| entity.geyser_id() == geyser_id)
    }

    /// Replaces the one from before. A player that the server spawns again without a removal is there already.
    fn insert(&mut self, entity: Arc<dyn Entity>) {
        self.remove(entity.geyser_id());
        let hasher = &self.hasher;
        let hash = hasher.hash_one(entity.geyser_id());
        self.by_geyser_id.insert_unique(hash, entity, |entity| hasher.hash_one(entity.geyser_id()));
    }

    fn remove(&mut self, geyser_id: u64) -> Option<Arc<dyn Entity>> {
        let hash = self.hasher.hash_one(geyser_id);
        let entry = self.by_geyser_id.find_entry(hash, |entity| entity.geyser_id() == geyser_id);
        Some(entry.ok()?.remove().0)
    }

    fn values(&self) -> impl Iterator<Item = &Arc<dyn Entity>> {
        self.by_geyser_id.iter()
    }

    fn geyser_id(&self, java_id: i32) -> Option<u64> {
        let found = self.geyser_ids.find(self.hasher.hash_one(java_id), |(id, _)| *id == java_id);
        found.map(|(_, geyser_id)| (*geyser_id).into())
    }

    /// Replaces the one from before.
    fn set_geyser_id(&mut self, java_id: i32, geyser_id: u64) {
        self.remove_geyser_id(java_id);
        let hasher = &self.hasher;
        let ids = (java_id, short_id(geyser_id));
        self.geyser_ids.insert_unique(hasher.hash_one(java_id), ids, |(id, _)| hasher.hash_one(*id));
    }

    fn remove_geyser_id(&mut self, java_id: i32) {
        if let Ok(entry) = self.geyser_ids.find_entry(self.hasher.hash_one(java_id), |(id, _)| *id == java_id) {
            entry.remove();
        }
    }

    /// Gives back the space after most entities are gone, like those of a lobby or a farm. With half of the
    /// room it is at most half full, so an entity more or less doesn't move all of them.
    fn shrink(&mut self) {
        const MIN_CAPACITY: usize = 56;
        let hasher = &self.hasher;
        let room = |len: usize, capacity: usize| (capacity > MIN_CAPACITY && len < capacity / 4).then_some(capacity / 2);
        if let Some(room) = room(self.by_geyser_id.len(), self.by_geyser_id.capacity()) {
            self.by_geyser_id.shrink_to(room, |entity| hasher.hash_one(entity.geyser_id()));
        }
        if let Some(room) = room(self.geyser_ids.len(), self.geyser_ids.capacity()) {
            self.geyser_ids.shrink_to(room, |(id, _)| hasher.hash_one(*id));
        }
    }
}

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

    fn uuid(&self) -> Uuid {
        self.listing().uuid()
    }

    fn entity(&self) -> Option<&Arc<PlayerEntity>> {
        match self {
            Self::Listed(_) => None,
            Self::Spawnable(entity) => Some(entity),
        }
    }
}

/// The players of the player list by their UUID, which they have themselves. A map would have it once more,
/// and on a server everybody has everybody in here.
#[derive(Default)]
struct KnownPlayers {
    players: HashTable<KnownPlayer>,
    hasher: RandomState,
}

impl KnownPlayers {
    fn get(&self, uuid: &Uuid) -> Option<&KnownPlayer> {
        self.players.find(self.hasher.hash_one(uuid), |player| player.uuid() == *uuid)
    }

    fn get_mut(&mut self, uuid: &Uuid) -> Option<&mut KnownPlayer> {
        self.players.find_mut(self.hasher.hash_one(uuid), |player| player.uuid() == *uuid)
    }

    /// Returns whether the player is new. One that already exists is kept.
    fn insert(&mut self, player: KnownPlayer) -> bool {
        let uuid = player.uuid();
        if self.get(&uuid).is_some() {
            return false;
        }
        let hasher = &self.hasher;
        self.players.insert_unique(hasher.hash_one(uuid), player, |player| hasher.hash_one(player.uuid()));
        true
    }

    fn remove(&mut self, uuid: &Uuid) -> Option<KnownPlayer> {
        let entry = self.players.find_entry(self.hasher.hash_one(uuid), |player| player.uuid() == *uuid);
        Some(entry.ok()?.remove().0)
    }

    fn iter(&self) -> impl Iterator<Item = &KnownPlayer> {
        self.players.iter()
    }
}

/// Cache of entities known to a session
///
/// The cache maps between Java entity IDs and Geyser runtime IDs,
/// and stores entity data for entities in the player's view.
pub struct EntityCache {
    entities: RwLock<Entities>,

    /// Everybody in the player list, by UUID
    players: RwLock<KnownPlayers>,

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
            entities: RwLock::default(),
            players: RwLock::default(),
            dirty_entities: Mutex::default(),
            // The session player has the one before
            next_geyser_id: AtomicU64::new(PLAYER_GEYSER_ID + 1),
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
        let mut entities = self.entities.write();
        if entities.geyser_id(java_id).is_some() {
            return false;
        }
        entities.set_geyser_id(java_id, entity.geyser_id());
        entities.insert(entity);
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
        let new_geyser_id = self.next_entity_id();
        let mut entities = self.entities.write();
        // It is found by the id that it has, so that must not change before
        entities.remove(entity.geyser_id());
        entity.base().set_geyser_id(new_geyser_id);
        entities.insert(entity.clone());
        entities.set_geyser_id(entity.entity_id(), new_geyser_id);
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
        let (entity, java_id) = {
            let mut entities = self.entities.write();
            let entity = entities.remove(geyser_id)?;
            let mut java_id = entity.entity_id();
            if entities.geyser_id(java_id) != Some(geyser_id) {
                // The server spawned a player again with the id of another entity. That didn't work, but the
                // player has the id since then, and is still found by the one from before.
                java_id = entities.geyser_ids.iter().find(|(_, id)| u64::from(*id) == geyser_id)?.0;
            }
            entities.remove_geyser_id(java_id);
            entities.shrink();
            (entity, java_id)
        };
        if !entity.uuid().is_nil() {
            self.custom_heads.write().remove(&entity.uuid());
        }
        entity.base().set_ticked(false);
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
        let entities = self.entities.read();
        entities.get(entities.geyser_id(java_id)?).cloned()
    }

    /// Get an entity by Geyser runtime ID
    pub fn get_entity_by_geyser_id(&self, geyser_id: u64) -> Option<Arc<dyn Entity>> {
        self.entities.read().get(geyser_id).cloned()
    }

    /// Get any entity by UUID, the newest one if there are several. Looks at all of them, as this is
    /// only needed when something about a player changes.
    ///
    /// Ported from: Java's `EntityCache.getEntityByUuid(UUID)`.
    pub fn get_entity_by_uuid(&self, uuid: &Uuid) -> Option<Arc<dyn Entity>> {
        if uuid.is_nil() {
            return None;
        }
        let entities = self.entities.read();
        entities.values().filter(|entity| entity.uuid() == *uuid).max_by_key(|entity| entity.geyser_id()).cloned()
    }

    /// The UUIDs of all spawned entities, for who has to look for many of them
    pub fn uuids(&self) -> HashSet<Uuid> {
        self.entities.read().values().map(|entity| entity.uuid()).collect()
    }

    /// Get Geyser ID from Java ID
    pub fn get_geyser_id(&self, java_id: i32) -> Option<u64> {
        self.entities.read().geyser_id(java_id)
    }

    /// Get Java ID from Geyser ID
    pub fn get_java_id(&self, geyser_id: u64) -> Option<i32> {
        self.entities.read().get(geyser_id).map(|entity| entity.entity_id())
    }

    /// Add a player of the player list. It isn't spawned by that, so it isn't an entity yet.
    ///
    /// Returns whether the player is new. Like on Java, one that already exists is kept.
    ///
    /// Ported from: `EntityCache.addPlayerEntity(PlayerEntity)`
    pub fn add_player(&self, player: Arc<PlayerListing>) -> bool {
        self.players.write().insert(KnownPlayer::Listed(player))
    }

    /// Adds a player who has an entity already
    #[cfg(test)]
    pub(crate) fn add_player_entity(&self, player: Arc<PlayerEntity>) -> bool {
        self.players.write().insert(KnownPlayer::Spawnable(player))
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
        self.players.read().iter().map(|player| player.listing().clone()).collect()
    }

    /// Everybody in the player list who has an entity
    pub fn all_player_entities(&self) -> Vec<Arc<PlayerEntity>> {
        self.players.read().iter().filter_map(KnownPlayer::entity).cloned().collect()
    }

    /// The ids of everybody in the player list with this name
    ///
    /// Ported from: `EntityCache.getPlayersByName(String)`
    pub fn player_ids_by_name(&self, name: &str) -> Vec<u64> {
        let players = self.players.read();
        let players = players.iter().map(KnownPlayer::listing);
        players.filter(|player| player.username() == Some(name)).map(|player| player.geyser_id()).collect()
    }

    /// Get the number of cached entities
    pub fn len(&self) -> usize {
        self.entities.read().by_geyser_id.len()
    }

    /// Check if the cache is empty
    pub fn is_empty(&self) -> bool {
        self.entities.read().by_geyser_id.is_empty()
    }

    /// Clear all entities
    pub fn clear(&self) {
        let entities = std::mem::take(&mut *self.entities.write());
        entities.values().for_each(|entity| entity.base().set_ticked(false));
        *self.players.write() = KnownPlayers::default();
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
        let players = std::mem::take(&mut *self.players.write());
        for player in players.iter().map(KnownPlayer::listing) {
            // Java forgets this. A skin that is sent a moment later would list the player again, for good
            player.set_listed(false);
        }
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
        entities.values().filter(|entity| entity.base().is_ticked()).cloned().collect()
    }

    /// Get the number of tickable entities
    pub fn tickable_count(&self) -> usize {
        self.entities.read().values().filter(|entity| entity.base().is_ticked()).count()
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
        entity.base().set_ticked(true);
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
    async fn the_space_of_many_entities_is_given_back() {
        let session = GeyserSession::for_test().await;
        let cache = session.entity_cache().read();
        let ids = 1..=3000;
        for java_id in ids.clone() {
            assert!(cache.cache_entity(create(&session, JavaEntityType::Pig, java_id, Uuid::nil())));
        }
        let capacity = || {
            let entities = cache.entities.read();
            (entities.by_geyser_id.capacity(), entities.geyser_ids.capacity())
        };
        assert!(capacity().0 >= 3000);
        for java_id in ids.skip(1) {
            cache.remove_entity_by_java_id(java_id).unwrap();
        }
        assert!(capacity().0 <= 56 && capacity().1 <= 56, "{:?}", capacity());
        assert_eq!(cache.get_entity_by_java_id(1).unwrap().entity_id(), 1);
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

    /// A player that the server spawns again with the id of another entity stays the one from before.
    #[tokio::test]
    async fn a_refused_id_belongs_to_the_other_entity() {
        let session = GeyserSession::for_test().await;
        let cache = session.entity_cache().read();
        let alex = create(&session, JavaEntityType::Mannequin, 7, Uuid::new_v4());
        let pig = create(&session, JavaEntityType::Pig, 9, Uuid::new_v4());
        assert!(cache.cache_entity(alex.clone()) && cache.cache_entity(pig.clone()));
        cache.set_delayed_leash_holder(9, 20);
        alex.base().set_entity_id(9);
        assert!(!cache.cache_entity(alex.clone()));

        assert_eq!(cache.remove_entity_by_java_id(7).unwrap().geyser_id(), alex.geyser_id());
        assert!(cache.get_entity_by_java_id(7).is_none());
        assert_eq!(cache.get_entity_by_java_id(9).unwrap().geyser_id(), pig.geyser_id());
        assert_eq!(cache.take_leashed_by(20), [9]);
        assert!(cache.remove_entity_by_java_id(9).is_some() && cache.is_empty());
    }

    /// The server can spawn a player again with a free id, without a removal before.
    #[tokio::test]
    async fn a_player_who_is_spawned_again_is_there_once() {
        let session = GeyserSession::for_test().await;
        let cache = session.entity_cache().read();
        let uuid = Uuid::new_v4();
        let alex = create(&session, JavaEntityType::Mannequin, 7, uuid);
        assert!(cache.cache_entity(alex.clone()));
        alex.base().set_entity_id(9);
        assert!(cache.cache_entity(alex.clone()));
        alex.base().set_ticked(true);
        assert_eq!((cache.len(), cache.tickable_entities().len()), (1, 1));

        assert_eq!(cache.remove_entity_by_java_id(9).unwrap().geyser_id(), alex.geyser_id());
        assert_eq!((cache.len(), cache.tickable_count()), (0, 0));
        assert!(cache.get_entity_by_java_id(7).is_none() && cache.get_entity_by_uuid(&uuid).is_none());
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
        entity.base().set_ticked(true);

        let new_id = cache.reassign_geyser_id(&entity);

        assert_ne!(new_id, old_id);
        assert_eq!(entity.geyser_id(), new_id);
        assert!(cache.get_entity_by_geyser_id(old_id).is_none());
        assert_eq!(cache.get_entity_by_geyser_id(new_id).unwrap().entity_id(), 7);
        assert_eq!(cache.get_entity_by_java_id(7).unwrap().geyser_id(), new_id);
        assert_eq!(cache.get_entity_by_uuid(&uuid).unwrap().geyser_id(), new_id);
        assert_eq!(cache.tickable_entities()[0].geyser_id(), new_id);
        assert_eq!((cache.tickable_count(), cache.get_java_id(old_id), cache.get_java_id(new_id)), (1, None, Some(7)));
        cache.remove_entity_by_geyser_id(new_id).unwrap();
        assert!(cache.is_empty() && cache.get_geyser_id(7).is_none() && !entity.base().is_ticked());
    }

    #[test]
    fn listed_players_are_found_until_they_leave() {
        let cache = EntityCache::new();
        let uuid = |index: u64| Uuid::from_u128(u128::from(index) << 64 | 7);
        let player = |index| Arc::new(PlayerListing::new(index + 10, uuid(index), Some(format!("Player{}", index % 50)), None));
        assert!((0..500).all(|index| cache.add_player(player(index))));
        let first = cache.get_player(&uuid(3)).unwrap();
        assert!(!cache.add_player(player(3)));
        assert!(Arc::ptr_eq(&first, &cache.get_player(&uuid(3)).unwrap()), "the first one stays");
        assert_eq!((cache.all_players().len(), cache.player_ids_by_name("Player3").len()), (500, 10));

        let (entity, is_new) = cache.spawnable_player(&uuid(3)).unwrap();
        assert!(is_new && Arc::ptr_eq(entity.listing(), &first));
        assert!(!cache.spawnable_player(&uuid(3)).unwrap().1);
        assert_eq!(cache.all_player_entities().len(), 1);
        for index in (0..500).filter(|index| index % 2 == 1) {
            assert_eq!(cache.remove_player(&uuid(index)).unwrap().uuid(), uuid(index));
            assert!(cache.remove_player(&uuid(index)).is_none());
        }
        assert!((0..500).all(|index| cache.get_player(&uuid(index)).is_some() == (index % 2 == 0)));
        cache.clear_players();
        assert!(cache.all_players().is_empty());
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
