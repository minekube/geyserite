//! Skull cache for custom player head skins
//!
//! Ported from: org/geysermc/geyser/session/cache/SkullCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/SkullCache.java
//!
//! This module handles:
//! - Caching custom skull blocks with their skin textures
//! - Managing skull block definitions for Bedrock
//! - Tracking skull positions in the world

use std::collections::HashMap;
use parking_lot::RwLock;
use uuid::Uuid;

// SkinProfile used for documentation/API purposes

/// Data for a single skull block
#[derive(Debug, Clone)]
pub struct SkullData {
    /// Position (x, y, z)
    pub position: (i32, i32, i32),
    /// Skin texture URL
    pub texture_url: String,
    /// Player UUID (if known)
    pub uuid: Option<Uuid>,
    /// Player username (if known)
    pub username: Option<String>,
    /// Skull type (0=skeleton, 1=wither_skeleton, 2=zombie, 3=player, 4=creeper, 5=dragon)
    pub skull_type: u8,
    /// Rotation (0-15, where 0 is south and each increment is 22.5 degrees clockwise)
    pub rotation: u8,
    /// Whether this skull is on a wall (uses wall_rotation instead)
    pub on_wall: bool,
    /// Wall direction (0=north, 1=south, 2=west, 3=east) - only used if on_wall is true
    pub wall_direction: u8,
}

impl SkullData {
    /// Create skull data for a player skull
    pub fn player_skull(
        position: (i32, i32, i32),
        texture_url: String,
        uuid: Option<Uuid>,
        username: Option<String>,
        rotation: u8,
    ) -> Self {
        Self {
            position,
            texture_url,
            uuid,
            username,
            skull_type: 3, // Player
            rotation,
            on_wall: false,
            wall_direction: 0,
        }
    }

    /// Create skull data for a wall-mounted player skull
    pub fn wall_player_skull(
        position: (i32, i32, i32),
        texture_url: String,
        uuid: Option<Uuid>,
        username: Option<String>,
        wall_direction: u8,
    ) -> Self {
        Self {
            position,
            texture_url,
            uuid,
            username,
            skull_type: 3, // Player
            rotation: 0,
            on_wall: true,
            wall_direction,
        }
    }
}

/// Cached skull with Bedrock block runtime ID
#[derive(Debug, Clone)]
pub struct CachedSkull {
    /// The skull data
    pub data: SkullData,
    /// Bedrock custom block runtime ID (if custom skulls enabled)
    pub block_runtime_id: Option<i32>,
    /// Whether the skin has been resolved
    pub skin_resolved: bool,
}

impl CachedSkull {
    /// Create a new cached skull
    pub fn new(data: SkullData) -> Self {
        Self {
            data,
            block_runtime_id: None,
            skin_resolved: false,
        }
    }

    /// Mark skin as resolved with block ID
    pub fn set_resolved(&mut self, block_runtime_id: i32) {
        self.skin_resolved = true;
        self.block_runtime_id = Some(block_runtime_id);
    }
}

/// Cache for skull blocks in the world
pub struct SkullCache {
    /// Skulls indexed by position (x, y, z)
    skulls: RwLock<HashMap<(i32, i32, i32), CachedSkull>>,
    /// Skulls indexed by texture URL (for deduplication)
    skulls_by_texture: RwLock<HashMap<String, Vec<(i32, i32, i32)>>>,
    /// Next custom block runtime ID to assign
    next_block_id: RwLock<i32>,
    /// Maximum number of custom skull blocks to track
    max_skulls: usize,
}

impl SkullCache {
    /// Create a new skull cache
    pub fn new() -> Self {
        Self {
            skulls: RwLock::new(HashMap::new()),
            skulls_by_texture: RwLock::new(HashMap::new()),
            next_block_id: RwLock::new(10000), // Start at a high ID to avoid conflicts
            max_skulls: 128, // Default max skulls
        }
    }

    /// Create with custom max skulls
    pub fn with_max_skulls(max_skulls: usize) -> Self {
        Self {
            skulls: RwLock::new(HashMap::new()),
            skulls_by_texture: RwLock::new(HashMap::new()),
            next_block_id: RwLock::new(10000),
            max_skulls,
        }
    }

    /// Add a skull to the cache
    ///
    /// Returns the cached skull with assigned block ID if applicable
    pub fn add_skull(&self, data: SkullData) -> Option<CachedSkull> {
        let pos = data.position;
        let texture_url = data.texture_url.clone();

        // Check if we're at max capacity
        let current_count = self.skulls.read().len();
        if current_count >= self.max_skulls {
            tracing::debug!(
                "Skull cache full ({}/{}), not adding skull at {:?}",
                current_count,
                self.max_skulls,
                pos
            );
            return None;
        }

        let mut skull = CachedSkull::new(data);

        // Assign a block runtime ID
        let block_id = {
            let mut id = self.next_block_id.write();
            let current = *id;
            *id += 1;
            current
        };
        skull.set_resolved(block_id);

        // Add to position map
        self.skulls.write().insert(pos, skull.clone());

        // Add to texture map for deduplication
        self.skulls_by_texture
            .write()
            .entry(texture_url)
            .or_insert_with(Vec::new)
            .push(pos);

        Some(skull)
    }

    /// Get a skull at a position
    pub fn get_skull(&self, position: (i32, i32, i32)) -> Option<CachedSkull> {
        self.skulls.read().get(&position).cloned()
    }

    /// Remove a skull from the cache
    pub fn remove_skull(&self, position: (i32, i32, i32)) -> Option<CachedSkull> {
        let skull = self.skulls.write().remove(&position)?;

        // Remove from texture map (single write lock to avoid deadlock)
        let mut texture_map = self.skulls_by_texture.write();
        let should_remove = if let Some(positions) = texture_map.get_mut(&skull.data.texture_url) {
            positions.retain(|p| *p != position);
            positions.is_empty()
        } else {
            false
        };
        if should_remove {
            texture_map.remove(&skull.data.texture_url);
        }

        Some(skull)
    }

    /// Check if a skull exists at a position
    pub fn has_skull(&self, position: (i32, i32, i32)) -> bool {
        self.skulls.read().contains_key(&position)
    }

    /// Get all skulls with a given texture URL
    pub fn get_skulls_by_texture(&self, texture_url: &str) -> Vec<CachedSkull> {
        let positions = self.skulls_by_texture.read()
            .get(texture_url)
            .cloned()
            .unwrap_or_default();

        let skulls = self.skulls.read();
        positions.iter()
            .filter_map(|pos| skulls.get(pos).cloned())
            .collect()
    }

    /// Get the number of cached skulls
    pub fn len(&self) -> usize {
        self.skulls.read().len()
    }

    /// Check if cache is empty
    pub fn is_empty(&self) -> bool {
        self.skulls.read().is_empty()
    }

    /// Clear all cached skulls
    pub fn clear(&self) {
        self.skulls.write().clear();
        self.skulls_by_texture.write().clear();
    }

    /// Remove all skulls in a chunk
    pub fn clear_chunk(&self, chunk_x: i32, chunk_z: i32) {
        let to_remove: Vec<(i32, i32, i32)> = self.skulls.read()
            .keys()
            .filter(|(x, _, z)| {
                (*x >> 4) == chunk_x && (*z >> 4) == chunk_z
            })
            .copied()
            .collect();

        for pos in to_remove {
            self.remove_skull(pos);
        }
    }

    /// Update skull when the skin texture is resolved
    pub fn update_skull_texture(
        &self,
        position: (i32, i32, i32),
        block_runtime_id: i32,
    ) -> Option<CachedSkull> {
        let mut skulls = self.skulls.write();
        if let Some(skull) = skulls.get_mut(&position) {
            skull.set_resolved(block_runtime_id);
            return Some(skull.clone());
        }
        None
    }
}

impl Default for SkullCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_skull_data_creation() {
        let skull = SkullData::player_skull(
            (100, 64, 200),
            "http://textures.minecraft.net/texture/abc123".to_string(),
            Some(Uuid::new_v4()),
            Some("TestPlayer".to_string()),
            8,
        );

        assert_eq!(skull.position, (100, 64, 200));
        assert_eq!(skull.skull_type, 3); // Player
        assert_eq!(skull.rotation, 8);
        assert!(!skull.on_wall);
    }

    #[test]
    fn test_wall_skull_data() {
        let skull = SkullData::wall_player_skull(
            (100, 64, 200),
            "http://textures.minecraft.net/texture/abc123".to_string(),
            None,
            None,
            2, // West
        );

        assert!(skull.on_wall);
        assert_eq!(skull.wall_direction, 2);
    }

    #[test]
    fn test_skull_cache_add_and_get() {
        let cache = SkullCache::new();
        let pos = (100, 64, 200);

        let data = SkullData::player_skull(
            pos,
            "http://textures.minecraft.net/texture/abc123".to_string(),
            None,
            None,
            0,
        );

        let cached = cache.add_skull(data);
        assert!(cached.is_some());
        assert!(cached.as_ref().unwrap().skin_resolved);
        assert!(cached.as_ref().unwrap().block_runtime_id.is_some());

        // Should be retrievable
        let retrieved = cache.get_skull(pos);
        assert!(retrieved.is_some());
    }

    #[test]
    fn test_skull_cache_remove() {
        let cache = SkullCache::new();
        let pos = (100, 64, 200);

        let data = SkullData::player_skull(
            pos,
            "http://textures.minecraft.net/texture/abc123".to_string(),
            None,
            None,
            0,
        );

        cache.add_skull(data);
        assert!(cache.has_skull(pos));

        cache.remove_skull(pos);
        assert!(!cache.has_skull(pos));
    }

    #[test]
    fn test_skull_cache_max_skulls() {
        let cache = SkullCache::with_max_skulls(2);

        for i in 0..3 {
            let data = SkullData::player_skull(
                (i, 64, 0),
                format!("http://textures.minecraft.net/texture/{}", i),
                None,
                None,
                0,
            );
            cache.add_skull(data);
        }

        // Should only have 2 skulls
        assert_eq!(cache.len(), 2);
    }

    #[test]
    fn test_skull_cache_clear_chunk() {
        let cache = SkullCache::new();

        // Add skulls in different chunks
        // Chunk (0, 0)
        cache.add_skull(SkullData::player_skull((0, 64, 0), "t1".to_string(), None, None, 0));
        cache.add_skull(SkullData::player_skull((8, 64, 8), "t2".to_string(), None, None, 0));
        // Chunk (1, 0)
        cache.add_skull(SkullData::player_skull((16, 64, 0), "t3".to_string(), None, None, 0));

        assert_eq!(cache.len(), 3);

        // Clear chunk (0, 0)
        cache.clear_chunk(0, 0);

        // Should only have 1 skull left (in chunk 1, 0)
        assert_eq!(cache.len(), 1);
        assert!(cache.has_skull((16, 64, 0)));
        assert!(!cache.has_skull((0, 64, 0)));
    }

    #[test]
    fn test_skulls_by_texture() {
        let cache = SkullCache::new();
        let texture = "http://textures.minecraft.net/texture/abc123";

        // Add multiple skulls with same texture
        cache.add_skull(SkullData::player_skull((0, 64, 0), texture.to_string(), None, None, 0));
        cache.add_skull(SkullData::player_skull((1, 64, 0), texture.to_string(), None, None, 0));
        cache.add_skull(SkullData::player_skull((2, 64, 0), "other".to_string(), None, None, 0));

        let skulls = cache.get_skulls_by_texture(texture);
        assert_eq!(skulls.len(), 2);
    }
}
