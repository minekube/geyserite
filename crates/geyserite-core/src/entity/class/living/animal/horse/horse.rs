//! Ported from: org/geysermc/geyser/entity/type/living/animal/horse/HorseEntity.java

use bedrock_protocol_rs::types::entity_data_id;

use super::super::super::super::{Cx, EntityClass};
use super::AbstractHorseEntity;
use crate::entity::EquipmentSlot;

#[derive(Default)]
pub struct HorseEntity {
    parent: AbstractHorseEntity,
}

impl EntityClass for HorseEntity {
    inherit!();

    fn can_use_slot(&self, _cx: Cx, _slot: EquipmentSlot) -> bool {
        true
    }
}

impl HorseEntity {
    /// The color and the markings are one number on Java.
    pub fn set_horse_variant(&self, cx: Cx, variant: i32) {
        const MARKINGS: i32 = 5;
        cx.put_int(entity_data_id::VARIANT, variant & 0xff);
        cx.put_int(entity_data_id::MARK_VARIANT, (variant >> 8) % MARKINGS);
    }
}
