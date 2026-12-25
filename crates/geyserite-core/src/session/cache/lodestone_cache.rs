//! Lodestone cache for compass tracking
//!
//! Ported from: org/geysermc/geyser/session/cache/LodestoneCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/LodestoneCache.java
//!
//! A short-lived cache for lodestone information.
//! Bedrock requests the lodestone position information separately from the item,
//! so we need to store the mapping between tracking IDs and positions.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicI32, Ordering};

/// Lodestone position data
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LodestonePos {
    /// Tracking ID for this lodestone
    pub id: i32,
    /// X coordinate
    pub x: i32,
    /// Y coordinate
    pub y: i32,
    /// Z coordinate
    pub z: i32,
    /// Dimension identifier (e.g., "minecraft:overworld")
    pub dimension: String,
}

impl LodestonePos {
    /// Create a new lodestone position
    pub fn new(id: i32, x: i32, y: i32, z: i32, dimension: impl Into<String>) -> Self {
        Self {
            id,
            x,
            y,
            z,
            dimension: dimension.into(),
        }
    }

    /// Check if this position matches the given coordinates and dimension
    pub fn equals(&self, x: i32, y: i32, z: i32, dimension: &str) -> bool {
        self.x == x && self.y == y && self.z == z && self.dimension == dimension
    }
}

/// Cache for lodestone compass tracking
///
/// Bedrock requests lodestone position information separately from items,
/// so this cache stores the mapping between tracking IDs and positions.
///
/// Based on Java's LodestoneCache class.
pub struct LodestoneCache {
    /// Active lodestones - maps item net IDs to positions
    /// Uses a simple HashMap since we don't have weak references like Java
    active_lodestones: HashMap<i32, LodestonePos>,

    /// Lodestone positions by tracking ID
    lodestones: HashMap<i32, LodestonePos>,

    /// Next tracking ID to assign
    next_id: AtomicI32,
}

impl LodestoneCache {
    /// Create a new lodestone cache
    pub fn new() -> Self {
        Self {
            active_lodestones: HashMap::new(),
            lodestones: HashMap::new(),
            // Start at 1 as 0 does not work
            next_id: AtomicI32::new(1),
        }
    }

    /// Generate a new tracking ID
    fn next_id(&self) -> i32 {
        self.next_id.fetch_add(1, Ordering::Relaxed)
    }

    /// Cache a lodestone from an inventory item
    ///
    /// This is used to minimize Bedrock's "pop-in" effect when a new item
    /// has been created; instead we can re-use already existing IDs.
    ///
    /// # Arguments
    /// * `item_net_id` - The network ID of the item stack
    /// * `x` - X coordinate of the lodestone
    /// * `y` - Y coordinate of the lodestone
    /// * `z` - Z coordinate of the lodestone
    /// * `dimension` - Dimension identifier (e.g., "minecraft:overworld")
    ///
    /// # Returns
    /// The tracking ID assigned to this lodestone
    pub fn cache_inventory_item(
        &mut self,
        item_net_id: i32,
        x: i32,
        y: i32,
        z: i32,
        dimension: &str,
    ) -> i32 {
        // Check if we already have this position in active lodestones
        for pos in self.active_lodestones.values() {
            if pos.equals(x, y, z, dimension) {
                let id = pos.id;
                self.active_lodestones.insert(item_net_id, pos.clone());
                return id;
            }
        }

        // Check if we already have this position in the lodestones map
        for pos in self.lodestones.values() {
            if pos.equals(x, y, z, dimension) {
                let id = pos.id;
                self.active_lodestones.insert(item_net_id, pos.clone());
                return id;
            }
        }

        // Create a new lodestone entry
        let id = self.next_id();
        let pos = LodestonePos::new(id, x, y, z, dimension);
        self.active_lodestones.insert(item_net_id, pos);
        id
    }

    /// Store a lodestone position and return its tracking ID
    ///
    /// This is called when translating a lodestone tracker component.
    ///
    /// # Arguments
    /// * `x` - X coordinate of the lodestone
    /// * `y` - Y coordinate of the lodestone
    /// * `z` - Z coordinate of the lodestone
    /// * `dimension` - Dimension identifier (e.g., "minecraft:overworld")
    ///
    /// # Returns
    /// The tracking ID for this lodestone, or 0 if no position was stored
    pub fn store(&mut self, x: i32, y: i32, z: i32, dimension: &str) -> i32 {
        // Check if we already have this position in active lodestones
        for pos in self.active_lodestones.values() {
            if pos.equals(x, y, z, dimension) {
                // No need to add this into the lodestones map as it should not be re-requested
                return pos.id;
            }
        }

        // Check if we already have this position in the lodestones map
        for (id, pos) in &self.lodestones {
            if pos.equals(x, y, z, dimension) {
                return *id;
            }
        }

        // Create a new lodestone entry
        let id = self.next_id();
        let pos = LodestonePos::new(id, x, y, z, dimension);
        self.lodestones.insert(id, pos);
        id
    }

    /// Get and remove a lodestone position by tracking ID
    ///
    /// This is called when Bedrock requests position information.
    /// The entry is removed from the lodestones map to avoid stale entries.
    ///
    /// # Arguments
    /// * `id` - The tracking ID to look up
    ///
    /// # Returns
    /// The lodestone position if found, or None if not found
    pub fn get_pos(&mut self, id: i32) -> Option<LodestonePos> {
        // First check the lodestones map and remove if found
        if let Some(pos) = self.lodestones.remove(&id) {
            return Some(pos);
        }

        // Fall back to active lodestones (don't remove from here)
        for pos in self.active_lodestones.values() {
            if pos.id == id {
                return Some(pos.clone());
            }
        }

        None
    }

    /// Get a lodestone position by tracking ID without removing it
    ///
    /// # Arguments
    /// * `id` - The tracking ID to look up
    ///
    /// # Returns
    /// The lodestone position if found, or None if not found
    pub fn peek_pos(&self, id: i32) -> Option<&LodestonePos> {
        // First check the lodestones map
        if let Some(pos) = self.lodestones.get(&id) {
            return Some(pos);
        }

        // Fall back to active lodestones
        for pos in self.active_lodestones.values() {
            if pos.id == id {
                return Some(pos);
            }
        }

        None
    }

    /// Clear all cached lodestone data
    pub fn clear(&mut self) {
        self.active_lodestones.clear();
        self.lodestones.clear();
    }

    /// Remove a specific item from the active lodestones cache
    ///
    /// This should be called when an item is removed from the inventory.
    pub fn remove_item(&mut self, item_net_id: i32) {
        self.active_lodestones.remove(&item_net_id);
    }

    /// Whether an item in an inventory has a position here
    pub fn has_items(&self) -> bool {
        !self.active_lodestones.is_empty()
    }

    /// Keeps only the positions of these items
    pub fn retain_items(&mut self, net_ids: &HashSet<i32>) {
        self.active_lodestones.retain(|net_id, _| net_ids.contains(net_id));
    }

    /// Get the number of cached lodestones
    pub fn len(&self) -> usize {
        self.active_lodestones.len() + self.lodestones.len()
    }

    /// Check if the cache is empty
    pub fn is_empty(&self) -> bool {
        self.active_lodestones.is_empty() && self.lodestones.is_empty()
    }
}

impl Default for LodestoneCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_store_and_get() {
        let mut cache = LodestoneCache::new();

        // Store a lodestone
        let id = cache.store(100, 64, 200, "minecraft:overworld");
        assert!(id > 0);

        // Get the position back
        let pos = cache.get_pos(id);
        assert!(pos.is_some());
        let pos = pos.unwrap();
        assert_eq!(pos.x, 100);
        assert_eq!(pos.y, 64);
        assert_eq!(pos.z, 200);
        assert_eq!(pos.dimension, "minecraft:overworld");

        // Should be removed after get
        assert!(cache.get_pos(id).is_none());
    }

    #[test]
    fn test_duplicate_position() {
        let mut cache = LodestoneCache::new();

        // Store the same position twice
        let id1 = cache.store(100, 64, 200, "minecraft:overworld");
        let id2 = cache.store(100, 64, 200, "minecraft:overworld");

        // Should return the same ID
        assert_eq!(id1, id2);
    }

    #[test]
    fn test_different_positions() {
        let mut cache = LodestoneCache::new();

        // Store different positions
        let id1 = cache.store(100, 64, 200, "minecraft:overworld");
        let id2 = cache.store(200, 64, 300, "minecraft:overworld");
        let id3 = cache.store(100, 64, 200, "minecraft:the_nether");

        // Should all be different
        assert_ne!(id1, id2);
        assert_ne!(id1, id3);
        assert_ne!(id2, id3);
    }

    #[test]
    fn test_cache_inventory_item() {
        let mut cache = LodestoneCache::new();

        // Cache an inventory item
        let id1 = cache.cache_inventory_item(1, 100, 64, 200, "minecraft:overworld");

        // Cache another item at the same position
        let id2 = cache.cache_inventory_item(2, 100, 64, 200, "minecraft:overworld");

        // Should return the same ID
        assert_eq!(id1, id2);

        // The position should be retrievable
        let pos = cache.peek_pos(id1);
        assert!(pos.is_some());
    }

    #[test]
    fn test_clear() {
        let mut cache = LodestoneCache::new();

        cache.store(100, 64, 200, "minecraft:overworld");
        cache.cache_inventory_item(1, 200, 64, 300, "minecraft:overworld");

        assert!(!cache.is_empty());

        cache.clear();

        assert!(cache.is_empty());
    }

    #[test]
    fn test_not_found() {
        let mut cache = LodestoneCache::new();

        // Try to get a non-existent ID
        assert!(cache.get_pos(999).is_none());
    }
}
