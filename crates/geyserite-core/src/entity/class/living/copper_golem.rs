//! Ported from: org/geysermc/geyser/entity/type/living/CopperGolemEntity.java

use geyserite_api::EntityPropertyValue;
use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::{Cx, EntityClass};
use super::MobEntity;
use crate::entity::EquipmentSlot;
use crate::inventory::GeyserItemStack;
use crate::session::cache::tags::ItemTag;
use crate::util::{InteractionResult, InteractiveTag};

pub const HAS_FLOWER: &str = "has_flower";
pub const CHEST_INTERACTION: &str = "chest_interaction";
/// In the order of the states of Java
pub const CHEST_INTERACTIONS: [&str; 5] = ["none", "take", "take_fail", "put", "put_fail"];
pub const OXIDATION_LEVEL: &str = "oxidation_level";
/// In the order of the states of Java
pub const OXIDATION_LEVELS: [&str; 4] = ["unoxidized", "exposed", "weathered", "oxidized"];

#[derive(Default)]
pub struct CopperGolemEntity {
    parent: MobEntity,
}

impl EntityClass for CopperGolemEntity {
    inherit!();

    fn set_equipment(&self, cx: Cx, slot: EquipmentSlot, item: GeyserItemStack) {
        if slot == EquipmentSlot::Saddle {
            cx.set_property(HAS_FLOWER, EntityPropertyValue::Boolean(cx.is(&item, "poppy")));
        }
        // This also sends the property
        self.parent.set_equipment(cx, slot, item);
    }

    fn test_mob_interaction(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractiveTag {
        if gives_item(cx, item) {
            InteractiveTag::DropItem
        } else if can_be_sheared(cx, item) {
            InteractiveTag::Shear
        } else if cx.is(item, "honeycomb") {
            InteractiveTag::WaxOn
        } else if cx.is_in_tag(item, &ItemTag::AXES) {
            // Java doesn't send if it has wax to scrape off
            InteractiveTag::Scrape
        } else {
            self.parent.test_mob_interaction(cx, hand, item)
        }
    }

    fn mob_interact(&self, cx: Cx, _hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        if gives_item(cx, item) || can_be_sheared(cx, item) {
            InteractionResult::Success
        } else {
            InteractionResult::Pass
        }
    }
}

impl CopperGolemEntity {
    pub fn set_weathering_state(&self, cx: Cx, state: i32) {
        cx.set_property_by_id(OXIDATION_LEVEL, &OXIDATION_LEVELS, state);
    }

    pub fn set_golem_state(&self, cx: Cx, state: i32) {
        cx.set_property_by_id(CHEST_INTERACTION, &CHEST_INTERACTIONS, state);
    }
}

fn gives_item(cx: Cx, item: &GeyserItemStack) -> bool {
    item.is_empty() && !cx.main_hand().is_empty()
}

fn can_be_sheared(cx: Cx, item: &GeyserItemStack) -> bool {
    cx.is(item, "shears")
        && cx.is_alive()
        && cx.is_in_tag(&cx.equipment(EquipmentSlot::Helmet), &ItemTag::SHEARABLE_FROM_COPPER_GOLEM)
}
