//! Biome identifier registry
//!
//! Ported from: org/geysermc/geyser/registry/Registries.java (BIOME_IDENTIFIERS)
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/Registries.java
//!
//! Maps Java biome identifiers to Bedrock biome IDs.
//! Loaded from mappings/biomes.json

use std::collections::HashMap;
use std::sync::OnceLock;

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
}
