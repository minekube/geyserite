//! What pigs and striders have in common, which only take a saddle and a rider
//!
//! Ported from: org/geysermc/geyser/util/EntityUtils.java

use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::super::{Cx, EntityClass};
use crate::entity::EntityFlag;
use crate::inventory::GeyserItemStack;
use crate::util::{InteractionResult, InteractiveTag};

impl Cx<'_> {
    /// Ported from: `EntityUtils.attemptToSaddle`
    pub fn can_be_saddled(self, item: &GeyserItemStack) -> bool {
        self.is(item, "saddle") && !self.flag(EntityFlag::Saddled) && !self.flag(EntityFlag::Baby)
    }

    fn can_be_mounted(self, item: &GeyserItemStack) -> bool {
        !self.can_eat(item)
            && self.flag(EntityFlag::Saddled)
            && !self.has_passengers()
            && !self.session.sneaking()
    }
}

pub fn test_interaction(
    cx: Cx,
    hand: Hand,
    item: &GeyserItemStack,
    animal: &dyn EntityClass,
    mount: InteractiveTag,
) -> InteractiveTag {
    if cx.can_be_mounted(item) {
        return mount;
    }
    match animal.test_mob_interaction(cx, hand, item) {
        InteractiveTag::None if cx.can_be_saddled(item) => InteractiveTag::Saddle,
        tag => tag,
    }
}

pub fn interact(cx: Cx, hand: Hand, item: &GeyserItemStack, animal: &dyn EntityClass) -> InteractionResult {
    if cx.can_be_mounted(item) {
        return InteractionResult::Success;
    }
    let result = animal.mob_interact(cx, hand, item);
    if !result.consumes_action() && cx.can_be_saddled(item) {
        return InteractionResult::Success;
    }
    result
}
