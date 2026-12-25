//! Java animate translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaAnimateTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaAnimateTranslator.java
//!
//! Handles entity animation events like leaving bed and critical hits.

use bedrock_protocol_rs::packet::{
    AnimateAction, AnimatePacket, SpawnParticleEffectPacket,
};
use bedrock_protocol_rs::types::Vector3f;

use geyserite_protocol_java::packets::clientbound::{Animation, ClientboundAnimatePacket};

use crate::entity::Pose;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java animate packets
///
/// Maps Java entity animations to Bedrock animate packets.
/// Some animations require special handling:
/// - MagicCriticalHit: Spawns custom particle effect
pub struct JavaAnimateTranslator;

impl PacketTranslator<ClientboundAnimatePacket> for JavaAnimateTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundAnimatePacket) {
        let animation = match packet.animation {
            Some(a) => a,
            None => {
                tracing::debug!("Received animate packet with no animation");
                return;
            }
        };

        let player = session.player_entity();
        let geyser_id = if packet.entity_id == player.entity_id() {
            player.geyser_id()
        } else {
            match session.entity_cache().read().get_entity_by_java_id(packet.entity_id) {
                Some(entity) => entity.geyser_id(),
                None => {
                    tracing::trace!("Received animate for unknown entity {}", packet.entity_id);
                    return;
                }
            }
        };

        match animation {
            Animation::CriticalHit => {
                let mut animate_packet = AnimatePacket {
                    action: AnimateAction::CriticalHit,
                    runtime_entity_id: geyser_id,
                    ..Default::default()
                };
                // Java uses data=55 for critical hits
                animate_packet.data = 55.0;
                session.send_packet(&animate_packet);
            }
            Animation::MagicCriticalHit => {
                let mut animate_packet = AnimatePacket {
                    action: AnimateAction::MagicCriticalHit,
                    runtime_entity_id: geyser_id,
                    ..Default::default()
                };
                // Java uses data=15 for enchantment critical hits
                animate_packet.data = 15.0;
                session.send_packet(&animate_packet);

                // Spawn custom particle effect "geyseropt:enchanted_hit_multiple"
                // This particle is defined in the GeyserOptionalPack resource pack
                let particle_packet = SpawnParticleEffectPacket::attached_to_entity(
                    session.bedrock_dimension() as u8,
                    geyser_id as i64,
                    Vector3f::new(0.0, 0.0, 0.0),
                    "geyseropt:enchanted_hit_multiple",
                );
                session.send_packet(&particle_packet);
            }
            Animation::WakeUp => {
                // Otherwise the offset of a sleeping player stays
                session.player_entity().set_pose(session, Pose::Standing);
                let animate_packet = AnimatePacket {
                    action: AnimateAction::WakeUp,
                    runtime_entity_id: geyser_id,
                    ..Default::default()
                };
                session.send_packet(&animate_packet);
            }
        }

        tracing::debug!(
            "Sent animate {:?} for entity {} (geyser_id={})",
            animation,
            packet.entity_id,
            geyser_id
        );
    }
}
