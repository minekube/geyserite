//! Ported from: org/geysermc/geyser/entity/type/living/monster/GuardianEntity.java
//! Ported from: org/geysermc/geyser/entity/type/living/monster/ElderGuardianEntity.java

use bedrock_protocol_rs::types::entity_data_id;

use super::super::super::{Cx, EntityClass};
use super::MonsterEntity;
use crate::entity::EntityFlag;

#[derive(Default)]
pub struct GuardianEntity {
    parent: MonsterEntity,
}

impl EntityClass for GuardianEntity {
    inherit!();
}

impl GuardianEntity {
    /// Whom its beam points at
    pub fn set_guardian_target(&self, cx: Cx, target: i32) {
        cx.put_entity(entity_data_id::TARGET_EID, target);
    }
}

#[derive(Default)]
pub struct ElderGuardianEntity {
    parent: GuardianEntity,
}

impl EntityClass for ElderGuardianEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        // Otherwise it is only a larger guardian
        cx.set_flag(EntityFlag::Elder, true);
    }
}
