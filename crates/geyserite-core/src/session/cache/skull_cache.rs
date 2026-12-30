//! The player heads that are blocks. Only the closest ones are shown, because each of them is an
//! entity for Bedrock.
//!
//! Ported from: org/geysermc/geyser/session/cache/SkullCache.java

use std::collections::HashMap;
use std::sync::Arc;

use uuid::Uuid;

use crate::config::GameplayConfig;
use crate::entity::base::Vec3f;
use crate::entity::skull::SkullPlayerEntity;
use crate::level::block::java_block::wall_skull_degrees;
use crate::level::block::BlockState;
use crate::origin::Shift;
use crate::registry::BlockRegistries;
use crate::session::GeyserSession;
use crate::skin::manager::profile_textures;
use crate::translator::level::block::entity::Position;
use geyserite_protocol_java::data::component::ResolvableProfile;

/// Normal heads are not rendered beyond 64 blocks
const MAX_RENDER_DISTANCE: i32 = 64;

struct Skull {
    owner: Option<Uuid>,
    skin_url: String,
    skin_hash: String,
    state: BlockState,
    /// The Bedrock block, if this head is one that the server owner has defined
    block: Option<u32>,
    entity: Option<Arc<SkullPlayerEntity>>,
    distance_squared: i32,
}

pub struct SkullCache {
    max_visible: usize,
    culling_enabled: bool,
    render_distance_squared: i32,
    skulls: HashMap<Position, Skull>,
    /// The heads that can be seen from where the player is, the closest first
    in_range: Vec<Position>,
    entity_count: usize,
    last_player_position: Option<Vec3f>,
}

impl SkullCache {
    pub fn new(config: &GameplayConfig) -> Self {
        let distance = config.custom_skull_render_distance.min(MAX_RENDER_DISTANCE);
        Self {
            max_visible: config.max_visible_custom_skulls.max(0) as usize,
            culling_enabled: config.max_visible_custom_skulls != -1,
            render_distance_squared: distance * distance,
            skulls: HashMap::new(),
            in_range: Vec::new(),
            entity_count: 0,
            last_player_position: None,
        }
    }

    /// Returns whether the profile has a skin that can be shown. If not, nothing is changed.
    ///
    /// Ported from: `SkullCache.putSkull`
    pub fn put_skull(
        &mut self,
        session: &GeyserSession,
        position: Position,
        profile: &ResolvableProfile,
        state: BlockState,
    ) -> bool {
        let Some(skin) = profile_textures(profile).and_then(|textures| textures.skin) else {
            return false;
        };
        let skull = Skull {
            owner: profile.uuid,
            skin_hash: skin.hash().to_string(),
            skin_url: skin.url,
            state,
            block: None,
            entity: self.skulls.get_mut(&position).and_then(|skull| skull.entity.take()),
            distance_squared: 0,
        };
        self.skulls.insert(position, skull);
        self.show_skull(session, position);
        true
    }

    /// Shows a head that is new, or another block now
    fn show_skull(&mut self, session: &GeyserSession, position: Position) {
        let last_player_position = self.last_player_position;
        let Some(skull) = self.skulls.get_mut(&position) else { return };
        skull.block = defined_block(session, &skull.skin_hash, skull.state);
        if skull.block.is_some() {
            self.reassign_entity(session, position);
            return;
        }
        if skull.entity.is_some() {
            skull.update_entity(session, position);
            return;
        }
        if !self.culling_enabled {
            self.assign_entity(session, position);
            return;
        }
        let Some(player_position) = last_player_position else { return };
        skull.distance_squared = distance_squared(position, player_position);
        let distance_squared = skull.distance_squared;

        self.in_range.retain(|other| *other != position);
        if distance_squared >= self.render_distance_squared {
            return;
        }
        let index = self.in_range.partition_point(|other| self.skulls[other].distance_squared < distance_squared);
        self.in_range.insert(index, position);
        if index < self.max_visible {
            // The farthest one gives its entity to this one
            if let Some(farthest) = self.in_range.get(self.max_visible).copied() {
                self.free_entity(session, farthest);
            }
            self.assign_entity(session, position);
        }
    }

    /// Ported from: `SkullCache.removeSkull`
    pub fn remove_skull(&mut self, session: &GeyserSession, position: Position) {
        if self.skulls.contains_key(&position) {
            self.reassign_entity(session, position);
            self.skulls.remove(&position);
        }
    }

    /// Removes all heads of a chunk that is gone
    pub fn remove_chunk(&mut self, session: &GeyserSession, chunk_x: i32, chunk_z: i32) {
        let in_chunk = |&(x, _, z): &Position| (x >> 4, z >> 4) == (chunk_x, chunk_z);
        let gone: Vec<_> = self.skulls.keys().copied().filter(in_chunk).collect();
        for position in gone {
            self.remove_skull(session, position);
        }
    }

    /// A head turned, for example. Returns the block to show, if it's a defined one.
    ///
    /// Ported from: `SkullCache.updateSkull`
    pub fn update_skull(&mut self, session: &GeyserSession, position: Position, state: BlockState) -> Option<u32> {
        self.skulls.get_mut(&position)?.state = state;
        self.show_skull(session, position);
        self.defined_block(position)
    }

    /// The Bedrock block of a head, if it's one that the server owner has defined
    pub fn defined_block(&self, position: Position) -> Option<u32> {
        self.skulls.get(&position)?.block
    }

    /// Finds out again which heads are the closest ones. Has to be called when the player moved.
    ///
    /// Ported from: `SkullCache.updateVisibleSkulls`
    pub fn update_visible_skulls(&mut self, session: &GeyserSession) {
        if !self.culling_enabled {
            return;
        }
        let player_position = session.player_entity().base().position();
        // Small movements make no difference
        if self.last_player_position.is_some_and(|last| moved_squared(last, player_position) < 4.0) {
            return;
        }
        self.last_player_position = Some(player_position);

        self.in_range.clear();
        let mut out_of_range = Vec::new();
        for (position, skull) in &mut self.skulls {
            if skull.block.is_some() {
                continue;
            }
            skull.distance_squared = distance_squared(*position, player_position);
            if skull.distance_squared <= self.render_distance_squared {
                self.in_range.push(*position);
            } else {
                out_of_range.push(*position);
            }
        }
        self.in_range.sort_by_key(|position| self.skulls[position].distance_squared);

        // The ones that lose their entity go first, so there is room for the others
        let visible = self.in_range.len().min(self.max_visible);
        out_of_range.extend_from_slice(&self.in_range[visible..]);
        for position in out_of_range {
            self.free_entity(session, position);
        }
        for index in 0..visible {
            self.assign_entity(session, self.in_range[index]);
        }
    }

    fn assign_entity(&mut self, session: &GeyserSession, position: Position) {
        let has_room = !self.culling_enabled || self.entity_count < self.max_visible;
        let Some(skull) = self.skulls.get_mut(&position) else { return };
        if has_room && skull.entity.is_none() {
            skull.entity = Some(SkullPlayerEntity::spawn(session));
            skull.update_entity(session, position);
            self.entity_count += 1;
        }
    }

    /// Returns whether there was an entity
    fn free_entity(&mut self, session: &GeyserSession, position: Position) -> bool {
        let entity = self.skulls.get_mut(&position).and_then(|skull| skull.entity.take());
        if let Some(entity) = &entity {
            entity.despawn(session);
            self.entity_count -= 1;
        }
        entity.is_some()
    }

    fn reassign_entity(&mut self, session: &GeyserSession, position: Position) {
        let had_entity = self.free_entity(session, position);
        self.in_range.retain(|other| *other != position);
        if had_entity && self.culling_enabled {
            // The closest one without an entity gets it
            let next = self.max_visible.checked_sub(1).and_then(|index| self.in_range.get(index));
            if let Some(next) = next.copied() {
                self.assign_entity(session, next);
            }
        }
    }

    /// Moves all heads, and those that are seen on the client too
    pub(crate) fn shift(&mut self, session: &GeyserSession, by: Shift) {
        self.skulls = std::mem::take(&mut self.skulls).into_iter().map(|(at, it)| (by.block(at), it)).collect();
        self.in_range.iter_mut().for_each(|position| *position = by.block(*position));
        self.last_player_position = self.last_player_position.map(|position| by.vec(position));
        let mut shown: Vec<_> = self.skulls.iter().filter(|(_, skull)| skull.entity.is_some()).collect();
        shown.sort_unstable_by_key(|(position, _)| **position);
        shown.into_iter().for_each(|(position, skull)| skull.update_entity(session, *position));
    }

    /// Ported from: `SkullCache.clear`
    pub fn clear(&mut self, session: &GeyserSession) {
        for (_, skull) in self.skulls.drain() {
            if let Some(entity) = skull.entity {
                entity.despawn(session);
            }
        }
        self.in_range.clear();
        self.entity_count = 0;
        self.last_player_position = None;
    }
}

impl Skull {
    fn update_entity(&self, session: &GeyserSession, position: Position) {
        if let Some(entity) = &self.entity {
            entity.update(session, position, self.state, &self.skin_url, self.owner);
        }
    }
}

/// Ported from: `SkullCache.translateCustomSkull`
fn defined_block(session: &GeyserSession, skin_hash: &str, state: BlockState) -> Option<u32> {
    let skull = BlockRegistries::custom_skulls().get(&skin_hash.to_string())?;
    let bedrock_state = match state.facing() {
        Some(facing) => skull.wall_state(wall_skull_degrees(facing) as i32),
        None => skull.floor_state(state.number("rotation").unwrap_or_default()),
    };
    session.block_mappings()?.custom_state_id(skull.identifier(), &bedrock_state)
}

fn distance_squared((x, y, z): Position, to: Vec3f) -> i32 {
    let square = |a: i32, b: f32| (a - b.floor() as i32).pow(2);
    square(x, to.x) + square(y, to.y) + square(z, to.z)
}

fn moved_squared(from: Vec3f, to: Vec3f) -> f32 {
    (from.x - to.x).powi(2) + (from.y - to.y).powi(2) + (from.z - to.z).powi(2)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::atomic::{AtomicI32, Ordering};
    use std::time::Duration;

    use bedrock_protocol_rs::packet::{
        AddPlayerPacket, MoveMode, MovePlayerPacket, PlayerListAction, PlayerListPacket, RemoveEntityPacket,
        SetEntityDataPacket,
    };
    use bedrock_protocol_rs::types::{EntityDataValue, EntityFlag};
    use geyserite_protocol_java::data::component::ProfileProperty;

    use super::*;
    use crate::entity::player::PLAYER_OFFSET;
    use crate::level::block::java_block::state;
    use crate::registry::custom_types::CustomSkull;
    use crate::registry::populator::block::mappings_with_blocks;
    use crate::skin::web::testing::{answer_skin, requests, textures_property};
    use bedrock_protocol_rs::Connection;

    /// Versions that don't exist, so every test has its own mappings
    static NEXT_PROTOCOL: AtomicI32 = AtomicI32::new(9000);

    async fn session() -> Arc<GeyserSession> {
        let session = Arc::new(GeyserSession::for_test().await);
        session.set_self_ref(&session);
        session
    }

    /// A session that has the head with this skin as a block of its own
    pub(crate) async fn session_with_defined_head(skin_hash: &str) -> Arc<GeyserSession> {
        let skull = CustomSkull::new(skin_hash).unwrap();
        let block: Arc<dyn geyserite_api::CustomBlockData> = skull.block.clone();
        let mappings = mappings_with_blocks(&[block]);
        BlockRegistries::custom_skulls().insert(skin_hash.to_string(), Arc::new(skull));
        let protocol = NEXT_PROTOCOL.fetch_add(1, Ordering::Relaxed);
        BlockRegistries::blocks().register(protocol, Arc::new(mappings));

        let translators = crate::translator::inventory::InventoryTranslatorRegistry::new();
        let connection = Connection::for_test().await;
        let session = GeyserSession::new(connection, protocol, Arc::new(translators));
        let session = Arc::new(session);
        session.set_self_ref(&session);
        session
    }

    /// The block of this head in the palette of the session
    pub(crate) fn defined_head(session: &GeyserSession, skin_hash: &str, rotation: i32) -> u32 {
        let skull = CustomSkull::new(skin_hash).unwrap();
        let mappings = session.block_mappings().unwrap();
        mappings.custom_state_id(skull.identifier(), &skull.floor_state(rotation)).unwrap()
    }

    fn cache(max_visible_custom_skulls: i32, custom_skull_render_distance: i32) -> SkullCache {
        SkullCache::new(&GameplayConfig {
            max_visible_custom_skulls,
            custom_skull_render_distance,
            ..Default::default()
        })
    }

    fn profile(textures: String) -> ResolvableProfile {
        ResolvableProfile {
            name: Some("Alex".to_string()),
            uuid: Some(Uuid::nil()),
            properties: vec![ProfileProperty { name: "textures".to_string(), value: textures, signature: None }],
            ..Default::default()
        }
    }

    fn head_on_floor(rotation: &str) -> BlockState {
        state("player_head", &[("rotation", rotation)])
    }

    fn put(cache: &mut SkullCache, session: &GeyserSession, x: i32) {
        let profile = profile(textures_property("nobody"));
        assert!(cache.put_skull(session, (x, 64, 0), &profile, head_on_floor("0")));
    }

    fn walk_to(cache: &mut SkullCache, session: &GeyserSession, x: f32) {
        let position = Vec3f::new(x, 64.0, 0.5);
        session.player_entity().base().set_position(position);
        cache.update_visible_skulls(session);
    }

    /// The x coordinates of the heads that are there for Bedrock
    fn shown(cache: &SkullCache) -> Vec<i32> {
        let skulls = cache.skulls.iter().filter(|(_, skull)| skull.entity.is_some());
        let mut shown: Vec<_> = skulls.map(|((x, _, _), _)| *x).collect();
        shown.sort_unstable();
        assert_eq!(shown.len(), cache.entity_count);
        shown
    }

    #[tokio::test]
    async fn only_the_closest_heads_are_shown() {
        let session = session().await;
        let mut cache = cache(2, 32);
        for x in [0, 10, 20, 40] {
            put(&mut cache, &session, x);
        }
        // Nobody knows yet where the player is
        assert!(shown(&cache).is_empty());

        walk_to(&mut cache, &session, 0.0);
        assert_eq!(shown(&cache), [0, 10]);
        assert_eq!(session.take_sent::<AddPlayerPacket>().len(), 2);

        // Too short to make a difference
        walk_to(&mut cache, &session, 1.0);
        walk_to(&mut cache, &session, 15.0);
        assert_eq!(shown(&cache), [10, 20]);
        assert_eq!(session.take_sent::<AddPlayerPacket>().len(), 1);
        assert_eq!(session.take_sent::<RemoveEntityPacket>().len(), 1);

        walk_to(&mut cache, &session, 100.0);
        assert!(shown(&cache).is_empty());
        assert_eq!(session.take_sent::<RemoveEntityPacket>().len(), 2);
    }

    #[tokio::test]
    async fn a_close_new_head_takes_the_place_of_the_farthest() {
        let session = session().await;
        let mut cache = cache(2, 32);
        walk_to(&mut cache, &session, 0.0);
        for x in [5, 10, 20] {
            put(&mut cache, &session, x);
        }
        assert_eq!(shown(&cache), [5, 10]);
        put(&mut cache, &session, 1);
        assert_eq!(shown(&cache), [1, 5]);
        // Not in range
        put(&mut cache, &session, 32);
        assert_eq!(shown(&cache), [1, 5]);

        // The next one gets the free place
        cache.remove_skull(&session, (5, 64, 0));
        assert_eq!(shown(&cache), [1, 10]);
        cache.remove_skull(&session, (20, 64, 0));
        assert_eq!(shown(&cache), [1, 10]);
    }

    #[tokio::test]
    async fn heads_are_gone_with_their_chunk_or_the_dimension() {
        let session = session().await;
        let mut cache = cache(-1, 32);
        // Without a limit the position of the player doesn't matter
        for x in [-1, 0, 15, 16] {
            put(&mut cache, &session, x);
        }
        assert_eq!(shown(&cache), [-1, 0, 15, 16]);
        cache.remove_chunk(&session, 0, 0);
        assert_eq!(shown(&cache), [-1, 16]);
        assert_eq!(session.take_sent::<RemoveEntityPacket>().len(), 2);
        cache.clear(&session);
        assert!(shown(&cache).is_empty());
        assert_eq!(session.take_sent::<RemoveEntityPacket>().len(), 2);
    }

    #[tokio::test]
    async fn a_profile_without_a_skin_changes_nothing() {
        let session = session().await;
        let mut cache = cache(-1, 32);
        put(&mut cache, &session, 0);
        for textures in ["not base64!", "e30="] {
            let profile = profile(textures.to_string());
            assert!(!cache.put_skull(&session, (0, 64, 0), &profile, head_on_floor("0")));
        }
        assert_eq!(shown(&cache), [0]);
    }

    /// What the client was told about whether the head can be seen
    fn invisible(session: &GeyserSession) -> Vec<bool> {
        let packets = session.take_sent::<SetEntityDataPacket>();
        packets.into_iter().map(|packet| packet.metadata.has_flag(EntityFlag::Invisible)).collect()
    }

    #[tokio::test(start_paused = true)]
    async fn a_head_can_be_seen_once_it_has_its_skin() {
        let session = session().await;
        let mut cache = cache(-1, 32);
        let head = profile(answer_skin("red_head", [255, 0, 0, 255]));
        assert!(cache.put_skull(&session, (1, 64, -2), &head, head_on_floor("4")));

        let [player] = &session.take_sent::<AddPlayerPacket>()[..] else { panic!() };
        assert!(player.metadata.has_flag(EntityFlag::Invisible));
        assert_eq!(player.metadata.entries[&38], EntityDataValue::Float(1.08));
        assert_eq!(player.username, "");
        let [teleport, look] = &session.take_sent::<MovePlayerPacket>()[..] else { panic!() };
        assert_eq!((teleport.mode, look.mode), (MoveMode::Teleport, MoveMode::Normal));
        for packet in [teleport, look] {
            let position = &packet.position;
            assert_eq!((position.x, position.z), (1.5, -1.5));
            assert!((position.y - (63.99 + PLAYER_OFFSET)).abs() < 1e-4);
            assert_eq!((packet.rotation.y, packet.rotation.z), (270.0, 270.0));
        }

        tokio::time::sleep(Duration::from_millis(400)).await;
        assert_eq!(invisible(&session), [false]);
        let [add, remove] = &session.take_sent::<PlayerListPacket>()[..] else { panic!() };
        let PlayerListAction::Add(entries) = &add.action else { panic!() };
        assert_eq!(entries[0].uuid, player.uuid);
        assert_eq!(entries[0].skin.skin_data[..4], [255, 0, 0, 255]);
        assert!(entries[0].skin.skin_resource_patch.contains("geometry.humanoid.customskull"));
        assert!(matches!(&remove.action, PlayerListAction::Remove(uuids) if uuids[..] == [player.uuid]));

        // It turned, but it's still the same head
        assert_eq!(cache.update_skull(&session, (1, 64, -2), head_on_floor("8")), None);
        assert_eq!(session.take_sent::<MovePlayerPacket>()[0].rotation.y, 0.0);
        assert!(invisible(&session).is_empty());

        // Another one is hidden until it's loaded
        let other = profile(answer_skin("blue_head", [0, 0, 255, 255]));
        assert!(cache.put_skull(&session, (1, 64, -2), &other, head_on_floor("8")));
        assert_eq!(invisible(&session), [true]);
        cache.remove_skull(&session, (1, 64, -2));
        tokio::time::sleep(Duration::from_millis(400)).await;
        assert!(invisible(&session).is_empty());
        let url = |texture| format!("https://textures.minecraft.net/texture/{texture}");
        assert_eq!(requests(&url("red_head")), 1);
    }

    #[tokio::test]
    async fn a_head_at_a_wall_touches_it() {
        let session = session().await;
        let mut cache = cache(-1, 32);
        let head = profile(textures_property("nobody"));
        for (facing, x, z, yaw) in [
            ("north", 0.5, 0.74, 180.0),
            ("south", 0.5, 0.26, 0.0),
            ("west", 0.74, 0.5, 90.0),
            ("east", 0.26, 0.5, 270.0),
        ] {
            let wall = state("player_wall_head", &[("facing", facing)]);
            assert!(cache.put_skull(&session, (0, 0, 0), &head, wall));
            let packet = &session.take_sent::<MovePlayerPacket>()[0];
            let position = &packet.position;
            assert!((position.x - x).abs() < 1e-4 && (position.z - z).abs() < 1e-4, "{facing}");
            assert!((position.y - (0.24 + PLAYER_OFFSET)).abs() < 1e-4);
            assert_eq!(packet.rotation.y, yaw);
        }
    }

    #[tokio::test]
    async fn a_defined_head_is_a_block_instead_of_an_entity() {
        let session = session_with_defined_head("d0d0cafe").await;
        let mut cache = cache(1, 32);
        walk_to(&mut cache, &session, 0.0);
        put(&mut cache, &session, 0);
        put(&mut cache, &session, 5);
        assert_eq!(shown(&cache), [0]);

        let defined = profile(textures_property("d0d0cafe"));
        assert!(cache.put_skull(&session, (0, 64, 0), &defined, head_on_floor("3")));
        let block = |rotation| Some(defined_head(&session, "d0d0cafe", rotation));
        assert_eq!(cache.defined_block((0, 64, 0)), block(3));
        assert_eq!(shown(&cache), [5]);
        let turned = cache.update_skull(&session, (0, 64, 0), head_on_floor("9"));
        assert_eq!(turned, block(9));

        walk_to(&mut cache, &session, 10.0);
        walk_to(&mut cache, &session, 0.0);
        assert_eq!(shown(&cache), [5]);
    }
}
