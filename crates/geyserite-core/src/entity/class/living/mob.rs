//! Everything that is alive except for players and armor stands
//!
//! Ported from: org/geysermc/geyser/entity/type/living/MobEntity.java

use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};
use geyserite_protocol_java::packets::serverbound::Hand;

use super::super::items::EQUIPMENT_SLOTS;
use super::super::{Cx, EntityClass};
use super::LivingEntity;
use crate::entity::EntityFlag;
use crate::inventory::GeyserItemStack;
use crate::item::EnchantmentComponent;
use crate::util::item_utils::ItemUtils;
use crate::util::{InteractionResult, InteractiveTag};

#[derive(Default)]
pub struct MobEntity {
    parent: LivingEntity,
}

impl EntityClass for MobEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        cx.class().set_leash_holder_id(cx, -1);
    }

    fn set_mob_flags(&self, cx: Cx, flags: i8) {
        cx.set_flag(EntityFlag::NoAi, flags & 0x01 != 0);
    }

    fn can_be_leashed(&self, cx: Cx) -> bool {
        !cx.class().is_enemy(cx)
    }

    fn set_leash_holder_id(&self, cx: Cx, holder: i64) {
        cx.base().set_leash_holder_bedrock_id(holder);
        cx.put(entity_data_id::LEASH_HOLDER, EntityDataValue::Long(holder));
    }

    fn test_interaction(&self, cx: Cx, hand: Hand) -> InteractiveTag {
        if !cx.class().is_alive(cx) {
            return InteractiveTag::None;
        }
        if cx.is_leashed_to_player() {
            return InteractiveTag::Unleash;
        }
        let item = cx.item_in_hand(hand);
        if cx.is(&item, "name_tag") && cx.interact_with_name_tag(&item).consumes_action() {
            return InteractiveTag::Name;
        }
        match cx.class().test_mob_interaction(cx, hand, &item) {
            InteractiveTag::None => self.parent.test_interaction(cx, hand),
            tag => tag,
        }
    }

    fn interact(&self, cx: Cx, hand: Hand) -> InteractionResult {
        if !cx.class().is_alive(cx) {
            return InteractionResult::Pass;
        }
        let item = cx.item_in_hand(hand);
        let result = priority_interaction(cx, &item);
        if result.consumes_action() {
            return result;
        }
        let result = cx.class().mob_interact(cx, hand, &item);
        if result.consumes_action() {
            return result;
        }
        self.parent.interact(cx, hand)
    }
}

impl MobEntity {
    pub fn can_shear_equipment(&self, cx: Cx) -> bool {
        !cx.has_passengers()
            && EQUIPMENT_SLOTS.into_iter().any(|slot| {
                let item = cx.equipment(slot);
                let prevents_change = || {
                    let registries = cx.session.java_registries();
                    ItemUtils::has_effect(&registries, &item, EnchantmentComponent::PreventArmorChange)
                };
                cx.equippable(&item).is_some_and(|equippable| equippable.can_be_sheared)
                    && (cx.session.game_mode() == 1 || !prevents_change())
            })
    }
}

fn priority_interaction(cx: Cx, item: &GeyserItemStack) -> InteractionResult {
    if cx.is(item, "name_tag") {
        cx.interact_with_name_tag(item)
    } else if cx.is_spawn_egg(item) {
        // Spawns a child
        InteractionResult::Consume
    } else {
        InteractionResult::Pass
    }
}
