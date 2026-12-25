//! Ported from: org/geysermc/geyser/entity/type/living/monster/WitherEntity.java

use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};

use super::super::super::{Cx, EntityClass};
use super::MonsterEntity;

#[derive(Default)]
pub struct WitherEntity {
    parent: MonsterEntity,
}

impl EntityClass for WitherEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        show_shield(cx, false);
    }
}

impl WitherEntity {
    pub fn set_invulnerable_ticks(&self, cx: Cx, ticks: i32) {
        cx.put_int(entity_data_id::WITHER_INVULNERABLE_TICKS, ticks);
        // Java shows the shield for the first seconds
        show_shield(cx, ticks >= 165);
    }
}

fn show_shield(cx: Cx, is_shown: bool) {
    cx.put(entity_data_id::WITHER_AERIAL_ATTACK, EntityDataValue::Short((!is_shown).into()));
}

/// Whom one of the heads looks at
pub fn set_target(cx: Cx, data_id: u32, target: i32) {
    cx.put_entity(data_id, target);
}
