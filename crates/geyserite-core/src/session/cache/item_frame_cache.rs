//! The item frames by their block position, as they are blocks on Bedrock
//!
//! Ported from: org/geysermc/geyser/session/GeyserSession.java (itemFrameCache field)
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/GeyserSession.java

use std::collections::HashMap;
use std::sync::Arc;

use crate::entity::{Entity, ItemFrameEntity};
use crate::translator::level::block::entity::Position;

#[derive(Debug, Default)]
pub struct ItemFrameCache {
    frames: HashMap<Position, Arc<ItemFrameEntity>>,
}

impl ItemFrameCache {
    pub fn insert(&mut self, frame: Arc<ItemFrameEntity>) {
        self.frames.insert(frame.block_position(), frame);
    }

    pub fn get(&self, position: Position) -> Option<Arc<ItemFrameEntity>> {
        self.frames.get(&position).cloned()
    }

    pub fn by_entity_id(&self, java_id: i32) -> Option<Arc<ItemFrameEntity>> {
        self.frames.values().find(|frame| frame.entity_id() == java_id).cloned()
    }

    pub fn in_chunk(&self, x: i32, z: i32) -> Vec<Arc<ItemFrameEntity>> {
        let frames = self.frames.iter();
        frames.filter(|(at, _)| (at.0 >> 4, at.2 >> 4) == (x, z)).map(|(_, frame)| frame.clone()).collect()
    }

    /// Another frame can already be at its position
    pub fn remove(&mut self, frame: &Arc<ItemFrameEntity>) {
        let position = frame.block_position();
        if self.frames.get(&position).is_some_and(|current| Arc::ptr_eq(current, frame)) {
            self.frames.remove(&position);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    pub fn clear(&mut self) {
        self.frames.clear();
    }
}

#[cfg(test)]
mod tests {
    use geyserite_protocol_java::packets::clientbound::Direction;
    use uuid::Uuid;

    use super::*;
    use crate::entity::Vec3f;

    #[test]
    fn a_new_frame_replaces_the_old_one() {
        let frame = |id| {
            let position = Vec3f::new(-0.5, 64.0, 17.0);
            Arc::new(ItemFrameEntity::new(1, id, Uuid::nil(), position, Direction::Up, false))
        };
        let (old, new) = (frame(1), frame(2));
        let mut cache = ItemFrameCache::default();
        cache.insert(old.clone());
        cache.insert(new.clone());
        assert!(cache.by_entity_id(1).is_none());
        cache.remove(&old);
        assert_eq!(cache.get((-1, 64, 17)).unwrap().entity_id(), 2);
        assert_eq!(cache.in_chunk(-1, 1).len(), 1);
        assert!(cache.in_chunk(0, 1).is_empty());
        cache.remove(&new);
        assert!(cache.is_empty());
    }
}
