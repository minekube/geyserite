//! Camera preset definitions for Bedrock protocol
//!
//! Ported from: org/geysermc/geyser/impl/camera/CameraDefinitions.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/impl/camera/CameraDefinitions.java

use super::CameraPerspective;
use std::sync::LazyLock;

/// Camera audio listener type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraAudioListener {
    /// Audio comes from player position
    Player,
    /// Audio comes from camera position
    Camera,
}

/// Camera preset definition
#[derive(Debug, Clone)]
pub struct CameraPreset {
    /// Unique identifier
    pub identifier: String,
    /// Parent preset identifier (if any)
    pub parent_preset: Option<String>,
    /// Audio listener type
    pub listener: Option<CameraAudioListener>,
    /// Whether to play effects
    pub play_effect: Option<bool>,
}

impl CameraPreset {
    /// Create a simple preset with just an identifier
    pub fn simple(identifier: &str) -> Self {
        Self {
            identifier: identifier.to_string(),
            parent_preset: None,
            listener: None,
            play_effect: None,
        }
    }

    /// Create a preset with parent and options
    pub fn with_parent(
        identifier: &str,
        parent: &str,
        listener: CameraAudioListener,
        play_effect: bool,
    ) -> Self {
        Self {
            identifier: identifier.to_string(),
            parent_preset: Some(parent.to_string()),
            listener: Some(listener),
            play_effect: Some(play_effect),
        }
    }
}

/// Camera definition with runtime ID
#[derive(Debug, Clone)]
pub struct CameraDefinition {
    /// String identifier
    pub identifier: String,
    /// Runtime ID for protocol
    pub runtime_id: i32,
}

impl CameraDefinition {
    /// Create a new camera definition
    pub fn new(identifier: &str, runtime_id: i32) -> Self {
        Self {
            identifier: identifier.to_string(),
            runtime_id,
        }
    }
}

/// All camera presets
pub static CAMERA_PRESETS: LazyLock<Vec<CameraPreset>> = LazyLock::new(|| {
    vec![
        CameraPreset::simple(CameraPerspective::FirstPerson.id()),
        CameraPreset::simple(CameraPerspective::Free.id()),
        CameraPreset::simple(CameraPerspective::ThirdPerson.id()),
        CameraPreset::simple(CameraPerspective::ThirdPersonFront.id()),
        CameraPreset::with_parent(
            "geyser:free_audio",
            CameraPerspective::Free.id(),
            CameraAudioListener::Player,
            false,
        ),
        CameraPreset::with_parent(
            "geyser:free_effects",
            CameraPerspective::Free.id(),
            CameraAudioListener::Camera,
            true,
        ),
        CameraPreset::with_parent(
            "geyser:free_audio_effects",
            CameraPerspective::Free.id(),
            CameraAudioListener::Player,
            true,
        ),
    ]
});

/// Camera definitions registry
pub static CAMERA_DEFINITIONS: LazyLock<Vec<CameraDefinition>> = LazyLock::new(|| {
    CAMERA_PRESETS
        .iter()
        .enumerate()
        .map(|(i, preset)| CameraDefinition::new(&preset.identifier, i as i32))
        .collect()
});

/// Get camera definition by runtime ID
pub fn get_by_id(id: i32) -> Option<&'static CameraDefinition> {
    CAMERA_DEFINITIONS.get(id as usize)
}

/// Get camera definition by audio and effects functionality
pub fn get_by_functionality(audio: bool, effects: bool) -> &'static CameraDefinition {
    let id = if !audio && !effects {
        1 // FREE
    } else if audio {
        if effects {
            6 // FREE_AUDIO_EFFECTS
        } else {
            4 // FREE_AUDIO
        }
    } else {
        5 // FREE_EFFECTS
    };
    get_by_id(id).unwrap_or_else(|| get_by_id(1).unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_camera_presets() {
        assert_eq!(CAMERA_PRESETS.len(), 7);
        assert_eq!(CAMERA_PRESETS[0].identifier, "minecraft:first_person");
        assert_eq!(CAMERA_PRESETS[1].identifier, "minecraft:free");
    }

    #[test]
    fn test_camera_definitions() {
        assert_eq!(CAMERA_DEFINITIONS.len(), 7);
        assert_eq!(CAMERA_DEFINITIONS[0].runtime_id, 0);
        assert_eq!(CAMERA_DEFINITIONS[6].runtime_id, 6);
    }

    #[test]
    fn test_get_by_id() {
        let def = get_by_id(0).unwrap();
        assert_eq!(def.identifier, "minecraft:first_person");
    }

    #[test]
    fn test_get_by_functionality() {
        // No audio, no effects = FREE
        let def = get_by_functionality(false, false);
        assert_eq!(def.runtime_id, 1);

        // Audio + effects = FREE_AUDIO_EFFECTS
        let def = get_by_functionality(true, true);
        assert_eq!(def.runtime_id, 6);
    }
}
