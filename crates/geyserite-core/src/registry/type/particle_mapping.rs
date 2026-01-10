//! Particle mapping for Java to Bedrock translation
//!
//! Ported from: org/geysermc/geyser/registry/type/ParticleMapping.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/type/ParticleMapping.java

use crate::translator::level::event::BedrockLevelEventType;

/// Maps Java particles to Bedrock level events or identifiers
#[derive(Debug, Clone)]
pub struct ParticleMapping {
    /// Bedrock level event type (if applicable)
    pub level_event_type: Option<BedrockLevelEventType>,
    /// Bedrock particle identifier (if not a level event)
    pub identifier: Option<String>,
}

impl ParticleMapping {
    /// Create a new particle mapping with a level event
    pub fn level_event(level_event_type: BedrockLevelEventType) -> Self {
        Self {
            level_event_type: Some(level_event_type),
            identifier: None,
        }
    }

    /// Create a new particle mapping with an identifier
    pub fn identifier(identifier: String) -> Self {
        Self {
            level_event_type: None,
            identifier: Some(identifier),
        }
    }

    /// Create a new particle mapping with both
    pub fn new(
        level_event_type: Option<BedrockLevelEventType>,
        identifier: Option<String>,
    ) -> Self {
        Self {
            level_event_type,
            identifier,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_level_event_mapping() {
        let mapping = ParticleMapping::level_event(BedrockLevelEventType::SoundClick);

        assert!(mapping.level_event_type.is_some());
        assert!(mapping.identifier.is_none());
    }

    #[test]
    fn test_identifier_mapping() {
        let mapping = ParticleMapping::identifier("minecraft:flame".to_string());

        assert!(mapping.level_event_type.is_none());
        assert_eq!(mapping.identifier, Some("minecraft:flame".to_string()));
    }

    #[test]
    fn test_combined_mapping() {
        let mapping = ParticleMapping::new(
            Some(BedrockLevelEventType::SoundFizz),
            Some("test".to_string()),
        );

        assert!(mapping.level_event_type.is_some());
        assert!(mapping.identifier.is_some());
    }
}
