//! Swinging arms, critical hits and leaving the bed
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaAnimateTranslator.java

use bedrock_protocol_rs::packet::{
    AnimateAction, AnimateEntityPacket, AnimatePacket, EntityEventType, SpawnParticleEffectPacket,
};
use bedrock_protocol_rs::types::Vector3f;
use geyserite_protocol_java::packets::clientbound::{Animation, ClientboundAnimatePacket};

use crate::entity::Pose;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

pub struct JavaAnimateTranslator;

impl PacketTranslator<ClientboundAnimatePacket> for JavaAnimateTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundAnimatePacket) {
        let Some(animation) = packet.animation else { return };
        let Some(entity) = session.get_entity_by_java_id(packet.entity_id) else { return };
        let geyser_id = entity.geyser_id();
        let cx = entity.cx(session);

        let (action, data) = match animation {
            Animation::SwingArm if cx.class().use_arm_swing_attack(cx) => {
                cx.play_entity_event(EntityEventType::AttackStart, 0);
                return;
            }
            Animation::SwingArm => {
                if entity.is_session_player() {
                    session.activate_arm_animation_ticking();
                }
                (AnimateAction::SwingArm, 0.0)
            }
            Animation::SwingOffhand => {
                // Only the optional pack of Geyser has this animation
                session.send_packet(&AnimateEntityPacket::offhand_swing(geyser_id));
                return;
            }
            Animation::CriticalHit => (AnimateAction::CriticalHit, 55.0),
            Animation::EnchantmentCriticalHit => {
                session.send_packet(&SpawnParticleEffectPacket::attached_to_entity(
                    session.bedrock_dimension() as u8,
                    geyser_id as i64,
                    Vector3f::new(0.0, 0.0, 0.0),
                    "geyseropt:enchanted_hit_multiple",
                ));
                (AnimateAction::MagicCriticalHit, 15.0)
            }
            Animation::LeaveBed => {
                // Otherwise the offset of a sleeping player stays
                session.player_entity().set_pose(session, Pose::Standing);
                (AnimateAction::WakeUp, 0.0)
            }
        };
        session.send_packet(&AnimatePacket { action, runtime_entity_id: geyser_id, data, ..Default::default() });
    }
}
