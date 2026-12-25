//! Mobs that can be fed
//!
//! Ported from: org/geysermc/geyser/entity/type/living/animal/AnimalEntity.java

use bedrock_protocol_rs::packet::EntityEventType;
use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::super::{Cx, EntityClass};
use super::super::AgeableEntity;
use crate::entity::EntityFlag;
use crate::inventory::GeyserItemStack;
use crate::util::{InteractionResult, InteractiveTag};

#[derive(Default)]
pub struct AnimalEntity {
    parent: AgeableEntity,
}

impl EntityClass for AnimalEntity {
    inherit!();

    fn test_mob_interaction(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractiveTag {
        if cx.can_eat(item) {
            InteractiveTag::Feed
        } else {
            self.parent.test_mob_interaction(cx, hand, item)
        }
    }

    fn mob_interact(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        if !cx.can_eat(item) {
            self.parent.mob_interact(cx, hand, item)
        } else if cx.flag(EntityFlag::Baby) {
            cx.play_entity_event(EntityEventType::BabyAnimalFeed, 0);
            InteractionResult::Success
        } else {
            InteractionResult::Consume
        }
    }
}

impl Cx<'_> {
    pub fn can_eat(self, item: &GeyserItemStack) -> bool {
        self.class().food_tag(self).is_some_and(|tag| self.is_in_tag(item, &tag))
    }
}
