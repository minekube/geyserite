//! Bedrock set default game type translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/entity/player/BedrockSetDefaultGameTypeTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/entity/player/BedrockSetDefaultGameTypeTranslator.java
//!
//! Handles default game type changes from Bedrock clients (operators only).
//! Sets the default game mode for the server via the Bedrock client's "world" menu.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use bedrockrs_proto::v786::enums::GameType;
use bedrockrs_proto::v786::packets::SetDefaultGameTypePacket;
use bedrockrs_proto::v786::packets::SetPlayerGameTypePacket;
use bedrockrs_proto::v786::GamePackets;

/// Translator for Bedrock set default game type packets
pub struct BedrockSetDefaultGameTypeTranslator;

impl PacketTranslator<SetDefaultGameTypePacket> for BedrockSetDefaultGameTypeTranslator {
    fn translate(&self, session: &GeyserSession, packet: SetDefaultGameTypePacket) {
        // Check if player has operator permission level >= 2
        // Required to change server default game mode
        if session.op_permission_level() >= 2 {
            // Map Bedrock game type to Java game mode and send command
            let mode_name = match packet.default_game_type {
                GameType::Survival => "survival",
                GameType::Creative => "creative",
                GameType::Adventure => "adventure",
                GameType::Spectator => "spectator",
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
        let current_game_mode = session.game_mode();
        let bedrock_game_type = match current_game_mode {
            0 => GameType::Survival,
            1 => GameType::Creative,
            2 => GameType::Adventure,
            3 => GameType::Spectator,
            _ => GameType::Survival,
        };

        let revert_packet = SetPlayerGameTypePacket {
            player_game_type: bedrock_game_type,
        };
        session.queue_upstream_packet(GamePackets::SetPlayerGameType(revert_packet));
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
        let packet = SetDefaultGameTypePacket {
            default_game_type: GameType::Creative,
        };
        assert!(matches!(packet.default_game_type, GameType::Creative));
    }
}
