//! Java cookie request translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/entity/player/JavaCookieRequestTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/entity/player/JavaCookieRequestTranslator.java
//!
//! Handles cookie (data storage) requests from the server.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Java cookie request packet
#[derive(Debug, Clone)]
pub struct ClientboundCookieRequestPacket {
    /// Cookie key (resource location)
    pub key: String,
}

/// Translator for Java cookie request packets
pub struct JavaCookieRequestTranslator;

impl PacketTranslator<ClientboundCookieRequestPacket> for JavaCookieRequestTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundCookieRequestPacket) {
        // Get the cookie value and send response
        let value = session.get_cookie(&packet.key);

        tracing::debug!(
            "Cookie request for key '{}', value: {:?}",
            packet.key,
            value.as_ref().map(|v| format!("{} bytes", v.len()))
        );

        // Send the cookie response back to the Java server
        session.send_cookie_response(packet.key, value);
    }
}

impl JavaCookieRequestTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaCookieRequestTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundCookieRequestPacket {
            key: "minecraft:test".to_string(),
        };
        assert_eq!(packet.key, "minecraft:test");
    }
}
