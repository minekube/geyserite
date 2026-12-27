//! Ported from: org/geysermc/geyser/entity/type/living/monster/EndermanEntity.java

use bedrock_protocol_rs::packet::{sound_events, LevelSoundEventPacket};

use super::super::super::{Cx, EntityClass};
use super::MonsterEntity;
use crate::entity::{EntityFlag, EquipmentSlot};
use crate::inventory::GeyserItemStack;
use crate::level::block::BlockState;

#[derive(Default)]
pub struct EndermanEntity {
    parent: MonsterEntity,
}

impl EntityClass for EndermanEntity {
    inherit!();
}

impl EndermanEntity {
    /// Bedrock shows the item in its hand as the block it carries
    pub fn set_carried_block(&self, cx: Cx, java_state: i32) {
        let item = BlockState::from_java_id(java_state)
            .block()
            .and_then(crate::level::block::java_block::JavaBlock::item_identifier);
        let mapping = item.and_then(|item| cx.session.item_mappings().get_by_identifier(&item));
        let item = mapping.map_or(GeyserItemStack::EMPTY, |mapping| GeyserItemStack::new(mapping.java_id, 1));
        cx.class().set_equipment(cx, EquipmentSlot::MainHand, item);
        cx.class().update_main_hand(cx);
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
