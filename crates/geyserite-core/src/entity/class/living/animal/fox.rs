//! Ported from: org/geysermc/geyser/entity/type/living/animal/FoxEntity.java

use bedrock_protocol_rs::types::entity_data_id;

use super::super::super::{Cx, EntityClass};
use super::AnimalEntity;
use crate::entity::class::FoodTag;
use crate::entity::EntityFlag;
use crate::session::cache::tags::ItemTag;

#[derive(Default)]
pub struct FoxEntity {
    parent: AnimalEntity,
}

impl EntityClass for FoxEntity {
    inherit!();

    fn food_tag(&self, _cx: Cx) -> Option<FoodTag> {
        Some(ItemTag::FOX_FOOD)
    }
}

impl FoxEntity {
    pub fn set_fox_variant(&self, cx: Cx, variant: i32) {
        cx.put_int(entity_data_id::VARIANT, variant);
    }

    pub fn set_fox_flags(&self, cx: Cx, flags: i8) {
        cx.set_flag(EntityFlag::Sitting, flags & 0x01 != 0);
        cx.set_flag(EntityFlag::Sneaking, flags & 0x04 != 0);
        cx.set_flag(EntityFlag::Interested, flags & 0x08 != 0);
        cx.set_flag(EntityFlag::Sleeping, flags & 0x20 != 0);
    }
}
