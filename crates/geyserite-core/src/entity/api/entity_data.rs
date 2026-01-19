//! EntityData API trait
//!
//! Ported from:
//! - org/geysermc/geyser/api/entity/EntityData.java (API interface)
//! - org/geysermc/geyser/entity/GeyserEntityData.java (implementation)
//!
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/GeyserEntityData.java

use uuid::Uuid;

use super::geyser_entity::{GeyserEntity, GeyserPlayerEntity};

/// Entity data access for a connection
///
/// This trait holds all the methods that relate to entities.
/// Can be accessed through GeyserConnection::entities().
///
/// Ported from: org/geysermc/geyser/api/entity/EntityData.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/entity/EntityData.java
pub trait EntityData: Send + Sync {
    /// Returns a GeyserEntity by its Java entity ID
    ///
    /// Used to e.g. make them play an emote.
    fn entity_by_java_id(&self, java_id: i32) -> Option<Box<dyn GeyserEntity>>;

    /// Displays a player entity as emoting to this client
    fn show_emote(&self, emoter: &dyn GeyserPlayerEntity, emote_id: &str);

    /// Gets the GeyserPlayerEntity of this connection
    fn player_entity(&self) -> Box<dyn GeyserPlayerEntity>;

    /// (Un)locks the client's movement inputs, so that they cannot move
    ///
    /// To ensure that movement is only unlocked when all locks are released,
    /// you must supply a UUID with this method, and use the same UUID to unlock.
    ///
    /// Returns whether the movement is locked after this method call.
    fn lock_movement(&mut self, lock: bool, owner: Uuid) -> bool;

    /// Returns whether the client's movement is currently locked
    fn is_movement_locked(&self) -> bool;

    /// Sends a request to the Java server to switch the items in the main and offhand
    ///
    /// There is no guarantee of the server accepting the request.
    fn switch_hands(&self);
}

/// Basic implementation struct for EntityData
///
/// Holds movement lock state. The movement_locks field tracks which UUIDs
/// have requested movement to be locked.
#[derive(Debug, Default)]
pub struct EntityDataImpl {
    /// Movement lock owners - tracks UUIDs that have locked movement
    movement_locks: std::collections::HashSet<Uuid>,
}

impl EntityDataImpl {
    /// Lock or unlock movement for an owner UUID
    pub fn lock_movement(&mut self, lock: bool, owner: Uuid) -> bool {
        if lock {
            self.movement_locks.insert(owner);
        } else {
            self.movement_locks.remove(&owner);
        }
        !self.movement_locks.is_empty()
    }

    /// Check if movement is currently locked
    pub fn is_movement_locked(&self) -> bool {
        !self.movement_locks.is_empty()
    }
}

impl EntityDataImpl {
    /// Create a new EntityDataImpl
    pub fn new() -> Self {
        Self {
            movement_locks: std::collections::HashSet::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_entity_data_impl() {
        let data = EntityDataImpl::new();
        assert!(data.movement_locks.is_empty());
    }
}
