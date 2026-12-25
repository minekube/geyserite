//! Ported from: org/geysermc/geyser/entity/type/living/DolphinEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/AgeableWaterEntity.java

use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::{Cx, EntityClass};
use super::AgeableEntity;
use crate::inventory::GeyserItemStack;
use crate::session::cache::tags::ItemTag;
use crate::util::{InteractionResult, InteractiveTag};

#[derive(Default)]
pub struct DolphinEntity {
    parent: AgeableEntity,
}

impl EntityClass for DolphinEntity {
    inherit!();

    fn can_be_leashed(&self, _cx: Cx) -> bool {
        true
    }

    fn baby_size(&self, _cx: Cx) -> f32 {
        0.65
    }

    fn test_mob_interaction(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractiveTag {
        if cx.is_in_tag(item, &ItemTag::FISHES) {
            InteractiveTag::Feed
        } else {
            self.parent.test_mob_interaction(cx, hand, item)
        }
    }

    fn mob_interact(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        if cx.is_in_tag(item, &ItemTag::FISHES) {
            InteractionResult::Success
        } else {
            self.parent.mob_interact(cx, hand, item)
        }
    }
}
