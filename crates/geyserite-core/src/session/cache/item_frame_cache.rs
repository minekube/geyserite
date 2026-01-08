//! Item frame cache
//!
//! Ported from: org/geysermc/geyser/session/GeyserSession.java (itemFrameCache field)
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/GeyserSession.java
//!
//! Caches item frame entities by their block position.
//! Item frames are entities in Java but block entities in Bedrock,
//! so we need to track them separately for position-based lookups.

use std::collections::HashMap;
use std::sync::Arc;

use crate::entity::Entity;
use crate::entity::item_frame::{BlockPos, ItemFrameEntity};

/// Cache for item frame entities
///
/// Maps block positions to item frame entities for quick lookup.
/// Used for block picking (getting item from frame) and
/// entity-to-block conversion.
#[derive(Debug, Default)]
pub struct ItemFrameCache {
    /// Map of block position to item frame entity
    frames: HashMap<BlockPos, Arc<ItemFrameEntity>>,
}

impl ItemFrameCache {
    /// Create a new empty cache
    pub fn new() -> Self {
        Self {
            frames: HashMap::new(),
        }
    }

    /// Add an item frame to the cache
    pub fn insert(&mut self, position: BlockPos, entity: Arc<ItemFrameEntity>) {
        self.frames.insert(position, entity);
    }

    /// Remove an item frame from the cache
    pub fn remove(&mut self, position: &BlockPos) -> Option<Arc<ItemFrameEntity>> {
        self.frames.remove(position)
    }

    /// Get an item frame by position
    pub fn get(&self, position: &BlockPos) -> Option<&Arc<ItemFrameEntity>> {
        self.frames.get(position)
    }

    /// Check if a position has an item frame
    pub fn contains(&self, position: &BlockPos) -> bool {
        self.frames.contains_key(position)
    }

    /// Get the number of cached item frames
    pub fn len(&self) -> usize {
        self.frames.len()
    }

    /// Check if cache is empty
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// Clear all cached item frames
    pub fn clear(&mut self) {
        self.frames.clear();
    }

    /// Iterate over all item frames
    pub fn iter(&self) -> impl Iterator<Item = (&BlockPos, &Arc<ItemFrameEntity>)> {
        self.frames.iter()
    }

    /// Get mutable reference to an item frame
    pub fn get_mut(&mut self, position: &BlockPos) -> Option<&mut Arc<ItemFrameEntity>> {
        self.frames.get_mut(position)
    }

    /// Remove item frame by entity's Java ID
    pub fn remove_by_entity_id(&mut self, java_id: i32) -> Option<Arc<ItemFrameEntity>> {
        // Find the position first
        let position = self
            .frames
            .iter()
            .find(|(_, entity)| entity.base().entity_id() == java_id)
            .map(|(pos, _)| *pos);

        // Then remove if found
        position.and_then(|pos| self.frames.remove(&pos))
    }

    /// Get item frame by entity's Java ID
    pub fn get_by_entity_id(&self, java_id: i32) -> Option<&Arc<ItemFrameEntity>> {
        self.frames
            .values()
            .find(|entity| entity.base().entity_id() == java_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::{Entity, Vec3f};
    use uuid::Uuid;

    fn create_test_frame(x: i32, y: i32, z: i32, entity_id: i32) -> Arc<ItemFrameEntity> {
        let position = Vec3f::new(x as f32, y as f32, z as f32);
        let entity = ItemFrameEntity::new(
            entity_id as u64,
            entity_id,
            Uuid::nil(),
            position,
            false,
        );
        Arc::new(entity)
    }

    #[test]
    fn test_insert_and_get() {
        let mut cache = ItemFrameCache::new();
        let pos = BlockPos::new(10, 64, 20);
        let frame = create_test_frame(10, 64, 20, 1);

        cache.insert(pos, frame.clone());

        assert!(cache.contains(&pos));
        assert_eq!(cache.len(), 1);

        let retrieved = cache.get(&pos).unwrap();
        assert_eq!(retrieved.base().entity_id(), 1);
    }

    #[test]
    fn test_remove() {
        let mut cache = ItemFrameCache::new();
        let pos = BlockPos::new(10, 64, 20);
        let frame = create_test_frame(10, 64, 20, 1);

        cache.insert(pos, frame);
        assert!(cache.contains(&pos));

        let removed = cache.remove(&pos);
        assert!(removed.is_some());
        assert!(!cache.contains(&pos));
        assert!(cache.is_empty());
    }

    #[test]
    fn test_get_by_entity_id() {
        let mut cache = ItemFrameCache::new();

        let frame1 = create_test_frame(10, 64, 20, 100);
        let frame2 = create_test_frame(11, 64, 20, 101);

        cache.insert(BlockPos::new(10, 64, 20), frame1);
        cache.insert(BlockPos::new(11, 64, 20), frame2);

        let found = cache.get_by_entity_id(101);
        assert!(found.is_some());
        assert_eq!(found.unwrap().base().entity_id(), 101);

        let not_found = cache.get_by_entity_id(999);
        assert!(not_found.is_none());
    }

    #[test]
    fn test_remove_by_entity_id() {
        let mut cache = ItemFrameCache::new();

        let frame1 = create_test_frame(10, 64, 20, 100);
        let frame2 = create_test_frame(11, 64, 20, 101);

        cache.insert(BlockPos::new(10, 64, 20), frame1);
        cache.insert(BlockPos::new(11, 64, 20), frame2);

        let removed = cache.remove_by_entity_id(100);
        assert!(removed.is_some());
        assert_eq!(cache.len(), 1);

        // Frame 101 should still exist
        assert!(cache.get_by_entity_id(101).is_some());
    }

    #[test]
    fn test_clear() {
        let mut cache = ItemFrameCache::new();

        cache.insert(BlockPos::new(10, 64, 20), create_test_frame(10, 64, 20, 1));
        cache.insert(BlockPos::new(11, 64, 20), create_test_frame(11, 64, 20, 2));

        assert_eq!(cache.len(), 2);

        cache.clear();
        assert!(cache.is_empty());
    }
}
