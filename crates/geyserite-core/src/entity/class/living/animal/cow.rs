//! Ported from: org/geysermc/geyser/entity/type/living/animal/farm/CowEntity.java

use bedrock_protocol_rs::packet::sound_events;
use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::super::{Cx, EntityClass};
use super::TemperatureVariantAnimal;
use crate::entity::EntityFlag;
use crate::entity::class::FoodTag;
use crate::inventory::GeyserItemStack;
use crate::session::cache::tags::ItemTag;
use crate::util::{InteractionResult, InteractiveTag};

#[derive(Default)]
pub struct CowEntity {
    parent: TemperatureVariantAnimal,
}

impl EntityClass for CowEntity {
    inherit!();

    fn food_tag(&self, _cx: Cx) -> Option<FoodTag> {
        Some(ItemTag::COW_FOOD)
    }

    fn test_mob_interaction(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractiveTag {
        if cx.can_be_milked(item) {
            InteractiveTag::Milk
        } else {
            self.parent.test_mob_interaction(cx, hand, item)
        }
    }

    fn mob_interact(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        if cx.can_be_milked(item) {
            cx.play_sound_event(sound_events::MILK);
            InteractionResult::Success
        } else {
            self.parent.mob_interact(cx, hand, item)
        }
    }
}

impl Cx<'_> {
    pub fn can_be_milked(self, item: &GeyserItemStack) -> bool {
        !self.flag(EntityFlag::Baby) && self.is(item, "bucket")
    }
}
