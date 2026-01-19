//! Entity utility functions
//!
//! Ported from: org/geysermc/geyser/util/EntityUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/EntityUtils.java

use geyserite_protocol_java::data::Effect;
use geyserite_protocol_java::packets::GameMode;
use bedrock_protocol_rs::packet::GameType;
use uuid::Uuid;

/// Constant array of the two hands that a player can interact with an entity
pub const HANDS: [Hand; 2] = [Hand::MainHand, Hand::OffHand];

/// Hand enum for player interactions
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hand {
    MainHand,
    OffHand,
}

/// Interaction result for entity interactions
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractionResult {
    /// Interaction was successful
    Success,
    /// Interaction was consumed (but may not have succeeded)
    Consume,
    /// Interaction should pass to the next handler
    Pass,
    /// Interaction failed
    Fail,
}

impl InteractionResult {
    /// Returns true if this result indicates success
    pub fn consumes_action(&self) -> bool {
        matches!(self, Self::Success | Self::Consume)
    }
}

/// Utility functions for entity operations
pub struct EntityUtils;

impl EntityUtils {
    /// Returns a new String array of all known effect identifiers
    pub fn get_all_effect_identifiers() -> Vec<String> {
        Effect::values()
            .iter()
            .map(|effect| format!("minecraft:{}", effect.name().to_lowercase()))
            .collect()
    }

    /// Convert Java GameMode to Bedrock GameType
    ///
    /// Needed to account for ordinal differences (spectator is 3 in Java, 6 in Bedrock)
    pub fn to_bedrock_gamemode(gamemode: GameMode) -> GameType {
        match gamemode {
            GameMode::Creative => GameType::Creative,
            GameMode::Adventure => GameType::Adventure,
            // Must use survival_viewer due to limitations on Bedrock's spectator gamemode
            GameMode::Spectator => GameType::SurvivalViewer,
            _ => GameType::Survival,
        }
    }

    /// Convert int array to UUID (from ViaVersion)
    ///
    /// Converts a 4-element int array to a UUID as done by Minecraft protocol
    pub fn uuid_from_int_array(uuid: &[i32]) -> Option<Uuid> {
        if uuid.len() == 4 {
            let most_sig = ((uuid[0] as i64) << 32) | ((uuid[1] as i64) & 0xFFFF_FFFF);
            let least_sig = ((uuid[2] as i64) << 32) | ((uuid[3] as i64) & 0xFFFF_FFFF);
            Some(Uuid::from_u64_pair(most_sig as u64, least_sig as u64))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_all_effect_identifiers() {
        let identifiers = EntityUtils::get_all_effect_identifiers();
        assert!(!identifiers.is_empty());
        // Check that all identifiers start with "minecraft:"
        for id in &identifiers {
            assert!(id.starts_with("minecraft:"));
        }
    }

    #[test]
    fn test_to_bedrock_gamemode() {
        assert_eq!(EntityUtils::to_bedrock_gamemode(GameMode::Survival), GameType::Survival);
        assert_eq!(EntityUtils::to_bedrock_gamemode(GameMode::Creative), GameType::Creative);
        assert_eq!(EntityUtils::to_bedrock_gamemode(GameMode::Adventure), GameType::Adventure);
        assert_eq!(EntityUtils::to_bedrock_gamemode(GameMode::Spectator), GameType::SurvivalViewer);
    }

    #[test]
    fn test_uuid_from_int_array() {
        // Test with valid array
        let uuid_arr = [0x12345678_i32, 0x9ABCDEF0_u32 as i32, 0x11223344, 0x55667788];
        let uuid = EntityUtils::uuid_from_int_array(&uuid_arr);
        assert!(uuid.is_some());

        // Test with invalid array
        let invalid = [1, 2, 3];
        assert!(EntityUtils::uuid_from_int_array(&invalid).is_none());
    }

    #[test]
    fn test_interaction_result() {
        assert!(InteractionResult::Success.consumes_action());
        assert!(InteractionResult::Consume.consumes_action());
        assert!(!InteractionResult::Pass.consumes_action());
        assert!(!InteractionResult::Fail.consumes_action());
    }
}
