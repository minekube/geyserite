//! Java custom query translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaCustomQueryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaCustomQueryTranslator.java
//!
//! Handles custom query packets during the login phase.
//! A vanilla client doesn't know any plugin messages in the login state.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Java custom query packet (login phase)
#[derive(Debug, Clone)]
pub struct ClientboundCustomQueryPacket {
    /// Message ID for the query
    pub message_id: i32,
    /// Channel identifier
    pub channel: String,
    /// Query data
    pub data: Vec<u8>,
}

/// Translator for Java custom query packets
pub struct JavaCustomQueryTranslator;

impl PacketTranslator<ClientboundCustomQueryPacket> for JavaCustomQueryTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundCustomQueryPacket) {
        // A vanilla client doesn't know any PluginMessage in the Login state,
        // so we respond with null (no answer).
        // Note: Fabric Networking API v1 requires this response to proceed with login.

        tracing::debug!(
            "Received custom query {} on channel '{}', responding with null",
            packet.message_id,
            packet.channel
        );

        // Respond with null (we don't understand any login-phase plugin messages)
        session.send_custom_query_answer(packet.message_id, None);
    }
}

impl JavaCustomQueryTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaCustomQueryTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundCustomQueryPacket {
            message_id: 1,
            channel: "fabric:registry/sync".to_string(),
            data: vec![],
        };
        assert_eq!(packet.message_id, 1);
    }
}
