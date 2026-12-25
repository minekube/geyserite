//! Ported from: org/geysermc/geyser/entity/type/living/animal/StriderEntity.java

use std::collections::HashSet;

use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::super::{Cx, EntityClass, Field};
use super::{saddled, AnimalEntity};
use crate::entity::class::FoodTag;
use crate::entity::{EntityFlag, EquipmentSlot, JavaEntityType};
use crate::inventory::GeyserItemStack;
use crate::session::cache::tags::ItemTag;
use crate::util::{InteractionResult, InteractiveTag};

#[derive(Default)]
pub struct StriderEntity {
    parent: AnimalEntity,
    is_cold: Field<bool>,
}

impl EntityClass for StriderEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        cx.set_flag(EntityFlag::FireImmune, true);
        cx.set_flag(EntityFlag::Breathing, true);
    }

    fn tick(&self, cx: Cx) {
        self.parent.tick(cx);
        cx.session.tick_vehicle_boost(cx.entity, "warped_fungus_on_a_stick");
    }

    /// The server can put striders on each other in a circle, or more of them than fit on the stack.
    /// So this is a loop and not a call for every passenger, but sends them in the same order: the
    /// upper ones first.
    fn update_bedrock_metadata(&self, cx: Cx) {
        self.update_warmth(cx);
        let mut seen = HashSet::from([cx.entity.geyser_id()]);
        let mut open = cx.base().passengers();
        let mut above = Vec::new();
        while let Some(id) = open.pop() {
            let Some(passenger) = cx.entity_by_geyser_id(id).filter(|_| seen.insert(id)) else { continue };
            let passenger_cx = Cx::new(cx.session, passenger.as_ref());
            if let Some(strider) = passenger_cx.class().find::<Self>() {
                strider.update_warmth(passenger_cx);
                open.extend(passenger_cx.base().passengers());
            }
            above.push(passenger);
        }
        for passenger in above.iter().rev() {
            let cx = Cx::new(cx.session, passenger.as_ref());
            match cx.class().find::<Self>() {
                Some(strider) => strider.parent.update_bedrock_metadata(cx),
                None => cx.update_bedrock_metadata(),
            }
        }
        self.parent.update_bedrock_metadata(cx);
    }

    fn is_shaking(&self, cx: Cx) -> bool {
        self.is_cold.get() || self.parent.is_shaking(cx)
    }

    fn food_tag(&self, _cx: Cx) -> Option<FoodTag> {
        Some(ItemTag::STRIDER_FOOD)
    }

    fn test_mob_interaction(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractiveTag {
        saddled::test_interaction(cx, hand, item, &self.parent, InteractiveTag::RideStrider)
    }

    fn mob_interact(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        saddled::interact(cx, hand, item, &self.parent)
    }

    fn can_use_slot(&self, cx: Cx, slot: EquipmentSlot) -> bool {
        slot != EquipmentSlot::Saddle || cx.is_alive() && !cx.class().is_baby(cx)
    }
}

impl StriderEntity {
    fn update_warmth(&self, cx: Cx) {
        let is_shaking = if cx.flag(EntityFlag::Riding) {
            // It is as warm as the strider that carries it
            let vehicle = cx.base().vehicle().and_then(|vehicle| cx.entity_by_geyser_id(vehicle));
            vehicle.is_some_and(|vehicle| {
                vehicle.java_entity_type() == JavaEntityType::Strider
                    && vehicle.base().get_flag(EntityFlag::Shaking)
            })
        } else {
            cx.class().is_shaking(cx)
        };
        cx.set_flag(EntityFlag::Shaking, is_shaking);
        let is_breathing = if cx.flag(EntityFlag::Riding) { !is_shaking } else { !self.is_cold.get() };
        cx.set_flag(EntityFlag::Breathing, is_breathing);
    }

    pub fn set_boost(&self, cx: Cx, ticks: i32) {
        cx.session.change_vehicle(cx.entity, |it| it.start_boost(ticks));
    }

    pub fn set_cold(&self, _cx: Cx, is_cold: bool) {
        self.is_cold.set(is_cold);
    }

    pub fn is_cold(&self) -> bool {
        self.is_cold.get()
    }
}
