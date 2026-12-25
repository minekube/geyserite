//! How piglins and pillagers hold a crossbow
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/PiglinEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/monster/raid/PillagerEntity.java

use bedrock_protocol_rs::types::entity_data_id;
use geyserite_protocol_java::data::{DataComponentType, DataComponentValue};

use super::super::super::Cx;
use crate::entity::EntityFlag;
use crate::inventory::GeyserItemStack;

impl Cx<'_> {
    pub fn set_charging_crossbow(self, is_charging: bool) {
        self.set_flag(EntityFlag::Charging, is_charging);
        self.put_byte(entity_data_id::CHARGE_AMOUNT, if is_charging { 64 } else { 0 });
    }

    /// Shows if the crossbow is loaded.
    pub fn update_crossbow(self, crossbow: &GeyserItemStack) {
        if self.is_loaded_crossbow(crossbow) {
            self.put_byte(entity_data_id::CHARGE_AMOUNT, i8::MAX);
            self.set_flag(EntityFlag::Charging, false);
            self.set_flag(EntityFlag::Charged, true);
            self.set_flag(EntityFlag::UsingItem, true);
        } else if self.flag(EntityFlag::Charged) {
            self.reset_crossbow();
        }
    }

    pub fn reset_crossbow(self) {
        self.put_byte(entity_data_id::CHARGE_AMOUNT, 0);
        self.set_flag(EntityFlag::Charged, false);
        self.set_flag(EntityFlag::UsingItem, false);
    }

    pub fn is_loaded_crossbow(self, item: &GeyserItemStack) -> bool {
        match self.component(item, DataComponentType::ChargedProjectiles) {
            Some(DataComponentValue::ItemStackList(projectiles)) => !projectiles.is_empty(),
            _ => false,
        }
    }
}
