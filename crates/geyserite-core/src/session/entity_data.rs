//! Lets extensions find the entities around a player, and stop the player from moving
//!
//! Ported from: org/geysermc/geyser/entity/GeyserEntityData.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/GeyserEntityData.java

use std::sync::Arc;

use geyserite_api::{EntityData, GeyserEntity};
use uuid::Uuid;

use crate::entity::{Entity, EntityApiView};
use crate::input::InputLocksFlag;
use crate::session::GeyserSession;

fn view(session: &GeyserSession, entity: Arc<dyn Entity>) -> Arc<dyn GeyserEntity> {
    Arc::new(EntityApiView::other(session, entity))
}

impl EntityData for GeyserSession {
    fn by_java_id(&self, java_id: i32) -> Option<Arc<dyn GeyserEntity>> {
        if java_id < 0 {
            // Entities that only exist on Bedrock all have the same id
            return None;
        }
        let entity = self.get_entity_by_java_id(java_id)?;
        Some(Arc::new(EntityApiView::new(self, &entity)))
    }

    fn by_uuid(&self, uuid: Uuid) -> Option<Arc<dyn GeyserEntity>> {
        if uuid == self.player_entity().base().uuid() {
            return Some(Arc::new(EntityApiView::own_player(self)));
        }
        let entity = self.entity_cache().read().get_entity_by_uuid(&uuid)?;
        Some(view(self, entity))
    }

    fn by_geyser_id(&self, geyser_id: u64) -> Option<Arc<dyn GeyserEntity>> {
        let entity = self.entity_cache().read().get_entity_by_geyser_id(geyser_id)?;
        Some(view(self, entity))
    }

    fn lock_movement(&self, lock: bool, owner: Uuid) -> bool {
        let mut owners = self.movement_lock_owners.lock();
        if lock {
            owners.insert(owner);
        } else {
            owners.remove(&owner);
        }
        let locked = !owners.is_empty();
        self.set_input_lock(InputLocksFlag::Movement, locked);
        self.update_input_locks();
        locked
    }

    fn is_movement_locked(&self) -> bool {
        !self.movement_lock_owners.lock().is_empty()
    }
}
