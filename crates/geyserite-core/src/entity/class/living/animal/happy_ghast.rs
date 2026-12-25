//! Ported from: org/geysermc/geyser/entity/type/living/animal/HappyGhastEntity.java

use geyserite_api::EntityPropertyValue;
use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::super::{Cx, EntityClass, Field};
use super::super::{LivingEntity, MobEntity};
use super::AnimalEntity;
use crate::entity::class::FoodTag;
use crate::entity::{EntityFlag, EquipmentSlot};
use crate::inventory::GeyserItemStack;
use crate::session::cache::tags::ItemTag;
use crate::util::{InteractionResult, InteractiveTag};

pub const CAN_MOVE: &str = "can_move";

#[derive(Default)]
pub struct HappyGhastEntity {
    parent: AnimalEntity,
    stays_still: Field<bool>,
}

impl EntityClass for HappyGhastEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        for flag in [
            EntityFlag::CanFly,
            EntityFlag::CanWalk,
            EntityFlag::Tamed,
            EntityFlag::BodyRotationAlwaysFollowsHead,
            EntityFlag::Collidable,
            EntityFlag::WasdAirControlled,
            EntityFlag::DoesServerAuthOnlyDismount,
        ] {
            cx.set_flag(flag, true);
        }
    }

    fn food_tag(&self, _cx: Cx) -> Option<FoodTag> {
        Some(ItemTag::HAPPY_GHAST_FOOD)
    }

    fn baby_size(&self, _cx: Cx) -> f32 {
        0.2375
    }

    fn adult_size(&self, _cx: Cx) -> f32 {
        // Slightly larger, so that players on it don't fall into it
        1.001
    }

    fn set_baby(&self, cx: Cx, baby: bool) {
        self.parent.set_baby(cx, baby);
        // Players can only stand on adults
        cx.set_flag(EntityFlag::Collidable, !baby);
    }

    fn test_mob_interaction(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractiveTag {
        match action(cx, item) {
            Some(Action::EquipHarness) => InteractiveTag::EquipHarness,
            Some(Action::RemoveHarness) => InteractiveTag::RemoveHarness,
            Some(Action::Ride) => InteractiveTag::RideHorse,
            None => self.parent.test_mob_interaction(cx, hand, item),
        }
    }

    fn mob_interact(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        match action(cx, item) {
            Some(_) => InteractionResult::Success,
            None => self.parent.mob_interact(cx, hand, item),
        }
    }

    fn can_use_slot(&self, cx: Cx, slot: EquipmentSlot) -> bool {
        slot != EquipmentSlot::Body || cx.is_alive() && !cx.class().is_baby(cx)
    }
}

impl HappyGhastEntity {
    pub fn set_stays_still(&self, cx: Cx, stays_still: bool) {
        self.stays_still.set(stays_still);
        cx.set_property(CAN_MOVE, EntityPropertyValue::Boolean(!stays_still));
    }

    /// Whether a player on it can move it
    pub fn can_be_steered(&self, cx: Cx) -> bool {
        let has_harness = cx.class().find::<LivingEntity>().is_some_and(|living| living.has_body_armor(cx));
        has_harness && !self.stays_still.get()
    }
}

enum Action {
    EquipHarness,
    RemoveHarness,
    Ride,
}

fn action(cx: Cx, item: &GeyserItemStack) -> Option<Action> {
    if cx.class().is_baby(cx) {
        return None;
    }
    let has_harness = !cx.equipment(EquipmentSlot::Body).is_empty();
    let can_shear = || cx.class().find::<MobEntity>().is_some_and(|mob| mob.can_shear_equipment(cx));
    if cx.is_in_tag(item, &ItemTag::HARNESSES) && !has_harness {
        Some(Action::EquipHarness)
    } else if cx.session.sneaking() {
        None
    } else if cx.is(item, "shears") && can_shear() {
        Some(Action::RemoveHarness)
    } else if has_harness {
        Some(Action::Ride)
    } else {
        None
    }
}
