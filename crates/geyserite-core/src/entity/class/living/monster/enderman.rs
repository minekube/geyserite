//! Ported from: org/geysermc/geyser/entity/type/living/monster/EndermanEntity.java

use bedrock_protocol_rs::packet::{sound_events, LevelSoundEventPacket};
use bedrock_protocol_rs::types::entity_data_id;

use super::super::super::{Cx, EntityClass};
use super::MonsterEntity;
use crate::entity::EntityFlag;

#[derive(Default)]
pub struct EndermanEntity {
    parent: MonsterEntity,
}

impl EntityClass for EndermanEntity {
    inherit!();
}

impl EndermanEntity {
    pub fn set_carried_block(&self, cx: Cx, java_state: i32) {
        cx.put_int(entity_data_id::CARRY_BLOCK_STATE, cx.session.bedrock_block_id(java_state) as i32);
    }

    pub fn set_screaming(&self, cx: Cx, is_screaming: bool) {
        if is_screaming {
            cx.session.send_packet(&LevelSoundEventPacket {
                sound: sound_events::STARE,
                position: cx.entity.bedrock_position().into(),
                extra_data: -1,
                identifier: "minecraft:enderman".to_string(),
                ..Default::default()
            });
        }
    }

    /// Whether someone looked at it, which opens its mouth
    pub fn set_angry(&self, cx: Cx, is_angry: bool) {
        cx.set_flag(EntityFlag::Angry, is_angry);
    }
}
