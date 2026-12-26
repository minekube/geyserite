//! Ported from: org/geysermc/geyser/entity/type/living/monster/WardenEntity.java

use bedrock_protocol_rs::types::entity_data_id;

use super::super::super::{Cx, EntityClass, Field};
use super::MonsterEntity;
use crate::entity::{EntityFlag, Pose};

/// How many ticks are between two beats of its heart while it is calm
const CALM_HEARTBEAT: i32 = 40;
const SONIC_BOOM_TICKS: i32 = 3 * 20;

pub struct WardenEntity {
    parent: MonsterEntity,
    heartbeat_delay: Field<i32>,
    ticks: Field<i32>,
    sonic_boom_ticks: Field<i32>,
}

impl Default for WardenEntity {
    fn default() -> Self {
        Self {
            parent: MonsterEntity::default(),
            heartbeat_delay: Field::new(CALM_HEARTBEAT),
            ticks: Field::default(),
            sonic_boom_ticks: Field::default(),
        }
    }
}

impl EntityClass for WardenEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        // Java does this before its own field gets the 40, so the client hears nothing until the anger is known
        cx.put_int(entity_data_id::HEARTBEAT_INTERVAL_TICKS, 0);
    }

    fn set_pose(&self, cx: Cx, pose: Pose) {
        cx.set_flag(EntityFlag::Digging, pose == Pose::Digging);
        cx.set_flag(EntityFlag::Emerging, pose == Pose::Emerging);
        cx.set_flag(EntityFlag::Roaring, pose == Pose::Roaring);
        cx.set_flag(EntityFlag::Sniffing, pose == Pose::Sniffing);
        self.parent.set_pose(cx, pose);
    }

    fn tick(&self, cx: Cx) {
        self.parent.tick(cx);
        let ticks = self.ticks.get() + 1;
        self.ticks.set(ticks);
        if ticks % self.heartbeat_delay.get() == 0 && !cx.base().is_silent() {
            // Java clients play it by themselves, and Bedrock ones don't as all entities are muted
            let pitch = (rand::random::<f32>() - rand::random::<f32>()) * 0.2 + 1.0;
            cx.play_sound("mob.warden.heartbeat", 1.0, pitch);
        }
        let sonic_boom_ticks = self.sonic_boom_ticks.get();
        if sonic_boom_ticks > 0 {
            self.sonic_boom_ticks.set(sonic_boom_ticks - 1);
            if sonic_boom_ticks == 1 {
                cx.set_flag(EntityFlag::SonicBoom, false);
                cx.update_bedrock_metadata();
            }
        }
    }
}

impl WardenEntity {
    pub fn set_anger_level(&self, cx: Cx, anger: i32) {
        let anger = (anger as f32 / 80.0).clamp(0.0, 1.0);
        let delay = CALM_HEARTBEAT - (anger * 30.0).floor() as i32;
        self.heartbeat_delay.set(delay);
        cx.put_int(entity_data_id::HEARTBEAT_INTERVAL_TICKS, delay);
    }

    pub fn on_sonic_boom(&self, cx: Cx) {
        cx.set_flag(EntityFlag::SonicBoom, true);
        cx.update_bedrock_metadata();
        self.sonic_boom_ticks.set(SONIC_BOOM_TICKS);
    }
}
