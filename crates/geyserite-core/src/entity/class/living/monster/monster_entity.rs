//! Mobs that can't be leashed
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/MonsterEntity.java

use super::super::super::{Cx, EntityClass};
use super::super::MobEntity;

#[derive(Default)]
pub struct MonsterEntity {
    parent: MobEntity,
}

impl EntityClass for MonsterEntity {
    inherit!();

    fn is_enemy(&self, _cx: Cx) -> bool {
        true
    }
}

/// Whether the monster attacks, which is part of its mob flags
pub fn is_aggressive(flags: i8) -> bool {
    flags & 0x04 != 0
}

impl Cx<'_> {
    /// The target of a monster isn't known, but Bedrock only shows its attack if there is one.
    pub fn target_player_if(self, has_target: bool) {
        if has_target {
            self.target_player();
        } else {
            self.put_long(bedrock_protocol_rs::types::entity_data_id::TARGET_EID, 0);
        }
    }

    /// Sets the metadata to another entity that Java knows by this id, or to none.
    pub fn put_entity(self, data_id: u32, java_id: i32) {
        let entity = self.session.get_entity_by_java_id(java_id);
        self.put_long(data_id, entity.map_or(0, |entity| entity.geyser_id() as i64));
    }
}
