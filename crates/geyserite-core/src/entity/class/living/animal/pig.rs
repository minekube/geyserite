//! Ported from: org/geysermc/geyser/entity/type/living/animal/farm/PigEntity.java

use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::super::{Cx, EntityClass};
use super::{saddled, TemperatureVariantAnimal};
use crate::entity::class::FoodTag;
use crate::entity::EquipmentSlot;
use crate::inventory::GeyserItemStack;
use crate::session::cache::tags::ItemTag;
use crate::util::{InteractionResult, InteractiveTag};

#[derive(Default)]
pub struct PigEntity {
    parent: TemperatureVariantAnimal,
}

impl EntityClass for PigEntity {
    inherit!();

    fn tick(&self, cx: Cx) {
        self.parent.tick(cx);
        cx.session.tick_vehicle_boost(cx.entity, "carrot_on_a_stick");
    }

    fn food_tag(&self, _cx: Cx) -> Option<FoodTag> {
        Some(ItemTag::PIG_FOOD)
    }

    fn test_mob_interaction(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractiveTag {
        saddled::test_interaction(cx, hand, item, &self.parent, InteractiveTag::Mount)
    }

    fn mob_interact(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        saddled::interact(cx, hand, item, &self.parent)
    }

    fn can_use_slot(&self, cx: Cx, slot: EquipmentSlot) -> bool {
        slot != EquipmentSlot::Saddle || cx.is_alive() && !cx.class().is_baby(cx)
    }
}

impl PigEntity {
    pub fn set_boost(&self, cx: Cx, ticks: i32) {
        cx.session.change_vehicle(cx.entity, |it| it.start_boost(ticks));
    }
}
