//! Bedrock set default game type translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/entity/player/BedrockSetDefaultGameTypeTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/entity/player/BedrockSetDefaultGameTypeTranslator.java
//!
//! Handles default game type changes from Bedrock clients (operators only).
//! Sets the default game mode for the server via the Bedrock client's "world" menu.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use bedrock_protocol_rs::packet::{SetDefaultGameTypePacket, SetPlayerGameTypePacket};

/// Translator for Bedrock set default game type packets
pub struct BedrockSetDefaultGameTypeTranslator;

impl PacketTranslator<SetDefaultGameTypePacket> for BedrockSetDefaultGameTypeTranslator {
    fn translate(&self, session: &GeyserSession, packet: SetDefaultGameTypePacket) {
        // Check if player has operator permission level >= 2
        // Required to change server default game mode
        if session.op_permission_level() >= 2 {
            // Map Bedrock game type to Java game mode and send command
            // game_type: 0=Survival, 1=Creative, 2=Adventure, 6=Spectator
            let mode_name = match packet.game_type {
                0 => "survival",
                1 => "creative",
                2 => "adventure",
                6 => "spectator",
                _ => "survival", // Default to survival for unknown types
            };

            // Send defaultgamemode command to Java server
            session.send_command(&format!("defaultgamemode {}", mode_name));
            tracing::debug!("Sent default game mode change command: {}", mode_name);
        } else {
            tracing::debug!(
                "Player tried to change default game type but has insufficient permissions (op level: {})",
                session.op_permission_level()
            );
        }

        // Stop the client from updating their own Gamemode without telling the server
        // Can occur when client Gamemode is set to "default", and default game mode is changed.
        let current_game_mode = session.game_mode() as i32;

        let revert_packet = SetPlayerGameTypePacket::new(current_game_mode);
        session.send_packet(&revert_packet);
    }
}

impl BedrockSetDefaultGameTypeTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockSetDefaultGameTypeTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_set_default_game_type_translator_exists() {
        let _translator = BedrockSetDefaultGameTypeTranslator::new();
    }

    #[test]
    fn test_set_default_game_type_packet() {
        // game_type: 0=Survival, 1=Creative, 2=Adventure, 6=Spectator
        let packet = SetDefaultGameTypePacket::new(1); // Creative
        assert_eq!(packet.game_type, 1);
    }
}
