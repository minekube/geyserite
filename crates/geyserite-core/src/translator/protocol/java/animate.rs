//! Critical hits and leaving the bed
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaAnimateTranslator.java

use bedrock_protocol_rs::packet::{AnimateAction, AnimatePacket, SpawnParticleEffectPacket};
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
        let (action, data) = match animation {
            Animation::CriticalHit => (AnimateAction::CriticalHit, 55.0),
            Animation::MagicCriticalHit => {
                session.send_packet(&SpawnParticleEffectPacket::attached_to_entity(
                    session.bedrock_dimension() as u8,
                    geyser_id as i64,
                    Vector3f::new(0.0, 0.0, 0.0),
                    "geyseropt:enchanted_hit_multiple",
                ));
                (AnimateAction::MagicCriticalHit, 15.0)
            }
            Animation::WakeUp => {
                // Otherwise the offset of a sleeping player stays
                session.player_entity().set_pose(session, Pose::Standing);
                (AnimateAction::WakeUp, 0.0)
            }
        };
        session.send_packet(&AnimatePacket { action, runtime_entity_id: geyser_id, data, ..Default::default() });
    }
}
