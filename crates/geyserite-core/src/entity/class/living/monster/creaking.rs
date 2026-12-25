//! Ported from: org/geysermc/geyser/entity/type/living/monster/CreakingEntity.java

use bedrock_protocol_rs::packet::LevelEventGenericPacket;
use nbtx::Value;

use super::super::super::{Cx, EntityClass, Field};
use super::MonsterEntity;
use crate::entity::EntityFlag;
use crate::util::nbt_map::Compound;

pub const STATE: &str = "creaking_state";
pub const STATES: [&str; 5] = ["neutral", "hostile_observed", "hostile_unobserved", "twitching", "crumbling"];
/// Bedrock wants it to be declared, but what it does is not known.
pub const SWAYING_TICKS: &str = "creaking_swaying_ticks";

#[derive(Default)]
pub struct CreakingEntity {
    parent: MonsterEntity,
    /// The heart it belongs to
    home: Field<Option<(i32, i32, i32)>>,
}

impl EntityClass for CreakingEntity {
    inherit!();

    fn initialize_metadata(&self, cx: Cx) {
        self.parent.initialize_metadata(cx);
        cx.set_flag(EntityFlag::FireImmune, true);
    }
}

impl CreakingEntity {
    /// It stands still while a player looks at it.
    pub fn set_can_move(&self, cx: Cx, can_move: bool) {
        cx.set_flag(EntityFlag::BodyRotationBlocked, !can_move);
        cx.set_enum_property(STATE, if can_move { "hostile_unobserved" } else { "hostile_observed" });
    }

    pub fn set_active(&self, cx: Cx, is_active: bool) {
        if !is_active {
            cx.set_enum_property(STATE, "neutral");
        }
    }

    pub fn set_is_tearing_down(&self, cx: Cx, is_tearing_down: bool) {
        if is_tearing_down {
            cx.set_enum_property(STATE, "crumbling");
        }
    }

    pub fn set_home_pos(&self, _cx: Cx, home: Option<(i32, i32, i32)>) {
        self.home.set(home);
    }

    /// Shows the trail to its heart, for when someone hits it.
    pub fn create_particle_beam(&self, cx: Cx) {
        const PARTICLE_CREAKING_HEART_TRIAL: i32 = 9816;
        let Some((x, y, z)) = self.home.get() else {
            return;
        };
        let position = cx.entity.bedrock_position();
        let mut tag = Compound::from(
            [
                ("CreakingX", position.x),
                ("CreakingY", position.y),
                ("CreakingZ", position.z),
                ("HeartX", x as f32),
                ("HeartY", y as f32),
                ("HeartZ", z as f32),
            ]
            .map(|(key, value)| (key.to_string(), Value::Float(value))),
        );
        tag.insert("CreakingAmount".to_string(), Value::Int(20));
        tag.insert("HeartAmount".to_string(), Value::Int(20));
        match nbtx::to_net_bytes(&Value::Compound(tag)) {
            Ok(bytes) => {
                // This packet has the compound without the type and the empty name before it
                let packet = LevelEventGenericPacket::new(PARTICLE_CREAKING_HEART_TRIAL);
                cx.session.send_packet(&packet.with_tag(bytes[2..].to_vec()));
            }
            Err(error) => tracing::warn!("Can't write the trail of a creaking: {error}"),
        }
    }
}
