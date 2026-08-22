//! Biome identifier registry and definitions
//!
//! Ported from:
//! - org/geysermc/geyser/registry/Registries.java (BIOME_IDENTIFIERS, BIOMES)
//! - org/geysermc/geyser/registry/loader/BiomeIdentifierRegistryLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/Registries.java
//!
//! This module provides:
//! - BiomeIdentifiers: Maps Java biome identifiers to Bedrock biome IDs (from mappings/biomes.json)
//! - BiomeDefinitions: Bedrock biome definitions for BiomeDefinitionListPacket (from stripped_biome_definitions.json)

use std::collections::HashMap;
use std::sync::OnceLock;
use bytes::{BufMut, BytesMut};
use indexmap::IndexSet;
use serde::Deserialize;

/// Biomes.json content embedded at compile time
const BIOMES_JSON: &str = include_str!("../../../../resources/mappings/biomes.json");

/// Stripped biome definitions for v800+ Bedrock protocol
const STRIPPED_BIOME_DEFINITIONS_JSON: &str = include_str!("../../../../resources/bedrock/stripped_biome_definitions.json");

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

    /// Resolves a dimension-appropriate vanilla biome for a Java biome that couldn't be
    /// mapped to a Bedrock biome ID (unknown identifier, or an out-of-range network ID).
    ///
    /// Ported from: `BiomeTranslator.fallbackBiomeId(JavaDimension)` (upstream commit
    /// 001b7ce3b, "Fix: Map unknown Java biomes to a dimension-appropriate vanilla biome").
    /// Checks nether-likeness before the End ID, matching Java's ordering exactly: the
    /// above-bedrock-Nether-building workaround (`level::bedrock_dimension::bedrock_nether_id`)
    /// remaps the Nether's Bedrock dimension ID to the End's ID, so an End-ID dimension is only
    /// really the End if it *isn't* also the (possibly-remapped) Nether ID.
    pub fn fallback_biome_id(current_bedrock_dimension: i32) -> i32 {
        use crate::level::bedrock_dimension::{bedrock_nether_id, END_ID};

        let identifier = if current_bedrock_dimension == bedrock_nether_id() {
            "minecraft:nether_wastes"
        } else if current_bedrock_dimension == END_ID {
            "minecraft:the_end"
        } else {
            "minecraft:ocean"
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
    /// Ported from: `BiomeTranslator.loadServerBiome(RegistryEntryContext)`'s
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

    /// Regression test for upstream commit 001b7ce3b ("Fix: Map unknown Java biomes to a
    /// dimension-appropriate vanilla biome"): the fallback must match the current dimension
    /// instead of always defaulting to ocean, and must check nether-likeness before the End ID
    /// (the above-bedrock-Nether-building workaround remaps the Nether's ID to the End's).
    #[test]
    #[serial_test::serial]
    fn test_fallback_biome_id_matches_dimension() {
        use crate::level::bedrock_dimension::{self, DEFAULT_NETHER_ID, END_ID, OVERWORLD_ID};

        BiomeIdentifiers::load();

        assert_eq!(
            BiomeIdentifiers::fallback_biome_id(OVERWORLD_ID),
            BiomeIdentifiers::get_bedrock_id("minecraft:ocean")
        );
        assert_eq!(
            BiomeIdentifiers::fallback_biome_id(DEFAULT_NETHER_ID),
            BiomeIdentifiers::get_bedrock_id("minecraft:nether_wastes")
        );
        assert_eq!(
            BiomeIdentifiers::fallback_biome_id(END_ID),
            BiomeIdentifiers::get_bedrock_id("minecraft:the_end")
        );

        // With the above-bedrock-Nether-building workaround active, the Nether's Bedrock ID is
        // remapped to END_ID - the fallback must still resolve to nether_wastes, not the_end,
        // because nether-likeness is checked first.
        bedrock_dimension::change_bedrock_nether_id(true);
        assert_eq!(bedrock_dimension::bedrock_nether_id(), END_ID);
        assert_eq!(
            BiomeIdentifiers::fallback_biome_id(END_ID),
            BiomeIdentifiers::get_bedrock_id("minecraft:nether_wastes"),
            "with the workaround active, an END_ID dimension is really the (remapped) Nether"
        );
        // Reset the global workaround flag so other tests aren't affected by this one running.
        bedrock_dimension::change_bedrock_nether_id(false);
    }
}

// ============================================================================
// Biome Definitions for v800+ BiomeDefinitionListPacket
// ============================================================================

/// Static serialized biome definitions for v800+ protocol
static BIOME_DEFINITIONS_V800: OnceLock<Vec<u8>> = OnceLock::new();

/// Color from JSON (RGBA components)
#[derive(Debug, Clone, Deserialize)]
struct JsonColor {
    r: u8,
    g: u8,
    b: u8,
    a: u8,
}

impl JsonColor {
    /// Convert to ARGB integer (Bedrock format)
    fn to_argb(&self) -> i32 {
        ((self.a as i32) << 24) | ((self.r as i32) << 16) | ((self.g as i32) << 8) | (self.b as i32)
    }
}

/// Biome definition data from JSON
///
/// Matches the structure in stripped_biome_definitions.json
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsonBiomeDefinition {
    temperature: f32,
    downfall: f32,
    #[serde(default)]
    red_spore_density: f32,
    #[serde(default)]
    blue_spore_density: f32,
    #[serde(default)]
    ash_density: f32,
    #[serde(default)]
    white_ash_density: f32,
    #[serde(default)]
    foliage_snow: f32,
    depth: f32,
    scale: f32,
    map_water_color: JsonColor,
    rain: bool,
    #[serde(default)]
    tags: Option<Vec<String>>,
    id: Option<String>,
    chunk_gen_data: Option<serde_json::Value>, // Complex, usually null in stripped version
}

/// Biome definitions registry for BiomeDefinitionListPacket
///
/// Ported from: org/geysermc/geyser/registry/loader/BiomeLoader.java
pub struct BiomeDefinitions;

impl BiomeDefinitions {
    /// Load and serialize biome definitions for v800+ protocol
    ///
    /// This pre-serializes the biome data so it can be sent efficiently to each client.
    pub fn load() {
        let _ = BIOME_DEFINITIONS_V800.get_or_init(|| {
            Self::serialize_v844()
        });
    }

    /// Get the pre-serialized biome definitions data for v800+ protocol
    pub fn get_serialized_v800() -> &'static [u8] {
        BIOME_DEFINITIONS_V800.get().map(|v| v.as_slice()).unwrap_or(&[0, 0])
    }

    /// Check if biome definitions have been loaded
    pub fn is_loaded() -> bool {
        BIOME_DEFINITIONS_V800.get().is_some()
    }

    /// Serialize biome definitions to v844+ wire format
    ///
    /// Format:
    /// 1. VarInt - number of biome definitions
    /// 2. For each biome:
    ///    - ShortLE - biome name index in string table
    ///    - Definition fields (see writeDefinition in v844 serializer)
    /// 3. VarInt - number of strings
    /// 4. For each string:
    ///    - VarInt - string length
    ///    - UTF-8 bytes
    fn serialize_v844() -> Vec<u8> {
        // Parse the JSON
        let biomes: HashMap<String, JsonBiomeDefinition> = match serde_json::from_str(STRIPPED_BIOME_DEFINITIONS_JSON) {
            Ok(b) => b,
            Err(e) => {
                tracing::error!("Failed to parse stripped_biome_definitions.json: {}", e);
                return vec![0, 0]; // Empty arrays
            }
        };

        let mut buf = BytesMut::with_capacity(64 * 1024); // ~64KB should be enough
        let mut strings: IndexSet<String> = IndexSet::new();

        // Write biome count as VarInt
        write_var_int(&mut buf, biomes.len() as i32);

        // Write each biome definition
        for (name, def) in &biomes {
            // Add biome name to string table and write index
            let name_idx = strings.insert_full(name.clone()).0;
            buf.put_i16_le(name_idx as i16);

            // Write definition fields (v844+ format)
            Self::write_definition_v844(&mut buf, def, &mut strings);
        }

        // Write string table
        write_var_int(&mut buf, strings.len() as i32);
        for s in &strings {
            write_string(&mut buf, s);
        }

        tracing::info!(
            "Serialized {} biome definitions ({} bytes, {} strings)",
            biomes.len(),
            buf.len(),
            strings.len()
        );

        buf.to_vec()
    }

    /// Write a biome definition in v844+ format
    ///
    /// Ported from: BiomeDefinitionListSerializer_v844.writeDefinition()
    fn write_definition_v844(buf: &mut BytesMut, def: &JsonBiomeDefinition, strings: &mut IndexSet<String>) {
        // Write biome ID as i16_le (v827+ format: -1 for null, string index otherwise)
        // Vanilla biomes from stripped_biome_definitions.json don't have an ID field.
        if let Some(id) = &def.id {
            let id_idx = strings.insert_full(id.clone()).0;
            buf.put_i16_le(id_idx as i16);
        } else {
            buf.put_i16_le(-1); // -1 = no ID (vanilla biome)
        }

        // v844+ format: temperature, downfall, foliageSnow, depth, scale
        // (spore densities removed in v844)
        buf.put_f32_le(def.temperature);
        buf.put_f32_le(def.downfall);
        buf.put_f32_le(def.foliage_snow);
        buf.put_f32_le(def.depth);
        buf.put_f32_le(def.scale);

        // Map water color as ARGB integer
        buf.put_i32_le(def.map_water_color.to_argb());

        // Rain flag
        buf.put_u8(if def.rain { 1 } else { 0 });

        // Tags (optional)
        if let Some(tags) = &def.tags {
            buf.put_u8(1); // present
            write_var_uint(buf, tags.len() as u32);
            for tag in tags {
                let tag_idx = strings.insert_full(tag.clone()).0;
                buf.put_i16_le(tag_idx as i16);
            }
        } else {
            buf.put_u8(0); // not present
        }

        // Chunk gen data (optional, always null in stripped version)
        buf.put_u8(0); // not present
    }
}

/// Write a VarInt to buffer
fn write_var_int(buf: &mut BytesMut, mut value: i32) {
    loop {
        let mut byte = (value & 0x7F) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        buf.put_u8(byte);
        if value == 0 {
            break;
        }
    }
}

/// Write an unsigned VarInt to buffer
fn write_var_uint(buf: &mut BytesMut, mut value: u32) {
    loop {
        let mut byte = (value & 0x7F) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        buf.put_u8(byte);
        if value == 0 {
            break;
        }
    }
}

/// Write a length-prefixed string
fn write_string(buf: &mut BytesMut, s: &str) {
    let bytes = s.as_bytes();
    write_var_uint(buf, bytes.len() as u32);
    buf.extend_from_slice(bytes);
}

#[cfg(test)]
mod biome_definitions_tests {
    use super::*;

    #[test]
    fn test_load_biome_definitions() {
        BiomeDefinitions::load();
        assert!(BiomeDefinitions::is_loaded());

        let data = BiomeDefinitions::get_serialized_v800();
        assert!(data.len() > 10, "Biome definitions should have substantial data");

        // First byte should be VarInt for count (likely >= 80 biomes = 0x50)
        assert!(data[0] > 0, "Should have biome definitions");
    }

    #[test]
    fn test_json_color_to_argb() {
        let color = JsonColor { r: 255, g: 128, b: 64, a: 200 };
        let argb = color.to_argb();
        // ARGB format: 0xC8FF8040
        assert_eq!(argb, 0xC8FF8040u32 as i32);
    }
}
