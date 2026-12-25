//! Ported from: org/geysermc/geyser/entity/type/living/animal/RabbitEntity.java

use bedrock_protocol_rs::types::entity_data_id;

use super::super::super::{Cx, EntityClass, Field};
use super::AnimalEntity;
use crate::entity::EntityFlag;
use crate::entity::class::FoodTag;
use crate::session::cache::tags::ItemTag;

const WHITE: i32 = 1;
const KILLER_BUNNY: i32 = 99;

#[derive(Default)]
pub struct RabbitEntity {
    parent: AnimalEntity,
    is_killer_bunny: Field<bool>,
}

impl EntityClass for RabbitEntity {
    inherit!();

    fn food_tag(&self, _cx: Cx) -> Option<FoodTag> {
        Some(ItemTag::RABBIT_FOOD)
    }

    fn adult_size(&self, _cx: Cx) -> f32 {
        0.55
    }

    fn baby_size(&self, _cx: Cx) -> f32 {
        0.35
    }
}

impl RabbitEntity {
    pub fn set_rabbit_variant(&self, cx: Cx, variant: i32) {
        let is_killer_bunny = variant == KILLER_BUNNY;
        self.is_killer_bunny.set(is_killer_bunny);
        // Only a resource pack can show it, as it only exists on Java
        cx.set_flag(EntityFlag::Bribed, is_killer_bunny);
        cx.put_int(entity_data_id::VARIANT, if is_killer_bunny { WHITE } else { variant });
    }

    pub fn is_killer_bunny(&self) -> bool {
        self.is_killer_bunny.get()
    }
}
