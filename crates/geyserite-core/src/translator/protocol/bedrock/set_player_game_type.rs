//! Bedrock set player game type translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/entity/player/BedrockSetPlayerGameTypeTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/entity/player/BedrockSetPlayerGameTypeTranslator.java
//!
//! Handles game mode changes from Bedrock clients (operators only).
//! In vanilla Bedrock, if you have operator status, this sets the player's gamemode
//! without confirmation from the server. We revert to current game mode and forward
//! the request to Java server.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use bedrock_protocol_rs::packet::SetPlayerGameTypePacket;

/// Translator for Bedrock set player game type packets
pub struct BedrockSetPlayerGameTypeTranslator;

impl PacketTranslator<SetPlayerGameTypePacket> for BedrockSetPlayerGameTypeTranslator {
    fn translate(&self, session: &GeyserSession, packet: SetPlayerGameTypePacket) {
        use geyserite_protocol_java::packets::serverbound::GameMode;

        // First, revert to current game mode - gamemode sending will be done server-authoritative
        // Send SetPlayerGameTypePacket back to client with the current game mode
        // game_mode() returns u32: 0=Survival, 1=Creative, 2=Adventure, 3=Spectator
        let current_game_mode = session.game_mode() as i32;

        let revert_packet = SetPlayerGameTypePacket::new(current_game_mode);
        session.send_packet(&revert_packet);

        // Only proceed if player has op permission level >= 2
        let op_level = session.op_permission_level();
        if op_level < 2 {
            tracing::debug!(
                "Game mode change denied - op level {} < 2",
                op_level
            );
            return;
        }

        // Check if this is actually a change
        let requested_game_type = packet.game_type;
        if requested_game_type == current_game_mode {
            tracing::trace!("Game mode unchanged");
            return;
        }

        // Map Bedrock game type to Java game mode
        // Bedrock has more game types than Java:
        // 0 = Survival, 1 = Creative, 2 = Adventure
        // 3 = Survival Spectator (Education), 4 = Creative Spectator (Education)
        // 5 = Default (use server default), 6 = Spectator
        let java_mode = match requested_game_type {
            1 => GameMode::Creative,
            2 => GameMode::Adventure,
            6 => GameMode::Spectator,
            5 => {
                // Default game mode - Java Geyser queries WorldManager:
                // session.getGeyser().getWorldManager().getDefaultGameMode(session)
                // Falls back to Survival when WorldManager not available
                GameMode::Survival
            }
            _ => GameMode::Survival, // 0 and any other value defaults to survival
        };

        tracing::debug!(
            "Sending game mode change request: {:?} (bedrock type {})",
            java_mode,
            requested_game_type
        );

        // Send the change request to Java server
        session.send_change_game_mode(java_mode);
    }
}

impl BedrockSetPlayerGameTypeTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockSetPlayerGameTypeTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_set_player_game_type_translator_exists() {
        let _translator = BedrockSetPlayerGameTypeTranslator::new();
    }
}
