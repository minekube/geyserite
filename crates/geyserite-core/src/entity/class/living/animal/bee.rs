//! Ported from: org/geysermc/geyser/entity/type/living/animal/BeeEntity.java

use bedrock_protocol_rs::packet::EntityEventType;
use bedrock_protocol_rs::types::entity_data_id;
use geyserite_api::EntityPropertyValue;

use super::super::super::{Cx, EntityClass};
use super::AnimalEntity;
use crate::entity::EntityFlag;
use crate::entity::class::FoodTag;
use crate::session::cache::tags::ItemTag;

pub const HAS_NECTAR: &str = "has_nectar";

#[derive(Default)]
pub struct BeeEntity {
    parent: AnimalEntity,
}

impl EntityClass for BeeEntity {
    inherit!();

    fn food_tag(&self, _cx: Cx) -> Option<FoodTag> {
        Some(ItemTag::BEE_FOOD)
    }
}

impl BeeEntity {
    pub fn set_bee_flags(&self, cx: Cx, flags: i8) {
        if flags & 0x02 != 0 {
            // It stings
            cx.play_entity_event(EntityEventType::AttackStart, 0);
        }
        let has_stung = flags & 0x04 != 0;
        cx.put_int(entity_data_id::MARK_VARIANT, has_stung.into());
        cx.set_property(HAS_NECTAR, EntityPropertyValue::Boolean(flags & 0x08 != 0));
    }

    /// Until when it is angry
    pub fn set_anger_time(&self, cx: Cx, time: i64) {
        cx.set_flag(EntityFlag::Angry, cx.is_time_ahead(time));
    }
}

impl Cx<'_> {
    /// Whether the world has not reached this tick yet
    pub fn is_time_ahead(self, time: i64) -> bool {
        time > 0 && time > self.session.world_cache().game_ticks()
    }
}
