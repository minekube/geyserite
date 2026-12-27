//! Ported from: org/geysermc/geyser/entity/type/living/animal/tameable/ParrotEntity.java

use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::super::super::{Cx, EntityClass};
use super::tameable_entity::sit_or_stand;
use super::TameableEntity;
use crate::entity::EntityFlag;
use crate::inventory::GeyserItemStack;
use crate::session::cache::tags::ItemTag;
use crate::util::{InteractionResult, InteractiveTag};

#[derive(Default)]
pub struct ParrotEntity {
    parent: TameableEntity,
}

impl EntityClass for ParrotEntity {
    inherit!();

    fn test_mob_interaction(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractiveTag {
        if can_be_fed(cx, item) {
            InteractiveTag::Feed
        } else if self.obeys_player(cx) {
            sit_or_stand(cx)
        } else {
            self.parent.test_mob_interaction(cx, hand, item)
        }
    }

    fn mob_interact(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        if can_be_fed(cx, item) || self.obeys_player(cx) {
            InteractionResult::Success
        } else {
            self.parent.mob_interact(cx, hand, item)
        }
    }
}

impl ParrotEntity {
    fn obeys_player(&self, cx: Cx) -> bool {
        cx.base().is_on_ground() && cx.flag(EntityFlag::Tamed) && self.parent.is_owned_by_player(cx)
    }
}

/// Seeds tame it, and cookies kill it
fn can_be_fed(cx: Cx, item: &GeyserItemStack) -> bool {
    !cx.flag(EntityFlag::Tamed) && cx.is_in_tag(item, &ItemTag::PARROT_FOOD)
        || cx.is_in_tag(item, &ItemTag::PARROT_POISONOUS_FOOD)
}
