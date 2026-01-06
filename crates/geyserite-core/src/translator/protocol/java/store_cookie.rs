//! Java store cookie translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaStoreCookieTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaStoreCookieTranslator.java
//!
//! Handles storing cookies (data) from the server.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Java store cookie packet
#[derive(Debug, Clone)]
pub struct ClientboundStoreCookiePacket {
    /// Cookie key (resource location)
    pub key: String,
    /// Cookie payload data
    pub payload: Vec<u8>,
}

/// Translator for Java store cookie packets
pub struct JavaStoreCookieTranslator;

impl PacketTranslator<ClientboundStoreCookiePacket> for JavaStoreCookieTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundStoreCookiePacket) {
        // Store the cookie for later retrieval
        session.set_cookie(packet.key.clone(), packet.payload.clone());

        tracing::debug!(
            "Stored cookie '{}' with {} bytes",
            packet.key,
            packet.payload.len()
        );
    }
}

impl JavaStoreCookieTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaStoreCookieTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundStoreCookiePacket {
            key: "minecraft:test".to_string(),
            payload: vec![1, 2, 3, 4],
        };
        assert_eq!(packet.payload.len(), 4);
    }
}
