//! Splash and lingering potions in the air
//!
//! Ported from: org/geysermc/geyser/entity/type/ThrownPotionEntity.java

use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue};
use geyserite_protocol_java::data::EntityType;
use geyserite_protocol_java::packets::ItemStackJava;

use super::super::{Cx, EntityClass};
use super::ThrowableItemEntity;
use crate::entity::EntityFlag;
use crate::inventory::potion::Potion;

#[derive(Default)]
pub struct ThrownPotionEntity {
    parent: ThrowableItemEntity,
}

impl EntityClass for ThrownPotionEntity {
    inherit!();

    fn set_thrown_item(&self, cx: Cx, item: ItemStackJava) {
        let set_potion = |id| cx.put(entity_data_id::AUX_VALUE_DATA, EntityDataValue::Short(id));
        if item.is_empty() {
            set_potion(0);
            cx.set_flag(EntityFlag::Enchanted, false);
            cx.set_flag(EntityFlag::Lingering, false);
            return;
        }
        if item.data_components.is_empty() {
            return;
        }
        if let Some(contents) = item.data_components.get_potion_contents() {
            match Potion::from_java_id(contents.potion_id) {
                Some(potion) => {
                    set_potion(potion.bedrock_id());
                    // These four have no effect
                    let is_enchanted =
                        !matches!(potion, Potion::Water | Potion::Mundane | Potion::Thick | Potion::Awkward);
                    cx.set_flag(EntityFlag::Enchanted, is_enchanted);
                }
                None => {
                    set_potion(0);
                    tracing::debug!("Unknown java potion: {}", contents.potion_id);
                }
            }
        }
        cx.set_flag(EntityFlag::Lingering, cx.java_type() == EntityType::LingeringPotion);
    }
}
