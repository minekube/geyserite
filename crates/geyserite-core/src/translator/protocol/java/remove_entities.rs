//! Java remove entities translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/JavaRemoveEntitiesTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/JavaRemoveEntitiesTranslator.java
//!
//! Handles entity removal (despawning) from the Java server.

use geyserite_protocol_java::packets::clientbound::ClientboundRemoveEntitiesPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java remove entities packets to Bedrock RemoveActor packets
pub struct JavaRemoveEntitiesTranslator;

impl PacketTranslator<ClientboundRemoveEntitiesPacket> for JavaRemoveEntitiesTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundRemoveEntitiesPacket) {
        for entity_id in packet.entity_ids {
            let entity = session.entity_cache().read().get_entity_by_java_id(entity_id);
            match entity {
                Some(entity) => session.remove_entity(&entity),
                None => tracing::trace!("RemoveEntities for unknown entity {}", entity_id),
            }
        }
    }
}
