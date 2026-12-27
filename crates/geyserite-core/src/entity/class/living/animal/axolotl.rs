//! Ported from: org/geysermc/geyser/entity/type/living/animal/AxolotlEntity.java

use bedrock_protocol_rs::types::entity_data_id;
use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::super::{Cx, EntityClass};
use super::AnimalEntity;
use crate::entity::class::FoodTag;
use crate::entity::EntityFlag;
use crate::inventory::GeyserItemStack;
use crate::session::cache::tags::ItemTag;
use crate::util::InteractionResult;

#[derive(Default)]
pub struct AxolotlEntity {
    parent: AnimalEntity,
}

impl EntityClass for AxolotlEntity {
    inherit!();

    fn food_tag(&self, _cx: Cx) -> Option<FoodTag> {
        Some(ItemTag::AXOLOTL_FOOD)
    }

    fn max_air(&self, _cx: Cx) -> i16 {
        6000
    }

    fn can_be_leashed(&self, _cx: Cx) -> bool {
        true
    }

    fn mob_interact(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        if cx.is(item, "water_bucket") {
            InteractionResult::Success
        } else {
            self.parent.mob_interact(cx, hand, item)
        }
    }
}

impl AxolotlEntity {
    pub fn set_variant(&self, cx: Cx, variant: i32) {
        let variant = match variant {
            // The brown and the cyan one are swapped on Bedrock
            1 => 3,
            3 => 1,
            _ => variant,
        };
        cx.put_int(entity_data_id::VARIANT, variant);
    }

    pub fn set_playing_dead(&self, cx: Cx, playing_dead: bool) {
        cx.set_flag(EntityFlag::PlayingDead, playing_dead);
    }
}
