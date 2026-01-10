//! Sound mapping for Java to Bedrock translation
//!
//! Ported from: org/geysermc/geyser/registry/type/SoundMapping.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/type/SoundMapping.java

/// Maps Java sound events to Bedrock sound identifiers
#[derive(Debug, Clone)]
pub struct SoundMapping {
    /// Java sound identifier
    pub java: String,
    /// Bedrock sound identifier (None if empty)
    pub bedrock: Option<String>,
    /// Playsound command identifier (None if empty)
    pub playsound: Option<String>,
    /// Extra data for the sound event
    pub extra_data: i32,
    /// Sound identifier (defaults to ":" if empty)
    pub identifier: String,
    /// Whether this is a level event
    pub level_event: bool,
    /// Pitch adjustment
    pub pitch_adjust: f32,
}

impl SoundMapping {
    /// Create a new sound mapping with normalization
    ///
    /// Empty or null strings are normalized:
    /// - bedrock: empty -> None
    /// - playsound: empty -> None
    /// - identifier: empty -> ":"
    pub fn new(
        java: String,
        bedrock: Option<String>,
        playsound: Option<String>,
        extra_data: i32,
        identifier: Option<String>,
        level_event: bool,
        pitch_adjust: f32,
    ) -> Self {
        Self {
            java,
            bedrock: bedrock.filter(|s| !s.is_empty()),
            playsound: playsound.filter(|s| !s.is_empty()),
            extra_data,
            identifier: identifier
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| ":".to_string()),
            level_event,
            pitch_adjust,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sound_mapping_with_values() {
        let mapping = SoundMapping::new(
            "minecraft:block.stone.break".to_string(),
            Some("dig.stone".to_string()),
            Some("break.stone".to_string()),
            5,
            Some("stone".to_string()),
            false,
            1.0,
        );

        assert_eq!(mapping.java, "minecraft:block.stone.break");
        assert_eq!(mapping.bedrock, Some("dig.stone".to_string()));
        assert_eq!(mapping.playsound, Some("break.stone".to_string()));
        assert_eq!(mapping.extra_data, 5);
        assert_eq!(mapping.identifier, "stone");
        assert!(!mapping.level_event);
        assert_eq!(mapping.pitch_adjust, 1.0);
    }

    #[test]
    fn test_sound_mapping_empty_strings() {
        let mapping = SoundMapping::new(
            "minecraft:test".to_string(),
            Some("".to_string()),
            Some("".to_string()),
            0,
            Some("".to_string()),
            true,
            1.5,
        );

        assert_eq!(mapping.java, "minecraft:test");
        assert_eq!(mapping.bedrock, None);
        assert_eq!(mapping.playsound, None);
        assert_eq!(mapping.identifier, ":");
        assert!(mapping.level_event);
    }

    #[test]
    fn test_sound_mapping_none_values() {
        let mapping = SoundMapping::new(
            "minecraft:test".to_string(),
            None,
            None,
            0,
            None,
            false,
            1.0,
        );

        assert_eq!(mapping.bedrock, None);
        assert_eq!(mapping.playsound, None);
        assert_eq!(mapping.identifier, ":");
    }
}
