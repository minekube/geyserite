//! Ported from: org/geysermc/geyser/entity/type/living/monster/GhastEntity.java

use bedrock_protocol_rs::types::entity_data_id;

use super::super::super::{Cx, EntityClass};
use super::MonsterEntity;

#[derive(Default)]
pub struct GhastEntity {
    parent: MonsterEntity,
}

impl EntityClass for GhastEntity {
    inherit!();
}

impl GhastEntity {
    pub fn set_ghast_attacking(&self, cx: Cx, is_attacking: bool) {
        cx.put_byte(entity_data_id::CHARGE_AMOUNT, is_attacking.into());
    }
}
