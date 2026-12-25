//! Ported from: org/geysermc/geyser/entity/type/living/monster/raid/RavagerEntity.java

use std::time::Duration;

use super::super::super::super::{Cx, EntityClass};
use super::RaidParticipantEntity;
use crate::entity::EntityFlag;

#[derive(Default)]
pub struct RavagerEntity {
    parent: RaidParticipantEntity,
}

impl EntityClass for RavagerEntity {
    inherit!();

    fn use_arm_swing_attack(&self, cx: Cx) -> bool {
        // Its attack only plays when the flag comes back
        cx.set_flag(EntityFlag::DelayedAttack, false);
        cx.update_bedrock_metadata();
        let geyser_id = cx.entity.geyser_id();
        cx.session.schedule_in_event_loop(Duration::from_millis(75), move |session| {
            let ravager = session.entity_cache().read().get_entity_by_geyser_id(geyser_id);
            if let Some(ravager) = ravager {
                let cx = Cx::new(&session, ravager.as_ref());
                cx.set_flag(EntityFlag::DelayedAttack, true);
                cx.update_bedrock_metadata();
            }
        });
        true
    }
}
