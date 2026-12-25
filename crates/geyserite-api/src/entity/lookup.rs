//! The entities around a player
//!
//! Ported from: org/geysermc/geyser/api/entity/EntityData.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/entity/EntityData.java

use std::sync::Arc;

use uuid::Uuid;

use super::GeyserEntity;

/// Finds the entities that a connection knows, and locks the movement of the player
pub trait EntityData {
    fn by_java_id(&self, java_id: i32) -> Option<Arc<dyn GeyserEntity>>;

    /// Finds an entity by its id on the Java server
    fn by_uuid(&self, uuid: Uuid) -> Option<Arc<dyn GeyserEntity>>;

    /// Finds an entity by the id the client knows, see [`GeyserEntity::geyser_id`]
    fn by_geyser_id(&self, geyser_id: u64) -> Option<Arc<dyn GeyserEntity>>;

    /// Keeps the player from moving until every owner of a lock released it. Returns whether the
    /// movement is locked.
    fn lock_movement(&self, lock: bool, owner: Uuid) -> bool;

    fn is_movement_locked(&self) -> bool;
}
