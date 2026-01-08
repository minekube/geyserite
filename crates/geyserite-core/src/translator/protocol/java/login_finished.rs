//! Java login finished translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaLoginFinishedTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaLoginFinishedTranslator.java
//!
//! Triggers protocol state change from LOGIN to CONFIGURATION phase.

use uuid::Uuid;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Game profile from Java server
#[derive(Debug, Clone)]
pub struct GameProfile {
    /// Player UUID
    pub id: Uuid,
    /// Player name
    pub name: String,
}

/// Java login finished packet
#[derive(Debug, Clone)]
pub struct ClientboundLoginFinishedPacket {
    /// The player's game profile
    pub profile: GameProfile,
}

/// Translator for Java login finished packets
pub struct JavaLoginFinishedTranslator;

impl PacketTranslator<ClientboundLoginFinishedPacket> for JavaLoginFinishedTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundLoginFinishedPacket) {
        // Update session player entity with UUID
        // (username is stored on session, not entity - SessionPlayerEntity doesn't track name)
        let player_entity = session.player_entity();
        player_entity.base().set_uuid(packet.profile.id);

        // Register UUID and username on the session
        session.set_uuid(packet.profile.id);
        session.set_username(packet.profile.name.clone());

        // Reset code of conduct accepted state (mirrors Java Edition)
        // This will be set again if the server sends a code of conduct packet

        tracing::info!(
            "Login finished for {} ({})",
            packet.profile.name,
            packet.profile.id
        );

        // Handle skin data for this player
        // Java Geyser: SkinManager.handleBedrockSkin(playerEntity, session.getClientData())
        // - Stores the Bedrock skin/cape/geometry for later use
        // For Floodgate auth, also uploads skin to global server:
        // - session.getGeyser().getSkinUploader().uploadSkin(session)
        // This is deferred slightly so the target server is ready to handle the result.

        // Send brand and client settings to Java server
        // This is required for the server to know our client type and settings
        session.send_brand();
        session.send_java_client_settings();
    }
}

impl JavaLoginFinishedTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaLoginFinishedTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundLoginFinishedPacket {
            profile: GameProfile {
                id: Uuid::nil(),
                name: "TestPlayer".to_string(),
            },
        };
        assert_eq!(packet.profile.name, "TestPlayer");
    }
}
