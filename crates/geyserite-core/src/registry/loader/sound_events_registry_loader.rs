//! Sound events registry loader
//!
//! Ported from: org/geysermc/geyser/registry/loader/SoundEventsRegistryLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/loader/SoundEventsRegistryLoader.java

use serde::Deserialize;
use std::collections::HashMap;

use crate::GeyserImpl;

/// Translator for level events (sound effects played at a position)
///
/// Each type corresponds to a different way of translating Java level events to Bedrock.
#[derive(Debug, Clone)]
pub enum LevelEventTranslator {
    /// Translates to a Bedrock LevelEvent with optional data
    SoundLevel {
        /// The Bedrock level event name (e.g., "SOUND_CLICK")
        name: String,
        /// Extra data to send with the event
        data: i32,
    },
    /// Translates to a Bedrock SoundEvent
    SoundEvent {
        /// The Bedrock sound event name (e.g., "CRAFTER_CRAFT")
        name: String,
        /// Optional entity identifier for the sound
        identifier: String,
        /// Extra data for the sound event
        extra_data: i32,
    },
    /// Translates to a PlaySound packet
    PlaySound {
        /// The sound name to play (e.g., "mob.enderdragon.growl")
        name: String,
        /// Volume multiplier
        volume: f32,
        /// Whether to subtract from random pitch value
        pitch_sub: bool,
        /// Pitch multiplier
        pitch_mul: f32,
        /// Pitch addend
        pitch_add: f32,
        /// Whether the sound is relative to the player
        relative: bool,
    },
    /// Record (jukebox) event - handled specially
    Record,
}

/// JSON structure for effect mapping entries
#[derive(Debug, Deserialize)]
struct EffectMappingJson {
    #[serde(rename = "type")]
    effect_type: Option<String>,
    name: Option<String>,
    data: Option<i32>,
    identifier: Option<String>,
    #[serde(rename = "extraData")]
    extra_data: Option<i32>,
    volume: Option<f32>,
    pitch_sub: Option<bool>,
    pitch_mul: Option<f32>,
    pitch_add: Option<f32>,
    relative: Option<bool>,
}

/// Loads sound effect mappings from JSON resources
pub struct SoundEventsRegistryLoader;

impl SoundEventsRegistryLoader {
    /// Loads sound effect mappings from the embedded effects.json resource.
    ///
    /// Returns a map from Java level event names (e.g., "SOUND_DISPENSER_DISPENSE")
    /// to their Bedrock translators.
    pub fn load() -> HashMap<String, LevelEventTranslator> {
        let json_data = include_str!("../../../../../resources/mappings/effects.json");
        Self::load_from_str(json_data)
    }

    /// Loads effect mappings from a JSON string.
    fn load_from_str(json_data: &str) -> HashMap<String, LevelEventTranslator> {
        let mut effects = HashMap::new();

        let parsed: HashMap<String, EffectMappingJson> = match serde_json::from_str(json_data) {
            Ok(p) => p,
            Err(e) => {
                tracing::error!("Failed to parse effects.json: {}", e);
                return effects;
            }
        };

        for (key, value) in parsed {
            let effect_type = match &value.effect_type {
                Some(t) => t.as_str(),
                None => continue, // Skip entries without type
            };

            let translator = match effect_type {
                "soundLevel" => {
                    let name = match &value.name {
                        Some(n) if !n.is_empty() => n.clone(),
                        _ => continue, // Skip invalid entries
                    };
                    LevelEventTranslator::SoundLevel {
                        name,
                        data: value.data.unwrap_or(0),
                    }
                }
                "soundEvent" => {
                    let name = match &value.name {
                        Some(n) if !n.is_empty() => n.clone(),
                        _ => continue, // Skip invalid entries
                    };
                    LevelEventTranslator::SoundEvent {
                        name,
                        identifier: value.identifier.unwrap_or_default(),
                        extra_data: value.extra_data.unwrap_or(-1),
                    }
                }
                "playSound" => {
                    let name = match &value.name {
                        Some(n) if !n.is_empty() => n.clone(),
                        _ => continue, // Skip invalid entries
                    };
                    LevelEventTranslator::PlaySound {
                        name,
                        volume: value.volume.unwrap_or(1.0),
                        pitch_sub: value.pitch_sub.unwrap_or(false),
                        pitch_mul: value.pitch_mul.unwrap_or(1.0),
                        pitch_add: value.pitch_add.unwrap_or(0.0),
                        relative: value.relative.unwrap_or(true),
                    }
                }
                "record" => LevelEventTranslator::Record,
                "" => continue, // Skip empty type entries
                other => {
                    GeyserImpl::instance().logger().warning(&format!(
                        "Failed to map sound effect {} : unknown type {}",
                        key, other
                    ));
                    continue;
                }
            };

            effects.insert(key, translator);
        }

        effects
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_load_effects() {
        let effects = SoundEventsRegistryLoader::load();

        // Check that we loaded some effects
        assert!(!effects.is_empty());

        // Check a soundLevel type
        if let Some(LevelEventTranslator::SoundLevel { name, data }) =
            effects.get("SOUND_DISPENSER_DISPENSE")
        {
            assert_eq!(name, "SOUND_CLICK");
            assert_eq!(*data, 1000);
        } else {
            panic!("SOUND_DISPENSER_DISPENSE should be SoundLevel");
        }

        // Check a soundEvent type
        if let Some(LevelEventTranslator::SoundEvent {
            name,
            identifier,
            extra_data: _,
        }) = effects.get("SOUND_CRAFTER_CRAFT")
        {
            assert_eq!(name, "CRAFTER_CRAFT");
            assert!(identifier.is_empty());
        } else {
            panic!("SOUND_CRAFTER_CRAFT should be SoundEvent");
        }

        // Check a soundEvent with identifier
        if let Some(LevelEventTranslator::SoundEvent {
            name,
            identifier,
            extra_data: _,
        }) = effects.get("SOUND_WITHER_BOSS_SPAWN")
        {
            assert_eq!(name, "SPAWN");
            assert_eq!(identifier, "minecraft:wither");
        } else {
            panic!("SOUND_WITHER_BOSS_SPAWN should be SoundEvent");
        }

        // Check a playSound type
        if let Some(LevelEventTranslator::PlaySound {
            name,
            volume,
            pitch_sub,
            pitch_mul,
            pitch_add,
            relative,
        }) = effects.get("ANIMATION_DRAGON_SUMMON_ROAR")
        {
            assert_eq!(name, "mob.enderdragon.growl");
            assert_eq!(*volume, 64.0);
            assert!(!pitch_sub);
            assert!((*pitch_mul - 0.3).abs() < 0.01);
            assert!((*pitch_add - 0.8).abs() < 0.01);
            assert!(*relative);
        } else {
            panic!("ANIMATION_DRAGON_SUMMON_ROAR should be PlaySound");
        }

        // Check a record type
        if let Some(LevelEventTranslator::Record) = effects.get("SOUND_PLAY_JUKEBOX_SONG") {
            // Good
        } else {
            panic!("SOUND_PLAY_JUKEBOX_SONG should be Record");
        }
    }
}
