//! Bedrock set difficulty translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/entity/player/BedrockSetDifficultyTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/entity/player/BedrockSetDifficultyTranslator.java
//!
//! Handles difficulty changes from Bedrock clients (operators only).
//! The player must have operator permission level >= 2 to change the difficulty.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use bedrockrs_proto::v786::packets::SetDifficultyPacket;

/// Translator for Bedrock set difficulty packets
pub struct BedrockSetDifficultyTranslator;

impl PacketTranslator<SetDifficultyPacket> for BedrockSetDifficultyTranslator {
    fn translate(&self, session: &GeyserSession, packet: SetDifficultyPacket) {
        // Check if player has operator permission level >= 2
        // Required to change server difficulty
        if session.op_permission_level() < 2 {
            tracing::debug!(
                "Player tried to change difficulty but has insufficient permissions (op level: {})",
                session.op_permission_level()
            );
            return;
        }

        // Get current difficulty from world cache
        let current_difficulty = session.world_cache().difficulty() as i32;
        let new_difficulty = packet.difficulty as i32;

        // Only send if difficulty is different
        if current_difficulty != new_difficulty {
            // Send difficulty change command to Java server
            // Using command instead of packet because it works with all server types
            let difficulty_name = match new_difficulty {
                0 => "peaceful",
                1 => "easy",
                2 => "normal",
                3 => "hard",
                _ => "normal",
            };

            session.send_command(&format!("difficulty {}", difficulty_name));
            tracing::debug!("Sent difficulty change command: {}", difficulty_name);
        } else {
            tracing::trace!(
                "Difficulty unchanged (current: {}, requested: {})",
                current_difficulty,
                new_difficulty
            );
        }
    }
}

impl BedrockSetDifficultyTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockSetDifficultyTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_set_difficulty_translator_exists() {
        let _translator = BedrockSetDifficultyTranslator::new();
    }
}
