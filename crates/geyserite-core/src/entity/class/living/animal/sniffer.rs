//! Ported from: org/geysermc/geyser/entity/type/living/animal/SnifferEntity.java

use bedrock_protocol_rs::packet::{level_events, sound_events, LevelEventPacket, LevelSoundEventPacket};

use super::super::super::{Cx, EntityClass, Field};
use super::AnimalEntity;
use crate::entity::class::FoodTag;
use crate::entity::{EntityFlag, Pose, Vec3f};
use crate::session::cache::tags::ItemTag;

const DIG_TICKS: i32 = 120;
/// How many ticks before the end the ground breaks
const PARTICLE_TICKS: i32 = DIG_TICKS - 34;

/// What it is doing, in the ids of Java
mod state {
    pub const FEELING_HAPPY: i32 = 1;
    pub const SNIFFING: i32 = 3;
    pub const SEARCHING: i32 = 4;
    pub const DIGGING: i32 = 5;
    pub const RISING: i32 = 6;
}

#[derive(Default)]
pub struct SnifferEntity {
    parent: AnimalEntity,
    pose: Field<Pose>,
    dig_ticks: Field<i32>,
}

impl EntityClass for SnifferEntity {
    inherit!();

    fn food_tag(&self, _cx: Cx) -> Option<FoodTag> {
        Some(ItemTag::SNIFFER_FOOD)
    }

    fn set_pose(&self, cx: Cx, pose: Pose) {
        self.pose.set(pose);
        self.parent.set_pose(cx, pose);
    }

    fn set_dimensions_from_pose(&self, cx: Cx, pose: Pose) {
        if cx.flag(EntityFlag::Digging) {
            cx.set_dimensions(cx.definition().width, cx.definition().height - 0.4);
        } else {
            self.parent.set_dimensions_from_pose(cx, pose);
        }
    }

    fn tick(&self, cx: Cx) {
        self.parent.tick(cx);
        // Java clients show the particles by themselves
        let ticks = self.dig_ticks.get() - 1;
        if ticks < 0 {
            return;
        }
        self.dig_ticks.set(ticks);
        if ticks < PARTICLE_TICKS && ticks % 5 == 0 {
            show_digging(cx, ticks % 10 == 0);
        }
    }
}

impl SnifferEntity {
    pub fn set_sniffer_state(&self, cx: Cx, state: i32) {
        // The client does the animation and the sound for scenting by itself
        cx.set_flag(EntityFlag::FeelingHappy, state == state::FEELING_HAPPY);
        cx.set_flag(EntityFlag::Scenting, state == state::SNIFFING);
        cx.set_flag(EntityFlag::Searching, state == state::SEARCHING);
        cx.set_flag(EntityFlag::Digging, state == state::DIGGING);
        cx.set_flag(EntityFlag::Rising, state == state::RISING);
        cx.class().set_dimensions_from_pose(cx, self.pose.get());
        self.dig_ticks.set(if state == state::DIGGING { DIG_TICKS } else { 0 });
    }
}

/// Shows the particles of the ground in front of the nose.
fn show_digging(cx: Cx, with_sound: bool) {
    const NOSE_DISTANCE: f32 = 2.25;
    let (sin, cos) = cx.base().yaw().to_radians().sin_cos();
    let nose = cx.entity.bedrock_position().add(Vec3f::new(-sin * NOSE_DISTANCE, 0.2, cos * NOSE_DISTANCE));
    let nose = Vec3f::new(nose.x.floor(), nose.y.floor(), nose.z.floor());
    let ground = cx.session.bedrock_block_id(cx.block_at(nose.down(1.0))) as i32;
    cx.session.send_packet(&LevelEventPacket {
        event_type: level_events::PARTICLE_DESTROY_BLOCK_NO_SOUND,
        position: nose.into(),
        data: ground,
    });
    if with_sound {
        cx.session.send_packet(&LevelSoundEventPacket {
            sound: sound_events::HIT,
            position: nose.into(),
            extra_data: ground,
            identifier: ":".to_string(),
            ..Default::default()
        });
    }
}
