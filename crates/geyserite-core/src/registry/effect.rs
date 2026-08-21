//! Effect registries - manages level event/sound effect mappings between Java and Bedrock
//!
//! Ported from:
//! - org/geysermc/geyser/registry/Registries.java (SOUND_LEVEL_EVENTS)
//! - org/geysermc/geyser/registry/loader/SoundEventsRegistryLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/Registries.java
//!
//! This module contains:
//! - Java level event to Bedrock sound/level event mappings
//! - Support for soundLevel, soundEvent, playSound, and record types

use std::collections::HashMap;
use once_cell::sync::Lazy;
use serde::Deserialize;

use super::MappedRegistry;

/// Level event translator types
#[derive(Debug, Clone)]
pub enum LevelEventTranslator {
    /// Sound level event - uses a Bedrock LevelEvent
    SoundLevel {
        /// Bedrock level event type name (e.g., "SOUND_CLICK")
        level_event_type: String,
        /// Optional extra data
        data: i32,
    },
    /// Sound event - uses a Bedrock SoundEvent
    SoundEvent {
        /// Bedrock sound event name (e.g., "CRAFTER_CRAFT")
        sound_event: String,
        /// Entity identifier for the sound
        identifier: String,
        /// Extra data (-1 if not used)
        extra_data: i32,
    },
    /// Play sound - plays a specific sound with parameters
    PlaySound {
        /// Sound name to play
        name: String,
        /// Volume multiplier
        volume: f32,
        /// Whether to subtract random from pitch
        pitch_sub: bool,
        /// Pitch multiplier
        pitch_mul: f32,
        /// Pitch addend
        pitch_add: f32,
        /// Whether position is relative to player
        relative: bool,
    },
    /// Record/jukebox sound
    Record,
}

/// JSON structure for effect mapping entries
#[derive(Debug, Deserialize)]
struct EffectMappingJson {
    /// Effect type: "soundLevel", "soundEvent", "playSound", "record"
    #[serde(rename = "type")]
    effect_type: String,
    /// Name of the sound/event
    name: Option<String>,
    /// Extra data value
    data: Option<i32>,
    /// Entity identifier
    identifier: Option<String>,
    /// Extra data for sound events
    #[serde(rename = "extraData")]
    extra_data: Option<i32>,
    /// Volume for playSound
    volume: Option<f32>,
    /// Pitch subtraction flag
    pitch_sub: Option<bool>,
    /// Pitch multiplier
    pitch_mul: Option<f32>,
    /// Pitch addend
    pitch_add: Option<f32>,
    /// Relative position flag
    relative: Option<bool>,
}

/// Effect registries holder
///
/// Based on SOUND_LEVEL_EVENTS registry in Java's Registries class
pub struct EffectRegistries;

impl EffectRegistries {
    /// Java level event to level event translator
    ///
    /// Maps Java level events (e.g., "SOUND_DISPENSER_DISPENSE") to their Bedrock equivalents
    pub fn sound_level_events() -> &'static MappedRegistry<String, LevelEventTranslator> {
        static REGISTRY: Lazy<MappedRegistry<String, LevelEventTranslator>> =
            Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Load all effect registries
    ///
    /// This should be called during Geyser initialization.
    /// Data is loaded from the mappings JSON files.
    pub fn load() {
        let json = include_str!("../../../../resources/mappings/effects.json");

        match serde_json::from_str::<HashMap<String, EffectMappingJson>>(json) {
            Ok(mappings) => {
                let registry = Self::sound_level_events();
                let mut count = 0;
                let mut skipped = 0;

                for (java_effect, mapping_json) in mappings {
                    let translator = match mapping_json.effect_type.as_str() {
                        "soundLevel" => {
                            if let Some(name) = mapping_json.name {
                                if name.is_empty() {
                                    tracing::debug!("Skipping effect {} - empty name", java_effect);
                                    skipped += 1;
                                    continue;
                                }
                                Some(LevelEventTranslator::SoundLevel {
                                    level_event_type: name,
                                    data: mapping_json.data.unwrap_or(0),
                                })
                            } else {
                                None
                            }
                        }
                        "soundEvent" => {
                            if let Some(name) = mapping_json.name {
                                Some(LevelEventTranslator::SoundEvent {
                                    sound_event: name,
                                    identifier: mapping_json.identifier.unwrap_or_default(),
                                    extra_data: mapping_json.extra_data.unwrap_or(-1),
                                })
                            } else {
                                None
                            }
                        }
                        "playSound" => {
                            if let Some(name) = mapping_json.name {
                                Some(LevelEventTranslator::PlaySound {
                                    name,
                                    volume: mapping_json.volume.unwrap_or(1.0),
                                    pitch_sub: mapping_json.pitch_sub.unwrap_or(false),
                                    pitch_mul: mapping_json.pitch_mul.unwrap_or(1.0),
                                    pitch_add: mapping_json.pitch_add.unwrap_or(0.0),
                                    relative: mapping_json.relative.unwrap_or(true),
                                })
                            } else {
                                None
                            }
                        }
                        "record" => Some(LevelEventTranslator::Record),
                        "" => {
                            // Empty type means no mapping
                            tracing::debug!("Skipping effect {} - empty type", java_effect);
                            skipped += 1;
                            continue;
                        }
                        other => {
                            tracing::warn!("Unknown effect type '{}' for {}", other, java_effect);
                            skipped += 1;
                            continue;
                        }
                    };

                    if let Some(translator) = translator {
                        registry.register(java_effect, translator);
                        count += 1;
                    } else {
                        tracing::debug!("Skipping effect {} - no translator", java_effect);
                        skipped += 1;
                    }
                }

                tracing::info!("Loaded {} effect mappings ({} skipped)", count, skipped);
            }
            Err(e) => {
                tracing::error!("Failed to load effect mappings: {}", e);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Once;

    static INIT: Once = Once::new();

    /// Loads the real effects.json into the real `EffectRegistries::sound_level_events()`
    /// registry exactly once per test binary (the registry is a process-wide `Lazy` static).
    fn ensure_loaded() {
        INIT.call_once(EffectRegistries::load);
    }

    #[test]
    fn test_load_effects() {
        ensure_loaded();
        let effects = EffectRegistries::sound_level_events();

        // Check a soundLevel type
        match effects.get(&"SOUND_DISPENSER_DISPENSE".to_string()) {
            Some(LevelEventTranslator::SoundLevel { level_event_type, data }) => {
                assert_eq!(level_event_type, "SOUND_CLICK");
                assert_eq!(data, 1000);
            }
            other => panic!("SOUND_DISPENSER_DISPENSE should be SoundLevel, got {other:?}"),
        }

        // Check a soundEvent type with no identifier
        match effects.get(&"SOUND_CRAFTER_CRAFT".to_string()) {
            Some(LevelEventTranslator::SoundEvent { sound_event, identifier, .. }) => {
                assert_eq!(sound_event, "CRAFTER_CRAFT");
                assert!(identifier.is_empty());
            }
            other => panic!("SOUND_CRAFTER_CRAFT should be SoundEvent, got {other:?}"),
        }

        // Check a soundEvent type with an identifier
        match effects.get(&"SOUND_WITHER_BOSS_SPAWN".to_string()) {
            Some(LevelEventTranslator::SoundEvent { sound_event, identifier, .. }) => {
                assert_eq!(sound_event, "SPAWN");
                assert_eq!(identifier, "minecraft:wither");
            }
            other => panic!("SOUND_WITHER_BOSS_SPAWN should be SoundEvent, got {other:?}"),
        }

        // Check a playSound type
        match effects.get(&"ANIMATION_DRAGON_SUMMON_ROAR".to_string()) {
            Some(LevelEventTranslator::PlaySound {
                name,
                volume,
                pitch_sub,
                pitch_mul,
                pitch_add,
                relative,
            }) => {
                assert_eq!(name, "mob.enderdragon.growl");
                assert_eq!(volume, 64.0);
                assert!(!pitch_sub);
                assert!((pitch_mul - 0.3).abs() < 0.01);
                assert!((pitch_add - 0.8).abs() < 0.01);
                assert!(relative);
            }
            other => panic!("ANIMATION_DRAGON_SUMMON_ROAR should be PlaySound, got {other:?}"),
        }

        // Check a record type
        match effects.get(&"SOUND_PLAY_JUKEBOX_SONG".to_string()) {
            Some(LevelEventTranslator::Record) => {}
            other => panic!("SOUND_PLAY_JUKEBOX_SONG should be Record, got {other:?}"),
        }
    }
}
