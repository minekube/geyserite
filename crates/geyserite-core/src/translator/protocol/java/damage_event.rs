//! Java damage event translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaDamageEventTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaDamageEventTranslator.java
//!
//! Handles damage events - triggers hurt animation on entities that take damage.

use bedrock_protocol_rs::packet::{EntityEventPacket, EntityEventType};

use geyserite_protocol_java::packets::clientbound::ClientboundDamageEventPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java damage event packets
///
/// When an entity takes damage, this sends a HURT event to the Bedrock client
/// to play the damage animation (red flash).
pub struct JavaDamageEventTranslator;

impl PacketTranslator<ClientboundDamageEventPacket> for JavaDamageEventTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundDamageEventPacket) {
        let entity_cache = session.entity_cache().read();
        let entity = match entity_cache.get_entity_by_java_id(packet.entity_id) {
            Some(e) => e,
            None => {
                tracing::trace!("Received damage event for unknown entity {}", packet.entity_id);
                return;
            }
        };

        let geyser_id = entity.geyser_id();
        drop(entity_cache);

        // Note: Java Geyser also just sends a generic HURT event here.
        // The comment "We can probably actually map damage types" exists in Java
        // but hasn't been implemented - damage types don't affect the visual effect.
        let event_packet = EntityEventPacket::new(geyser_id, EntityEventType::Hurt, 0);

        tracing::debug!(
            "Sending damage event for entity {} (geyser_id={}), source_type={}, cause={}, direct={}",
            packet.entity_id,
            geyser_id,
            packet.source_type_id,
            packet.source_cause_id,
            packet.source_direct_id
        );

        session.send_packet(&event_packet);
    }
}
