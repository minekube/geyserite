//! Bedrock entity pick request translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockEntityPickRequestTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockEntityPickRequestTranslator.java
//!
//! Handles entity pick requests (middle-click on entity in creative)

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Bedrock entity pick request packet
#[derive(Debug, Clone)]
pub struct ServerboundEntityPickRequestPacket {
    /// Runtime entity ID
    pub runtime_entity_id: u64,
    /// Hotbar slot to place spawn egg
    pub hotbar_slot: u8,
}

/// Translator for Bedrock entity pick request packets
pub struct BedrockEntityPickRequestTranslator;

impl PacketTranslator<ServerboundEntityPickRequestPacket> for BedrockEntityPickRequestTranslator {
    fn translate(&self, session: &GeyserSession, packet: ServerboundEntityPickRequestPacket) {
        // Only works in creative mode (instabuild)
        // As of Java Edition 1.19.3, this packet is only accepted in creative
        if !session.instabuild() {
            tracing::trace!(
                "Entity pick ignored - not in creative mode"
            );
            return;
        }

        // Get entity by Geyser runtime ID
        let entity_cache = session.entity_cache().read();
        if let Some(entity) = entity_cache.get_entity_by_geyser_id(packet.runtime_entity_id) {
            let java_id = entity.entity_id();
            drop(entity_cache);

            // Send pick item from entity packet to Java server
            session.send_pick_item_from_entity(java_id, false);

            tracing::debug!(
                "Entity pick: runtime_id={} -> java_id={}",
                packet.runtime_entity_id,
                java_id
            );
        } else {
            tracing::warn!(
                "Entity pick for unknown entity {}",
                packet.runtime_entity_id
            );
        }
    }
}

impl BedrockEntityPickRequestTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockEntityPickRequestTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use geyserite_protocol_java::data::EntityType;
    use geyserite_protocol_java::packets::serverbound::ServerboundPickItemFromEntityPacket;

    use super::*;
    use crate::translator::protocol::bedrock::player_auth_input::tests::spawn;

    #[tokio::test]
    async fn only_creative_players_pick_an_entity_and_never_with_its_data() {
        let session = GeyserSession::shared_for_test().await;
        let cow = spawn(&session, 8, EntityType::Cow, (0.0, 0.0, 0.0));
        let pick = |runtime_entity_id| {
            let packet = ServerboundEntityPickRequestPacket { runtime_entity_id, hotbar_slot: 0 };
            BedrockEntityPickRequestTranslator.translate(&session, packet);
            std::mem::take(&mut *session.sent_java_packets.lock())
        };
        assert!(pick(cow.geyser_id()).is_empty());

        session.set_instabuild(true);
        assert!(pick(cow.geyser_id() + 1000).is_empty());
        let [(id, data)] = &pick(cow.geyser_id())[..] else { panic!("one packet") };
        assert_eq!(*id, ServerboundPickItemFromEntityPacket::PACKET_ID);
        let mut expected = bytes::BytesMut::new();
        ServerboundPickItemFromEntityPacket::new(8, false).encode(&mut expected);
        assert_eq!(*data, expected);
    }
}
