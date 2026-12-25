//! Ported from: org/geysermc/geyser/entity/type/living/animal/horse/SkeletonHorseEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/animal/horse/ZombieHorseEntity.java

use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::super::super::{Cx, EntityClass};
use super::AbstractHorseEntity;
use crate::entity::EntityFlag;
use crate::inventory::GeyserItemStack;
use crate::util::{InteractionResult, InteractiveTag};

/// Ported from: `AbstractHorseEntity.testUndeadHorseInteraction`
fn test_interaction(horse: &AbstractHorseEntity, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractiveTag {
    if !cx.flag(EntityFlag::Tamed) {
        InteractiveTag::None
    } else if cx.class().is_baby(cx) {
        horse.test_mob_interaction(cx, hand, item)
    } else if cx.session.sneaking() {
        InteractiveTag::OpenContainer
    } else if cx.has_passengers() {
        horse.test_mob_interaction(cx, hand, item)
    } else if cx.is(item, "saddle") {
        InteractiveTag::OpenContainer
    } else if horse.test_saddle(cx) {
        InteractiveTag::Saddle
    } else {
        InteractiveTag::RideHorse
    }
}

/// Ported from: `AbstractHorseEntity.undeadHorseInteract`
fn interact(horse: &AbstractHorseEntity, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractionResult {
    if !cx.flag(EntityFlag::Tamed) {
        InteractionResult::Pass
    } else if cx.class().is_baby(cx) || !cx.session.sneaking() && cx.has_passengers() {
        horse.mob_interact(cx, hand, item)
    } else {
        InteractionResult::Success
    }
}

macro_rules! undead_horses {
    ($($name:ident),*) => {$(
        #[derive(Default)]
        pub struct $name {
            parent: AbstractHorseEntity,
        }

        impl EntityClass for $name {
            inherit!();

            fn test_mob_interaction(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractiveTag {
                test_interaction(&self.parent, cx, hand, item)
            }

            fn mob_interact(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractionResult {
                interact(&self.parent, cx, hand, item)
            }
        }
    )*};
}

undead_horses!(SkeletonHorseEntity, ZombieHorseEntity);
