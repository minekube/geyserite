//! Ported from: org/geysermc/geyser/entity/type/living/animal/OcelotEntity.java

use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::super::{Cx, EntityClass};
use super::AnimalEntity;
use crate::entity::EntityFlag;
use crate::entity::class::FoodTag;
use crate::inventory::GeyserItemStack;
use crate::session::cache::tags::ItemTag;
use crate::util::{InteractionResult, InteractiveTag};

#[derive(Default)]
pub struct OcelotEntity {
    parent: AnimalEntity,
}

impl EntityClass for OcelotEntity {
    inherit!();

    fn food_tag(&self, _cx: Cx) -> Option<FoodTag> {
        Some(ItemTag::OCELOT_FOOD)
    }

    fn test_mob_interaction(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractiveTag {
        if can_gain_trust(cx, item) {
            InteractiveTag::Feed
        } else {
            self.parent.test_mob_interaction(cx, hand, item)
        }
    }

    fn mob_interact(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        if can_gain_trust(cx, item) {
            InteractionResult::Success
        } else {
            self.parent.mob_interact(cx, hand, item)
        }
    }
}

fn can_gain_trust(cx: Cx, item: &GeyserItemStack) -> bool {
    let distance_squared = cx.session.player_entity().position().distance_squared(cx.base().position());
    !cx.flag(EntityFlag::Trusting) && cx.can_eat(item) && distance_squared < 9.0
}
