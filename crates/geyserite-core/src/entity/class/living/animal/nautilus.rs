//! Ported from: org/geysermc/geyser/entity/type/living/animal/nautilus/AbstractNautilusEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/animal/nautilus/NautilusEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/animal/nautilus/ZombieNautilusEntity.java

use bedrock_protocol_rs::types::entity_data_id;
use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::super::{Cx, EntityClass};
use super::TameableEntity;
use crate::entity::class::FoodTag;
use crate::entity::{EntityFlag, EquipmentSlot};
use crate::inventory::GeyserItemStack;
use crate::registry::java::JavaRegistries;
use crate::session::cache::tags::ItemTag;
use crate::util::InteractiveTag;

/// The name of the property on Bedrock
pub const VARIANT: &str = "variant";
pub const VARIANTS: [&str; 2] = ["default", "coral"];

#[derive(Default)]
pub struct AbstractNautilusEntity {
    parent: TameableEntity,
}

impl EntityClass for AbstractNautilusEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        cx.put_int(entity_data_id::CONTAINER_SIZE, 2);
        cx.set_flag(EntityFlag::WasdControlled, true);
    }

    fn food_tag(&self, _cx: Cx) -> Option<FoodTag> {
        Some(ItemTag::NAUTILUS_FOOD)
    }

    fn update_saddled(&self, cx: Cx, saddled: bool) {
        cx.set_flag(EntityFlag::CanDash, saddled);
        self.parent.update_saddled(cx, saddled);
        cx.update_jump_lock();
    }

    fn does_jump_dismount(&self, cx: Cx) -> bool {
        !cx.flag(EntityFlag::Saddled)
    }

    fn test_mob_interaction(&self, cx: Cx, hand: Hand, item: &GeyserItemStack) -> InteractiveTag {
        if cx.flag(EntityFlag::Angry) {
            return InteractiveTag::None;
        }
        if cx.flag(EntityFlag::Tamed) {
            let armor = cx.equipment(EquipmentSlot::Body);
            if cx.identifier(item).ends_with("_nautilus_armor") && armor.is_empty() && !cx.flag(EntityFlag::Baby) {
                return InteractiveTag::EquipNautilusArmor;
            }
            if cx.is(item, "shears") && cx.can_take_off(&armor) {
                return InteractiveTag::RemoveNautilusArmor;
            }
            if cx.can_repair(&armor, item) {
                return InteractiveTag::RepairWolfArmor;
            }
            if item.is_empty() {
                return InteractiveTag::RideHorse;
            }
        } else if cx.flag(EntityFlag::Baby) {
            if cx.can_eat(item) {
                return InteractiveTag::Feed;
            }
        } else if cx.is_in_tag(item, &ItemTag::NAUTILUS_TAMING_ITEMS) {
            return InteractiveTag::Tame;
        }
        self.parent.test_mob_interaction(cx, hand, item)
    }

    fn can_use_slot(&self, cx: Cx, slot: EquipmentSlot) -> bool {
        !matches!(slot, EquipmentSlot::Saddle | EquipmentSlot::Body)
            || cx.is_alive() && !cx.class().is_baby(cx) && cx.flag(EntityFlag::Tamed)
    }
}

impl AbstractNautilusEntity {
    pub fn set_dashing(&self, cx: Cx, is_dashing: bool) {
        if is_dashing {
            cx.set_flag(EntityFlag::HasDashCooldown, true);
            cx.session.change_vehicle(cx.entity, |it| it.start_dash(cx.session.ticks()));
        }
    }
}

impl Cx<'_> {
    pub fn can_take_off(self, armor: &GeyserItemStack) -> bool {
        !armor.is_empty() && (self.session.game_mode() == CREATIVE || !self.prevents_armor_change(armor))
    }

    pub fn can_repair(self, armor: &GeyserItemStack, item: &GeyserItemStack) -> bool {
        !armor.is_empty() && armor.is_damaged() && self.is_repaired_by(armor, item)
    }
}

const CREATIVE: u32 = 1;

#[derive(Default)]
pub struct NautilusEntity {
    parent: AbstractNautilusEntity,
}

impl EntityClass for NautilusEntity {
    inherit!();
}

#[derive(Default)]
pub struct ZombieNautilusEntity {
    parent: AbstractNautilusEntity,
}

impl EntityClass for ZombieNautilusEntity {
    inherit!();
}

impl ZombieNautilusEntity {
    pub fn set_variant(&self, cx: Cx, variant: i32) {
        if let Some(variant) = cx.variant(JavaRegistries::ZOMBIE_NAUTILUS_VARIANT, variant) {
            cx.set_enum_property(VARIANT, VARIANTS[variant]);
        }
    }
}
