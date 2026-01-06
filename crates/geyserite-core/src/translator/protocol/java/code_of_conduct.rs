//! Java code of conduct translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaCodeOfConductTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaCodeOfConductTranslator.java
//!
//! Handles code of conduct display from Java servers (1.21.5+).
//! Shows the server's rules/guidelines to players.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Java code of conduct packet
#[derive(Debug, Clone)]
pub struct ClientboundCodeOfConductPacket {
    /// The code of conduct text
    pub code_of_conduct: String,
}

/// Translator for Java code of conduct packets
pub struct JavaCodeOfConductTranslator;

impl PacketTranslator<ClientboundCodeOfConductPacket> for JavaCodeOfConductTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundCodeOfConductPacket) {
        // Check if already accepted
        if session.has_accepted_code_of_conduct() {
            return;
        }

        // TODO: Check if previously accepted this specific code of conduct
        // TODO: Show form to player asking them to accept

        // For now, auto-accept
        tracing::info!(
            "Server code of conduct received ({} chars), auto-accepting",
            packet.code_of_conduct.len()
        );
        session.accept_code_of_conduct();
    }
}

impl JavaCodeOfConductTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaCodeOfConductTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundCodeOfConductPacket {
            code_of_conduct: "Be nice to others!".to_string(),
        };
        assert!(!packet.code_of_conduct.is_empty());
    }
}
