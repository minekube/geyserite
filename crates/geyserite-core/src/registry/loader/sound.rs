//! Sound registry loader
//!
//! Ported from: org/geysermc/geyser/registry/loader/SoundRegistryLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/loader/SoundRegistryLoader.java

use std::collections::HashMap;
use std::io::Read;
use serde::Deserialize;

use crate::registry::types::SoundMapping;

/// Sound mapping JSON structure
#[derive(Debug, Clone, Deserialize)]
struct SoundMappingJson {
    /// Bedrock mapping for the sound
    bedrock_mapping: Option<String>,
    /// Playsound mapping
    playsound_mapping: Option<String>,
    /// Extra data
    extra_data: Option<i32>,
    /// Identifier override
    identifier: Option<String>,
    /// Whether this is a level event
    level_event: Option<bool>,
    /// Pitch adjustment
    pitch_adjust: Option<f32>,
}

/// Sound loading error
#[derive(Debug)]
pub enum SoundLoadError {
    /// JSON parse error
    Parse(String),
    /// IO error
    Io(std::io::Error),
}

impl std::fmt::Display for SoundLoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SoundLoadError::Parse(msg) => write!(f, "Parse error: {}", msg),
            SoundLoadError::Io(e) => write!(f, "IO error: {}", e),
        }
    }
}

impl std::error::Error for SoundLoadError {}

impl From<std::io::Error> for SoundLoadError {
    fn from(e: std::io::Error) -> Self {
        SoundLoadError::Io(e)
    }
}

impl From<serde_json::Error> for SoundLoadError {
    fn from(e: serde_json::Error) -> Self {
        SoundLoadError::Parse(e.to_string())
    }
}

/// Load sound mappings from a reader
///
/// Ported from: org/geysermc/geyser/registry/loader/SoundRegistryLoader.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/loader/SoundRegistryLoader.java
pub fn load_sounds<R: Read>(reader: R) -> Result<HashMap<String, SoundMapping>, SoundLoadError> {
    let json: HashMap<String, SoundMappingJson> = serde_json::from_reader(reader)?;

    let mut mappings = HashMap::new();
    for (java_sound, mapping) in json {
        let sound_mapping = SoundMapping {
            java: java_sound.clone(),
            bedrock: mapping.bedrock_mapping,
            playsound: mapping.playsound_mapping,
            extra_data: mapping.extra_data.unwrap_or(-1),
            identifier: mapping.identifier.unwrap_or_else(|| ":".to_string()),
            level_event: mapping.level_event.unwrap_or(false),
            pitch_adjust: mapping.pitch_adjust.unwrap_or(1.0),
        };
        mappings.insert(java_sound, sound_mapping);
    }

    Ok(mappings)
}

/// Load default sound mappings from embedded resource
pub fn load_default_sounds() -> HashMap<String, SoundMapping> {
    // In a real implementation, this would load from an embedded resource
    // For now, return an empty map
    HashMap::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_load_sounds() {
        let json = r#"{
            "minecraft:entity.pig.ambient": {
                "bedrock_mapping": "mob.pig.say",
                "playsound_mapping": "mob.pig.say",
                "extra_data": 1,
                "level_event": false,
                "pitch_adjust": 1.0
            }
        }"#;

        let result = load_sounds(json.as_bytes()).unwrap();
        assert_eq!(result.len(), 1);

        let mapping = result.get("minecraft:entity.pig.ambient").unwrap();
        assert_eq!(mapping.bedrock.as_deref(), Some("mob.pig.say"));
        assert_eq!(mapping.extra_data, 1);
        assert!(!mapping.level_event);
    }

    #[test]
    fn test_defaults() {
        let json = r#"{
            "minecraft:test.sound": {}
        }"#;

        let result = load_sounds(json.as_bytes()).unwrap();
        let mapping = result.get("minecraft:test.sound").unwrap();

        assert_eq!(mapping.extra_data, -1);
        assert!(!mapping.level_event);
        assert_eq!(mapping.pitch_adjust, 1.0);
    }
}
