//! Ported from: org/geysermc/geyser/entity/type/living/animal/MooshroomEntity.java

use bedrock_protocol_rs::types::entity_data_id;
use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::super::{Cx, EntityClass, Field};
use super::CowEntity;
use crate::inventory::GeyserItemStack;
use crate::util::{InteractionResult, InteractiveTag};

#[derive(Default)]
pub struct MooshroomEntity {
    parent: CowEntity,
    is_brown: Field<bool>,
}

impl EntityClass for MooshroomEntity {
    inherit!();

    fn test_mob_interaction(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractiveTag {
        if !cx.class().is_baby(cx) {
            if cx.is(item, "bowl") {
                return InteractiveTag::MooshroomMilkStew;
            }
            if cx.is_alive() && cx.is(item, "shears") {
                return InteractiveTag::MooshroomShear;
            }
        }
        self.parent.test_mob_interaction(cx, hand, item)
    }

    fn mob_interact(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        let is_adult = !cx.class().is_baby(cx);
        if is_adult && cx.is(item, "bowl")
            || is_adult && cx.is_alive() && cx.is(item, "shears")
            // Eats flowers for suspicious stew
            || is_adult && self.is_brown.get() && cx.is_suspicious_effect_holder(item)
        {
            InteractionResult::Success
        } else {
            self.parent.mob_interact(cx, hand, item)
        }
    }
}

impl MooshroomEntity {
    pub fn set_mooshroom_variant(&self, cx: Cx, variant: i32) {
        self.is_brown.set(variant == 1);
        cx.put_int(entity_data_id::VARIANT, variant);
    }
}
