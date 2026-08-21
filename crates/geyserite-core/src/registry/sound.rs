//! Sound registries - manages sound mappings between Java and Bedrock
//!
//! Ported from:
//! - org/geysermc/geyser/registry/Registries.java (sound-related)
//! - org/geysermc/geyser/registry/loader/SoundRegistryLoader.java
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
    /// Extra data for the sound.
    ///
    /// `None` when the `extra_data` key is absent from the JSON entry. Matches Java's
    /// `SoundRegistryLoader.load()`: `brMap.has("extra_data") ? brMap.get("extra_data").getAsInt() : -1`
    /// - the default is `-1`, not `0`. This distinction is load-bearing: `SoundUtils.playSound()`
    /// (ported as `util::sound::send_level_sound_event_packet`) special-cases
    /// `soundMapping.extraData() == -1` for `PLACE` sounds to look up a block-specific extra-data
    /// value instead of using the mapping's own `extraData`. Of the 1838 entries in
    /// `resources/mappings/sounds.json`, 1822 (including all 122 `*.place` sounds) omit
    /// `extra_data` and must resolve to `-1`, not `0`.
    extra_data: Option<i32>,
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
                        mapping_json.extra_data.unwrap_or(-1),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Regression test for a real bug found while auditing the (now-deleted) dead-duplicate
    /// `registry::loader::sound::load_sounds()`: this file's `SoundMappingJson::extra_data` used
    /// to be a plain `#[serde(default)] i32`, which defaults missing JSON fields to `0`. Java's
    /// `SoundRegistryLoader.load()` defaults a missing `extra_data` key to `-1`, and
    /// `SoundUtils.playSound()` (`util::sound::send_level_sound_event_packet`) explicitly checks
    /// `extraData() == -1` to trigger block-specific extra-data lookup for `PLACE` sounds. With
    /// the old `0` default, that branch could never fire for any of the 122 `*.place` sounds in
    /// `sounds.json`, all of which omit `extra_data`.
    #[test]
    fn test_extra_data_defaults_to_minus_one_when_missing() {
        SoundRegistries::load();
        // "entity.pig.ambient" has no "extra_data" key in sounds.json.
        let mapping = SoundRegistries::sounds()
            .get(&"entity.pig.ambient".to_string())
            .expect("entity.pig.ambient should be in sounds.json");
        assert_eq!(mapping.extra_data, -1);
    }

    /// A `*.place` sound (the exact category the `== -1` check in `SoundUtils.playSound()`
    /// targets) also lacks `extra_data` in the mappings file and must default to `-1`.
    #[test]
    fn test_place_sound_extra_data_defaults_to_minus_one() {
        SoundRegistries::load();
        let mapping = SoundRegistries::sounds()
            .get(&"block.anvil.place".to_string())
            .expect("block.anvil.place should be in sounds.json");
        assert_eq!(mapping.extra_data, -1);
    }

    /// Entries that DO specify `extra_data` (note block pitches) must keep their explicit value,
    /// not be overridden by the `-1` default.
    #[test]
    fn test_extra_data_explicit_value_is_preserved() {
        SoundRegistries::load();
        let mapping = SoundRegistries::sounds()
            .get(&"block.note_block.bass".to_string())
            .expect("block.note_block.bass should be in sounds.json");
        assert_eq!(mapping.extra_data, 1024);
    }

    #[test]
    fn test_load_populates_registry() {
        SoundRegistries::load();
        assert!(!SoundRegistries::sounds().is_empty());
    }

    #[test]
    fn test_bedrock_to_java_reverse_mapping() {
        SoundRegistries::load();
        // "entity.pig.death" -> playsound "mob.pig.death" is a 1:1 mapping (unlike
        // "mob.pig.say", which both "entity.pig.ambient" and "entity.pig.hurt" map to - not
        // usable here since the reverse map's last-write-wins for colliding playsound values,
        // same as Java's equivalent `Object2ObjectOpenHashMap`, non-deterministic to assert on).
        assert_eq!(
            SoundRegistries::bedrock_to_java().get(&"mob.pig.death".to_string()),
            Some("entity.pig.death".to_string())
        );
    }
}
