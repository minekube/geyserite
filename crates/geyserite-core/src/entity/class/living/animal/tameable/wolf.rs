//! Ported from: org/geysermc/geyser/entity/type/living/animal/tameable/WolfEntity.java

use bedrock_protocol_rs::types::entity_data_id;
use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::super::super::{Cx, EntityClass, Field};
use super::super::super::LivingEntity;
use super::tameable_entity::sit_or_stand;
use super::TameableEntity;
use crate::entity::class::FoodTag;
use crate::entity::{EntityFlag, EquipmentSlot};
use crate::inventory::GeyserItemStack;
use crate::registry::java::JavaRegistries;
use crate::session::cache::tags::ItemTag;
use crate::util::{InteractionResult, InteractiveTag};

pub const SOUND_VARIANT: &str = "sound_variant";
pub const SOUND_VARIANTS: [&str; 7] = ["default", "big", "cute", "grumpy", "mad", "puglin", "sad"];

const RED_COLLAR: i8 = 14;

pub struct WolfEntity {
    parent: TameableEntity,
    collar_color: Field<i8>,
}

impl Default for WolfEntity {
    fn default() -> Self {
        Self { parent: TameableEntity::default(), collar_color: Field::new(RED_COLLAR) }
    }
}

impl EntityClass for WolfEntity {
    inherit!();

    fn set_tameable_flags(&self, cx: Cx, flags: i8) {
        self.parent.set_tameable_flags(cx, flags);
        if cx.flag(EntityFlag::Angry) {
            cx.put_byte(entity_data_id::COLOR, 0);
        } else if cx.flag(EntityFlag::Tamed) {
            self.update_collar_color(cx);
            // The tail hangs at a wrong angle otherwise
            if let Some(living) = cx.class().find::<LivingEntity>() {
                living.send_health(cx);
            }
        }
    }

    fn food_tag(&self, _cx: Cx) -> Option<FoodTag> {
        Some(ItemTag::WOLF_FOOD)
    }

    fn can_be_leashed(&self, cx: Cx) -> bool {
        !cx.flag(EntityFlag::Angry)
    }

    fn test_mob_interaction(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractiveTag {
        if cx.flag(EntityFlag::Angry) {
            return InteractiveTag::None;
        }
        let is_tamed = cx.flag(EntityFlag::Tamed);
        if cx.is(item, "bone") && !is_tamed {
            return InteractiveTag::Tame;
        }
        if !is_tamed || !self.parent.is_owned_by_player(cx) {
            return self.parent.test_mob_interaction(cx, hand, item);
        }
        if let Some(color) = cx.dye_color(item) {
            // It doesn't sit down either with a dye of the same color
            return if color as i8 != self.collar_color.get() {
                InteractiveTag::Dye
            } else {
                self.parent.test_mob_interaction(cx, hand, item)
            };
        }
        let armor = cx.equipment(EquipmentSlot::Body);
        if cx.is(item, "wolf_armor") && !armor.is_empty() && !cx.flag(EntityFlag::Baby) {
            InteractiveTag::EquipWolfArmor
        } else if cx.is(item, "shears") && cx.can_take_off(&armor) {
            InteractiveTag::RemoveWolfArmor
        } else if cx.flag(EntityFlag::Sitting) && cx.can_repair(&armor, item) {
            InteractiveTag::RepairWolfArmor
        } else {
            sit_or_stand(cx)
        }
    }

    fn mob_interact(&self, cx: Cx, _hand: Hand, item: &GeyserItemStack) -> InteractionResult {
        if self.parent.is_owned_by_player(cx)
            || cx.flag(EntityFlag::Tamed)
            || cx.is(item, "bone") && !cx.flag(EntityFlag::Angry)
        {
            InteractionResult::Consume
        } else {
            InteractionResult::Pass
        }
    }
}

impl WolfEntity {
    pub fn set_collar_color(&self, cx: Cx, color: i32) {
        self.collar_color.set(color as i8);
        if cx.flag(EntityFlag::Tamed) && !cx.flag(EntityFlag::Angry) {
            self.update_collar_color(cx);
        }
    }

    pub fn set_wolf_anger_time(&self, cx: Cx, time: i64) {
        let is_angry = cx.is_time_ahead(time);
        cx.set_flag(EntityFlag::Angry, is_angry);
        cx.put_byte(entity_data_id::COLOR, if is_angry { 0 } else { self.collar_color.get() });
    }

    pub fn set_variant(&self, cx: Cx, variant: i32) {
        if let Some(variant) = cx.variant(JavaRegistries::WOLF_VARIANT, variant) {
            cx.put_int(entity_data_id::VARIANT, variant as i32);
        }
    }

    fn update_collar_color(&self, cx: Cx) {
        cx.put_byte(entity_data_id::COLOR, self.collar_color.get());
        if !self.parent.has_owner() {
            // The whole wolf has that color if it belongs to nobody
            cx.put_long(entity_data_id::OWNER_EID, cx.session.player_entity().geyser_id() as i64);
        }
    }
}
