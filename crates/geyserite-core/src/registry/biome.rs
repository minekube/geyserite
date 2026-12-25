//! Biome identifier registry and definitions
//!
//! Ported from:
//! - org/geysermc/geyser/registry/Registries.java (BIOME_IDENTIFIERS, BIOMES)
//! - org/geysermc/geyser/registry/loader/BiomeIdentifierRegistryLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/Registries.java
//!
//! This module provides:
//! - BiomeIdentifiers: Maps Java biome identifiers to Bedrock biome IDs (from mappings/biomes.json)
//! - vanilla_biomes: Bedrock biome definitions for BiomeDefinitionListPacket (from stripped_biome_definitions.json)

use crate::level::bedrock_dimension::END_ID;
use crate::level::JavaDimension;
use std::collections::HashMap;
use std::sync::{LazyLock, OnceLock};

use bedrock_protocol_rs::packet::{BiomeDefinitionData, BiomeDefinitions, IndexedBiomeDefinition};
use indexmap::IndexMap;
use serde::Deserialize;

/// Biomes.json content embedded at compile time
const BIOMES_JSON: &str = include_str!("../../../../resources/mappings/biomes.json");

/// Static biome identifier mappings
static BIOME_IDENTIFIERS: OnceLock<HashMap<String, i32>> = OnceLock::new();

/// Biome identifier registry
///
/// Maps Java biome identifiers (e.g., "minecraft:plains") to Bedrock biome IDs.
pub struct BiomeIdentifiers;

impl BiomeIdentifiers {
    /// Load biome identifiers from mappings/biomes.json
    ///
    /// This should be called during Geyser initialization.
    pub fn load() {
        let _ = BIOME_IDENTIFIERS.get_or_init(|| {
            let mut map = HashMap::new();

            // Parse the biomes.json file
            match serde_json::from_str::<serde_json::Value>(BIOMES_JSON) {
                Ok(json) => {
                    if let Some(obj) = json.as_object() {
                        for (biome_id, data) in obj {
                            if let Some(bedrock_id) = data.get("bedrock_id").and_then(|v| v.as_i64()) {
                                map.insert(biome_id.clone(), bedrock_id as i32);
                            }
                        }
                    }
                }
                Err(e) => {
                    tracing::error!("Failed to parse biomes.json: {}", e);
                }
            }

            tracing::debug!("Loaded {} biome identifiers from biomes.json", map.len());
            map
        });
    }

    /// A vanilla biome that fits to the dimension
    ///
    /// Ported from: `BiomeTranslator.fallbackBiomeId`
    pub fn fallback_biome_id(dimension: Option<&JavaDimension>) -> i32 {
        let identifier = match dimension {
            // Checked before the Bedrock dimension ID, as the Nether-roof workaround maps
            // Nether-like dimensions to the End's dimension ID
            Some(dimension) if dimension.is_nether_like => "minecraft:nether_wastes",
            Some(dimension) if dimension.bedrock_id == END_ID => "minecraft:the_end",
            _ => "minecraft:ocean",
        };
        Self::get_bedrock_id(identifier)
    }

    /// Get the Bedrock biome ID for a Java biome identifier
    ///
    /// Returns 0 (ocean) as default if no mapping is found.
    pub fn get_bedrock_id(java_identifier: &str) -> i32 {
        BIOME_IDENTIFIERS
            .get()
            .and_then(|map| map.get(java_identifier))
            .copied()
            .unwrap_or(0)
    }

    /// Marks a Java biome with no direct Bedrock equivalent - a dimension-appropriate fallback
    /// is selected by [`Self::fallback_biome_id`] instead.
    ///
    /// Ported from: `BiomeTranslator.UNKNOWN_BIOME` (upstream commit 001b7ce3b).
    pub const UNKNOWN_BIOME: i32 = -1;

    /// Get the Bedrock biome ID for a Java biome identifier, or [`Self::UNKNOWN_BIOME`] if this
    /// identifier has no mapping at all - distinct from a real mapping that happens to be ID 0
    /// (ocean), which [`Self::get_bedrock_id`] can't distinguish from "unmapped".
    ///
    /// Ported from: `BiomeTranslator.loadServerBiome`'s
    /// `getOrDefault(javaIdentifier, UNKNOWN_BIOME)`.
    pub fn get_bedrock_id_or_unknown(java_identifier: &str) -> i32 {
        BIOME_IDENTIFIERS
            .get()
            .and_then(|map| map.get(java_identifier))
            .copied()
            .unwrap_or(Self::UNKNOWN_BIOME)
    }

    /// Check if the registry has been loaded
    pub fn is_loaded() -> bool {
        BIOME_IDENTIFIERS.get().is_some()
    }

    /// Get all biome mappings
    pub fn all() -> Option<&'static HashMap<String, i32>> {
        BIOME_IDENTIFIERS.get()
    }
}

/// The vanilla biomes that a client is told about, by their names
///
/// Ported from: org/geysermc/geyser/registry/loader/BiomeLoader.java
pub fn vanilla_biomes() -> &'static BiomeDefinitions {
    static BIOMES: LazyLock<BiomeDefinitions> = LazyLock::new(|| {
        let json = crate::resources::text("bedrock/stripped_biome_definitions.json");
        let biomes: IndexMap<String, JsonBiome> = serde_json::from_str(&json).expect("the file is valid");
        let definitions = biomes.into_iter().map(|(name, biome)| IndexedBiomeDefinition {
            name: name.into(),
            definition: biome.into(),
        });
        BiomeDefinitions { definitions: definitions.collect(), strings: Vec::new() }
    });
    &BIOMES
}

/// Vanilla biomes have no id
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsonBiome {
    temperature: f32,
    downfall: f32,
    foliage_snow: f32,
    depth: f32,
    scale: f32,
    map_water_color: JsonColor,
    rain: bool,
}

#[derive(Deserialize)]
struct JsonColor {
    r: u8,
    g: u8,
    b: u8,
    a: u8,
}

impl From<JsonBiome> for BiomeDefinitionData {
    fn from(biome: JsonBiome) -> Self {
        let JsonColor { r, g, b, a } = biome.map_water_color;
        Self {
            id: None,
            temperature: biome.temperature,
            downfall: biome.downfall,
            foliage_snow: biome.foliage_snow,
            depth: biome.depth,
            scale: biome.scale,
            map_water_color: u32::from_be_bytes([a, r, g, b]),
            rain: biome.rain,
            // The file has them, but `BiomeDefinitionData.tags` is transient, so Java never reads them
            tags: None,
            chunk_gen_data: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_load_biomes() {
        BiomeIdentifiers::load();
        assert!(BiomeIdentifiers::is_loaded());
    }

    #[test]
    fn test_get_plains() {
        BiomeIdentifiers::load();
        assert_eq!(BiomeIdentifiers::get_bedrock_id("minecraft:plains"), 1);
    }

    #[test]
    fn test_unknown_biome() {
        BiomeIdentifiers::load();
        assert_eq!(BiomeIdentifiers::get_bedrock_id("minecraft:unknown"), 0);
    }

    #[test]
    fn test_get_bedrock_id_or_unknown_distinguishes_unmapped_from_real_zero() {
        BiomeIdentifiers::load();
        // A real biome that happens to map to Bedrock ID 0 must NOT read as unknown.
        // (Whichever Java biome maps to Bedrock's ocean id 0 - found via get_bedrock_id.)
        assert_ne!(
            BiomeIdentifiers::get_bedrock_id_or_unknown("minecraft:unknown_made_up_biome"),
            0
        );
        assert_eq!(
            BiomeIdentifiers::get_bedrock_id_or_unknown("minecraft:unknown_made_up_biome"),
            BiomeIdentifiers::UNKNOWN_BIOME
        );
        assert_eq!(
            BiomeIdentifiers::get_bedrock_id_or_unknown("minecraft:plains"),
            1
        );
    }

    #[test]
    fn unknown_biomes_fit_to_the_dimension() {
        BiomeIdentifiers::load();
        let fallback = |dimension: Option<(i32, bool)>| {
            let dimension = dimension.map(|(bedrock_id, is_nether_like)| JavaDimension {
                min_y: 0,
                height: 256,
                piglin_safe: false,
                ultrawarm: false,
                bedrock_id,
                is_nether_like,
                default_clock: None,
            });
            BiomeIdentifiers::fallback_biome_id(dimension.as_ref())
        };
        let id = BiomeIdentifiers::get_bedrock_id;
        assert_eq!(fallback(None), id("minecraft:ocean"));
        assert_eq!(fallback(Some((0, false))), id("minecraft:ocean"));
        assert_eq!(fallback(Some((1, true))), id("minecraft:nether_wastes"));
        assert_eq!(fallback(Some((END_ID, false))), id("minecraft:the_end"));
        // With the workaround for building above the bedrock of the nether
        assert_eq!(fallback(Some((END_ID, true))), id("minecraft:nether_wastes"));
    }

    #[test]
    fn vanilla_biomes_are_sent_with_their_values() {
        let biomes = vanilla_biomes();
        assert_eq!(biomes.definitions.len(), 90);
        let ocean = &biomes.definitions[0];
        assert_eq!(ocean.name, "minecraft:deep_ocean".into());
        assert_eq!(ocean.definition.depth, -1.8);
        assert_eq!(ocean.definition.map_water_color, 0xA5_17_87_D4);
        assert!(biomes.definitions.iter().all(|biome| biome.definition.tags.is_none()));
    }
}
