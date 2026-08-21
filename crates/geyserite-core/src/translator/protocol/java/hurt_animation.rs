//! Java hurt animation translator
//!
//! Ported from: No direct equivalent in Geyser (uses DamageEvent instead)
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet/ingame/clientbound/entity/ClientboundHurtAnimationPacket.java
//!
//! Handles hurt animation packets - plays damage/hurt animation on entities.
//! This packet was added in newer protocol versions and triggers the red flash + knockback animation.

use bedrock_protocol_rs::packet::{EntityEventPacket, EntityEventType};

use geyserite_protocol_java::packets::clientbound::ClientboundHurtAnimationPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java hurt animation packets
///
/// Sends an entity event to trigger the hurt animation (red flash) on Bedrock.
pub struct JavaHurtAnimationTranslator;

impl PacketTranslator<ClientboundHurtAnimationPacket> for JavaHurtAnimationTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundHurtAnimationPacket) {
        // Use session method to find entity (includes session player check)
        let entity = match session.get_entity_by_java_id(packet.entity_id) {
            Some(e) => e,
            None => {
                tracing::trace!(
                    "Received hurt animation for unknown entity {}",
                    packet.entity_id
                );
                return;
            }
        };

        let geyser_id = entity.geyser_id();

        // Send hurt animation as HURT event
        let event_packet = EntityEventPacket {
            runtime_entity_id: geyser_id,
            event_type: EntityEventType::Hurt,
            data: 0,
            fire_at_position: None,
        };

        tracing::debug!(
            "Sending hurt animation for entity {} (geyser_id={}), yaw={}",
            packet.entity_id,
            geyser_id,
            packet.yaw
        );

        session.send_packet(&event_packet);
    }
}
