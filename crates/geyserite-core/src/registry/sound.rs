//! Sound registries - manages sound mappings between Java and Bedrock
//!
//! Ported from: org/geysermc/geyser/registry/Registries.java (sound-related)
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/Registries.java
//!
//! This module contains:
//! - Java to Bedrock sound mappings
//! - Sound event translations
//! - Level event sound mappings

use std::collections::HashMap;
use once_cell::sync::Lazy;
use serde::Deserialize;

use super::MappedRegistry;
use super::types::SoundMapping;

/// JSON structure for sound mapping entries
#[derive(Debug, Deserialize)]
struct SoundMappingJson {
    /// Bedrock playsound mapping
    playsound_mapping: Option<String>,
    /// Bedrock sound event mapping
    bedrock_mapping: Option<String>,
    /// Entity identifier
    identifier: Option<String>,
    /// Whether this is a level event
    #[serde(default)]
    level_event: bool,
    /// Extra data for the sound
    #[serde(default)]
    extra_data: i32,
    /// Pitch adjustment factor (defaults to 1.0)
    #[serde(default = "default_pitch")]
    pitch_adjust: f32,
}

fn default_pitch() -> f32 {
    1.0
}

/// Sound registries holder
///
/// Based on sound-related registries in Java's Registries class
pub struct SoundRegistries;

impl SoundRegistries {
    /// Java sound identifier to sound mapping
    ///
    /// Based on SOUNDS in Java
    /// Maps Java sound identifiers (e.g., "minecraft:entity.player.hurt")
    /// to their Bedrock equivalents
    pub fn sounds() -> &'static MappedRegistry<String, SoundMapping> {
        static REGISTRY: Lazy<MappedRegistry<String, SoundMapping>> =
            Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Bedrock sound string to Java sound identifier
    ///
    /// Reverse mapping for translating Bedrock sounds back to Java
    pub fn bedrock_to_java() -> &'static MappedRegistry<String, String> {
        static REGISTRY: Lazy<MappedRegistry<String, String>> = Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Load all sound registries
    ///
    /// This should be called during Geyser initialization.
    /// Data is loaded from the mappings JSON files.
    pub fn load() {
        let json = include_str!("../../../../resources/mappings/sounds.json");

        match serde_json::from_str::<HashMap<String, SoundMappingJson>>(json) {
            Ok(mappings) => {
                let registry = Self::sounds();
                let reverse_registry = Self::bedrock_to_java();
                let mut count = 0;

                for (java_sound, mapping_json) in mappings {
                    let sound_mapping = SoundMapping::new(
                        java_sound.clone(),
                        mapping_json.bedrock_mapping,
                        mapping_json.playsound_mapping.clone(),
                        mapping_json.extra_data,
                        mapping_json.identifier,
                        mapping_json.level_event,
                        mapping_json.pitch_adjust,
                    );

                    // Add reverse mapping if there's a playsound mapping
                    if let Some(ref playsound) = mapping_json.playsound_mapping {
                        if !playsound.is_empty() {
                            reverse_registry.register(playsound.clone(), java_sound.clone());
                        }
                    }

                    registry.register(java_sound, sound_mapping);
                    count += 1;
                }

                tracing::info!("Loaded {} sound mappings", count);
            }
            Err(e) => {
                tracing::error!("Failed to load sound mappings: {}", e);
            }
        }
    }
}
