//! Skull cache for managing player head block entities
//!
//! Ported from: org/geysermc/geyser/session/cache/SkullCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/SkullCache.java
//!
//! Manages custom player skulls by:
//! - Tracking skull positions and texture properties
//! - Distance-based culling to limit visible skull entities
//! - Managing SkullPlayerEntity instances for rendering

use std::collections::HashMap;
use uuid::Uuid;

/// Position in the world (block coordinates)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl BlockPos {
    pub fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    /// Calculate squared distance to a position (avoids sqrt)
    pub fn distance_squared(&self, x: f32, y: f32, z: f32) -> f32 {
        let dx = self.x as f32 - x;
        let dy = self.y as f32 - y;
        let dz = self.z as f32 - z;
        dx * dx + dy * dy + dz * dz
    }
}

/// A skull block entity with its texture and rendering information
#[derive(Debug, Clone)]
pub struct Skull {
    /// Position in the world
    pub position: BlockPos,
    /// UUID of the skull's owner (if known)
    pub uuid: Option<Uuid>,
    /// Base64-encoded texture property
    pub textures_property: Option<String>,
    /// Hash of the skin texture URL (for custom skull lookup)
    pub skin_hash: Option<String>,
    /// Java block state ID
    pub block_state: i32,
    /// Geyser entity ID for the skull entity (if spawned)
    pub entity_id: Option<u64>,
    /// Squared distance from player (for culling)
    pub distance_squared: f32,
}

impl Skull {
    /// Create a new skull at the given position
    pub fn new(position: BlockPos, block_state: i32) -> Self {
        Self {
            position,
            uuid: None,
            textures_property: None,
            skin_hash: None,
            block_state,
            entity_id: None,
            distance_squared: f32::MAX,
        }
    }

    /// Check if this skull has a spawned entity
    pub fn has_entity(&self) -> bool {
        self.entity_id.is_some()
    }
}

/// Cache for managing player skull block entities
pub struct SkullCache {
    /// All known skulls by position
    skulls: HashMap<BlockPos, Skull>,
    /// Skulls within render distance (sorted by distance)
    in_range_skulls: Vec<BlockPos>,
    /// Maximum visible custom skulls (-1 = unlimited)
    max_visible_skulls: i32,
    /// Whether culling is enabled
    culling_enabled: bool,
    /// Render distance squared (64 blocks max, like vanilla)
    render_distance_squared: f32,
    /// Total number of skull entities currently spawned
    total_skull_entities: u32,
    /// Last known player position (for distance calculations)
    last_player_position: Option<(f32, f32, f32)>,
    /// Next entity ID generator (callback)
    next_entity_id: u64,
}

impl SkullCache {
    /// Create a new skull cache with config settings
    pub fn new(max_visible_skulls: i32, render_distance: i32) -> Self {
        let culling_enabled = max_visible_skulls != -1;
        // Normal skulls are not rendered beyond 64 blocks
        let distance = render_distance.min(64);
        let render_distance_squared = (distance * distance) as f32;

        Self {
            skulls: HashMap::new(),
            in_range_skulls: Vec::new(),
            max_visible_skulls,
            culling_enabled,
            render_distance_squared,
            total_skull_entities: 0,
            last_player_position: None,
            next_entity_id: 1,
        }
    }

    /// Create with default settings (128 max skulls, 32 block distance)
    pub fn default() -> Self {
        Self::new(128, 32)
    }

    /// Get the next entity ID for skull entities
    pub fn get_next_entity_id(&mut self) -> u64 {
        let id = self.next_entity_id;
        self.next_entity_id += 1;
        id
    }

    /// Set the next entity ID (for sync with main entity cache)
    pub fn set_next_entity_id(&mut self, id: u64) {
        self.next_entity_id = id;
    }

    /// Add or update a skull at the given position
    pub fn put_skull(
        &mut self,
        position: BlockPos,
        uuid: Option<Uuid>,
        textures_property: Option<String>,
        block_state: i32,
    ) -> &mut Skull {
        let skull = self.skulls.entry(position).or_insert_with(|| Skull::new(position, block_state));

        skull.uuid = uuid;
        skull.block_state = block_state;

        // Update textures if changed
        if skull.textures_property != textures_property {
            skull.textures_property = textures_property.clone();
            skull.skin_hash = textures_property.and_then(|tex| extract_skin_hash(&tex));
        }

        // Update distance if we have a player position
        if let Some((px, py, pz)) = self.last_player_position {
            skull.distance_squared = position.distance_squared(px, py, pz);
        }

        skull
    }

    /// Remove a skull at the given position
    ///
    /// Returns the removed skull and whether we need to reassign entities
    pub fn remove_skull(&mut self, position: &BlockPos) -> Option<(Skull, bool)> {
        if let Some(skull) = self.skulls.remove(position) {
            let had_entity = skull.has_entity();
            if had_entity {
                self.total_skull_entities = self.total_skull_entities.saturating_sub(1);
            }

            // Remove from in-range list
            self.in_range_skulls.retain(|p| p != position);

            // If had entity and culling enabled, may need to reassign
            let needs_reassign = had_entity && self.culling_enabled
                && self.in_range_skulls.len() >= self.max_visible_skulls as usize;

            Some((skull, needs_reassign))
        } else {
            None
        }
    }

    /// Get the skull at position that should receive a reassigned entity (after removal)
    pub fn get_reassignment_target(&self) -> Option<&BlockPos> {
        if !self.culling_enabled {
            return None;
        }
        // Get the skull at max_visible_skulls - 1 (now first without entity)
        let idx = (self.max_visible_skulls - 1) as usize;
        if idx < self.in_range_skulls.len() {
            // Check if this skull doesn't have an entity
            let pos = &self.in_range_skulls[idx];
            if let Some(skull) = self.skulls.get(pos) {
                if !skull.has_entity() {
                    return Some(pos);
                }
            }
        }
        None
    }

    /// Get a skull at the given position
    pub fn get_skull(&self, position: &BlockPos) -> Option<&Skull> {
        self.skulls.get(position)
    }

    /// Get a mutable skull at the given position
    pub fn get_skull_mut(&mut self, position: &BlockPos) -> Option<&mut Skull> {
        self.skulls.get_mut(position)
    }

    /// Get all skull positions in a specific chunk
    ///
    /// Returns positions of skulls whose block coordinates fall within the given chunk.
    /// A chunk is 16x16 blocks in X/Z coordinates.
    pub fn positions_in_chunk(&self, chunk_x: i32, chunk_z: i32) -> Vec<BlockPos> {
        self.skulls
            .keys()
            .filter(|pos| {
                // Convert block position to chunk position
                let pos_chunk_x = pos.x >> 4; // Same as pos.x / 16 but handles negatives correctly
                let pos_chunk_z = pos.z >> 4;
                pos_chunk_x == chunk_x && pos_chunk_z == chunk_z
            })
            .copied()
            .collect()
    }

    /// Update the player's position for distance culling
    pub fn update_player_position(&mut self, x: f32, y: f32, z: f32) {
        // Don't recalculate for small movements
        if let Some((lx, ly, lz)) = self.last_player_position {
            let dist_sq = (x - lx).powi(2) + (y - ly).powi(2) + (z - lz).powi(2);
            if dist_sq < 4.0 {
                return;
            }
        }

        self.last_player_position = Some((x, y, z));

        if !self.culling_enabled {
            return;
        }

        // Update distances for all skulls
        for skull in self.skulls.values_mut() {
            skull.distance_squared = skull.position.distance_squared(x, y, z);
        }
    }

    /// Get all skulls within render distance, sorted by distance
    pub fn get_visible_skulls(&self) -> Vec<&Skull> {
        let mut visible: Vec<_> = self.skulls
            .values()
            .filter(|s| s.distance_squared <= self.render_distance_squared)
            .collect();

        visible.sort_by(|a, b| {
            a.distance_squared.partial_cmp(&b.distance_squared).unwrap_or(std::cmp::Ordering::Equal)
        });

        if self.culling_enabled && self.max_visible_skulls > 0 {
            visible.truncate(self.max_visible_skulls as usize);
        }

        visible
    }

    /// Assign an entity ID to a skull
    pub fn assign_entity(&mut self, position: &BlockPos, entity_id: u64) {
        if let Some(skull) = self.skulls.get_mut(position) {
            if skull.entity_id.is_none() {
                self.total_skull_entities += 1;
            }
            skull.entity_id = Some(entity_id);
        }
    }

    /// Remove the entity from a skull
    pub fn free_entity(&mut self, position: &BlockPos) -> Option<u64> {
        if let Some(skull) = self.skulls.get_mut(position) {
            if let Some(entity_id) = skull.entity_id.take() {
                self.total_skull_entities = self.total_skull_entities.saturating_sub(1);
                return Some(entity_id);
            }
        }
        None
    }

    /// Get the total number of spawned skull entities
    pub fn total_entities(&self) -> u32 {
        self.total_skull_entities
    }

    /// Check if we can spawn more skull entities
    pub fn can_spawn_entity(&self) -> bool {
        !self.culling_enabled || (self.total_skull_entities as i32) < self.max_visible_skulls
    }

    /// Update visible skulls based on player position
    ///
    /// Returns lists of skulls to spawn and despawn entities for.
    /// Call this after player moves to update entity visibility.
    pub fn update_visible_skulls(&mut self) -> (Vec<BlockPos>, Vec<BlockPos>) {
        let mut to_spawn = Vec::new();
        let mut to_despawn = Vec::new();

        if !self.culling_enabled {
            return (to_spawn, to_despawn);
        }

        let Some((px, py, pz)) = self.last_player_position else {
            return (to_spawn, to_despawn);
        };

        // Rebuild in-range list
        self.in_range_skulls.clear();
        for (pos, skull) in &mut self.skulls {
            skull.distance_squared = pos.distance_squared(px, py, pz);
            if skull.distance_squared <= self.render_distance_squared {
                self.in_range_skulls.push(*pos);
            } else if skull.has_entity() {
                // Out of range, despawn
                to_despawn.push(*pos);
            }
        }

        // Sort by distance
        let skulls = &self.skulls;
        self.in_range_skulls.sort_by(|a, b| {
            let dist_a = skulls.get(a).map(|s| s.distance_squared).unwrap_or(f32::MAX);
            let dist_b = skulls.get(b).map(|s| s.distance_squared).unwrap_or(f32::MAX);
            dist_a.partial_cmp(&dist_b).unwrap_or(std::cmp::Ordering::Equal)
        });

        // Determine which skulls should have entities
        for (i, pos) in self.in_range_skulls.iter().enumerate() {
            if let Some(skull) = self.skulls.get(pos) {
                if i < self.max_visible_skulls as usize {
                    // Should have entity
                    if !skull.has_entity() {
                        to_spawn.push(*pos);
                    }
                } else {
                    // Should not have entity
                    if skull.has_entity() {
                        to_despawn.push(*pos);
                    }
                }
            }
        }

        (to_spawn, to_despawn)
    }

    /// Clear all skulls
    ///
    /// Returns entity IDs that should be despawned.
    pub fn clear(&mut self) -> Vec<u64> {
        let entity_ids: Vec<u64> = self.skulls
            .values()
            .filter_map(|s| s.entity_id)
            .collect();

        self.skulls.clear();
        self.in_range_skulls.clear();
        self.total_skull_entities = 0;
        self.last_player_position = None;

        entity_ids
    }

    /// Get the number of tracked skulls
    pub fn len(&self) -> usize {
        self.skulls.len()
    }

    /// Check if the cache is empty
    pub fn is_empty(&self) -> bool {
        self.skulls.is_empty()
    }
}

/// Extract the skin hash from a base64-encoded textures property
fn extract_skin_hash(textures_property: &str) -> Option<String> {
    // The textures property is base64-encoded JSON
    // We need to decode it and extract the skin URL hash
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(textures_property)
        .ok()?;

    let json: serde_json::Value = serde_json::from_slice(&decoded).ok()?;

    // Navigate to textures.SKIN.url
    let skin_url = json
        .get("textures")?
        .get("SKIN")?
        .get("url")?
        .as_str()?;

    // The hash is the last part of the URL (after the last '/')
    skin_url.rsplit('/').next().map(|s| s.to_string())
}

use base64::Engine;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_skull_cache_basic() {
        let mut cache = SkullCache::default();

        let pos = BlockPos::new(10, 64, 20);
        cache.put_skull(pos, Some(Uuid::nil()), None, 1234);

        assert!(cache.get_skull(&pos).is_some());
        assert_eq!(cache.len(), 1);

        let result = cache.remove_skull(&pos);
        assert!(result.is_some());
        assert!(cache.get_skull(&pos).is_none());
        assert_eq!(cache.len(), 0);
    }

    #[test]
    fn test_block_pos_distance() {
        let pos = BlockPos::new(0, 64, 0);
        let dist_sq = pos.distance_squared(3.0, 64.0, 4.0);
        assert_eq!(dist_sq, 25.0); // 3^2 + 0^2 + 4^2 = 9 + 16 = 25
    }

    #[test]
    fn test_entity_tracking() {
        let mut cache = SkullCache::new(-1, 64); // Unlimited skulls
        let pos = BlockPos::new(0, 64, 0);

        cache.put_skull(pos, None, None, 1234);
        assert!(cache.can_spawn_entity());
        assert_eq!(cache.total_entities(), 0);

        cache.assign_entity(&pos, 12345);
        assert_eq!(cache.total_entities(), 1);

        let entity_id = cache.free_entity(&pos);
        assert_eq!(entity_id, Some(12345));
        assert_eq!(cache.total_entities(), 0);
    }

    #[test]
    fn test_culling() {
        let mut cache = SkullCache::new(2, 64); // Max 2 skulls

        cache.update_player_position(0.0, 64.0, 0.0);

        // Add 3 skulls at different distances
        let pos1 = BlockPos::new(10, 64, 0);
        let pos2 = BlockPos::new(20, 64, 0);
        let pos3 = BlockPos::new(30, 64, 0);

        cache.put_skull(pos1, None, None, 1);
        cache.put_skull(pos2, None, None, 2);
        cache.put_skull(pos3, None, None, 3);

        let visible = cache.get_visible_skulls();
        assert_eq!(visible.len(), 2); // Should only return 2 (max_visible_skulls)

        // The closest skulls should be returned
        assert_eq!(visible[0].position, pos1);
        assert_eq!(visible[1].position, pos2);
    }

    #[test]
    fn test_update_visible_skulls() {
        let mut cache = SkullCache::new(2, 64); // Max 2 skulls

        // Add 3 skulls
        let pos1 = BlockPos::new(10, 64, 0);
        let pos2 = BlockPos::new(20, 64, 0);
        let pos3 = BlockPos::new(30, 64, 0);

        cache.put_skull(pos1, None, None, 1);
        cache.put_skull(pos2, None, None, 2);
        cache.put_skull(pos3, None, None, 3);

        // Update player position and get spawn/despawn lists
        cache.update_player_position(0.0, 64.0, 0.0);
        let (to_spawn, to_despawn) = cache.update_visible_skulls();

        // Should spawn entities for 2 closest skulls
        assert_eq!(to_spawn.len(), 2);
        assert!(to_spawn.contains(&pos1));
        assert!(to_spawn.contains(&pos2));
        assert!(to_despawn.is_empty());
    }

    #[test]
    fn test_entity_id_generation() {
        let mut cache = SkullCache::default();

        let id1 = cache.get_next_entity_id();
        let id2 = cache.get_next_entity_id();
        let id3 = cache.get_next_entity_id();

        assert_eq!(id1, 1);
        assert_eq!(id2, 2);
        assert_eq!(id3, 3);
    }

    #[test]
    fn test_clear_returns_entities() {
        let mut cache = SkullCache::default();

        let pos1 = BlockPos::new(10, 64, 0);
        let pos2 = BlockPos::new(20, 64, 0);

        cache.put_skull(pos1, None, None, 1);
        cache.put_skull(pos2, None, None, 2);

        cache.assign_entity(&pos1, 100);
        cache.assign_entity(&pos2, 200);

        let entity_ids = cache.clear();
        assert_eq!(entity_ids.len(), 2);
        assert!(entity_ids.contains(&100));
        assert!(entity_ids.contains(&200));
        assert!(cache.is_empty());
    }
}
