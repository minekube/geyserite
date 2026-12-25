//! The fangs that evokers let come out of the ground
//!
//! Ported from: org/geysermc/geyser/entity/type/EvokerFangsEntity.java

use bedrock_protocol_rs::types::entity_data_id;

use super::super::{Cx, EntityClass, Field, Root};

/// How long they stay after the attack, in ticks
const LIFETIME: i32 = 22;

pub struct EvokerFangsEntity {
    parent: Root,
    ticks_left: Field<i32>,
    attack_started: Field<bool>,
}

impl Default for EvokerFangsEntity {
    fn default() -> Self {
        Self { parent: Root, ticks_left: Field::new(LIFETIME), attack_started: Field::default() }
    }
}

impl EntityClass for EvokerFangsEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        // They are invisible without it
        cx.put_int(entity_data_id::DATA_LIFETIME_TICKS, LIFETIME);
    }

    fn tick(&self, cx: Cx) {
        if !self.attack_started.get() {
            return;
        }
        let ticks_left = self.ticks_left.get() - 1;
        self.ticks_left.set(ticks_left);
        if ticks_left > 0 && ticks_left % 2 == 0 {
            cx.put_int(entity_data_id::DATA_LIFETIME_TICKS, ticks_left);
            cx.update_bedrock_metadata();
        }
    }
}

impl EvokerFangsEntity {
    pub fn start_attack(&self, cx: Cx) {
        self.attack_started.set(true);
        if !cx.base().is_silent() {
            cx.play_sound("mob.evocation_fangs.attack", 1.0, rand::random::<f32>() * 0.2 + 0.85);
        }
    }
}
