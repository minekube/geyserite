//! Java remove entities translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaRemoveEntitiesTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaRemoveEntitiesTranslator.java
//!
//! Handles entity removal (despawning) from the Java server.

use bedrock_protocol_rs::packet::RemoveEntityPacket;

use geyserite_protocol_java::packets::clientbound::ClientboundRemoveEntitiesPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java remove entities packets to Bedrock RemoveActor packets
pub struct JavaRemoveEntitiesTranslator;

impl PacketTranslator<ClientboundRemoveEntitiesPacket> for JavaRemoveEntitiesTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundRemoveEntitiesPacket) {
        for entity_id in packet.entity_ids {
            // Look up entity in cache and get Geyser ID before removal
            let geyser_id = {
                let cache = session.entity_cache().read();
                cache.get_geyser_id(entity_id)
            };

            if let Some(geyser_id) = geyser_id {
                // Remove from cache (this also calls despawn on the entity)
                session.entity_cache().write().remove_entity_by_java_id(entity_id);

                // Send removal packet to Bedrock client
                let remove_packet = RemoveEntityPacket::new(geyser_id as i64);

                session.send_packet(&remove_packet);

                tracing::trace!("Removed entity {} (geyser: {})", entity_id, geyser_id);
            } else {
                tracing::trace!("RemoveEntities for unknown entity {}", entity_id);
            }
        }
    }
}
