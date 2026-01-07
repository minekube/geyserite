//! Biome identifier registry
//!
//! Ported from: org/geysermc/geyser/registry/Registries.java (BIOME_IDENTIFIERS)
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/Registries.java
//!
//! Maps Java biome identifiers to Bedrock biome IDs.
//! Loaded from mappings/biomes.json

use std::collections::HashMap;
use std::sync::OnceLock;

/// Static biome identifier mappings
static BIOME_IDENTIFIERS: OnceLock<HashMap<String, i32>> = OnceLock::new();

/// Biome identifier registry
///
/// Maps Java biome identifiers (e.g., "minecraft:plains") to Bedrock biome IDs.
pub struct BiomeIdentifiers;

impl BiomeIdentifiers {
    /// Load biome identifiers from mappings
    ///
    /// This should be called during Geyser initialization.
    pub fn load() {
        let _ = BIOME_IDENTIFIERS.get_or_init(|| {
            let mut map = HashMap::new();

            // Load from biomes.json
            // In a full implementation, this would parse the JSON file:
            // let json = include_str!("../../../resources/mappings/biomes.json");
            // For now, we include the common biome mappings directly

            // Overworld biomes
            map.insert("minecraft:ocean".to_string(), 0);
            map.insert("minecraft:plains".to_string(), 1);
            map.insert("minecraft:desert".to_string(), 2);
            map.insert("minecraft:windswept_hills".to_string(), 3);
            map.insert("minecraft:forest".to_string(), 4);
            map.insert("minecraft:taiga".to_string(), 5);
            map.insert("minecraft:swamp".to_string(), 6);
            map.insert("minecraft:river".to_string(), 7);
            map.insert("minecraft:frozen_ocean".to_string(), 10);
            map.insert("minecraft:frozen_river".to_string(), 11);
            map.insert("minecraft:snowy_plains".to_string(), 12);
            map.insert("minecraft:snowy_beach".to_string(), 13);
            map.insert("minecraft:mushroom_fields".to_string(), 14);
            map.insert("minecraft:beach".to_string(), 16);
            map.insert("minecraft:jungle".to_string(), 21);
            map.insert("minecraft:sparse_jungle".to_string(), 23);
            map.insert("minecraft:deep_ocean".to_string(), 24);
            map.insert("minecraft:stony_shore".to_string(), 25);
            map.insert("minecraft:snowy_taiga".to_string(), 26);
            map.insert("minecraft:birch_forest".to_string(), 27);
            map.insert("minecraft:dark_forest".to_string(), 29);
            map.insert("minecraft:savanna".to_string(), 35);
            map.insert("minecraft:savanna_plateau".to_string(), 36);
            map.insert("minecraft:badlands".to_string(), 37);
            map.insert("minecraft:wooded_badlands".to_string(), 38);
            map.insert("minecraft:warm_ocean".to_string(), 40);
            map.insert("minecraft:lukewarm_ocean".to_string(), 42);
            map.insert("minecraft:deep_lukewarm_ocean".to_string(), 43);
            map.insert("minecraft:cold_ocean".to_string(), 44);
            map.insert("minecraft:deep_cold_ocean".to_string(), 45);
            map.insert("minecraft:deep_frozen_ocean".to_string(), 47);
            map.insert("minecraft:bamboo_jungle".to_string(), 48);

            // 1.16+ biomes
            map.insert("minecraft:soul_sand_valley".to_string(), 178);
            map.insert("minecraft:crimson_forest".to_string(), 179);
            map.insert("minecraft:warped_forest".to_string(), 180);
            map.insert("minecraft:basalt_deltas".to_string(), 181);

            // 1.18+ biomes
            map.insert("minecraft:meadow".to_string(), 186);
            map.insert("minecraft:grove".to_string(), 185);
            map.insert("minecraft:snowy_slopes".to_string(), 184);
            map.insert("minecraft:frozen_peaks".to_string(), 183);
            map.insert("minecraft:jagged_peaks".to_string(), 182);
            map.insert("minecraft:stony_peaks".to_string(), 189);
            map.insert("minecraft:dripstone_caves".to_string(), 188);
            map.insert("minecraft:lush_caves".to_string(), 187);
            map.insert("minecraft:deep_dark".to_string(), 190);

            // 1.19+ biomes
            map.insert("minecraft:mangrove_swamp".to_string(), 191);
            map.insert("minecraft:cherry_grove".to_string(), 192);

            // Nether biomes
            map.insert("minecraft:nether_wastes".to_string(), 8);
            map.insert("minecraft:the_end".to_string(), 9);

            // Old biome names (legacy compatibility)
            map.insert("minecraft:mountains".to_string(), 3);
            map.insert("minecraft:snowy_tundra".to_string(), 12);
            map.insert("minecraft:snowy_mountains".to_string(), 13);
            map.insert("minecraft:mountain_edge".to_string(), 20);

            // Variant biomes
            map.insert("minecraft:sunflower_plains".to_string(), 129);
            map.insert("minecraft:flower_forest".to_string(), 132);
            map.insert("minecraft:old_growth_pine_taiga".to_string(), 32);
            map.insert("minecraft:old_growth_spruce_taiga".to_string(), 160);
            map.insert("minecraft:old_growth_birch_forest".to_string(), 155);
            map.insert("minecraft:windswept_gravelly_hills".to_string(), 131);
            map.insert("minecraft:windswept_forest".to_string(), 34);
            map.insert("minecraft:windswept_savanna".to_string(), 163);
            map.insert("minecraft:eroded_badlands".to_string(), 165);
            map.insert("minecraft:ice_spikes".to_string(), 140);

            tracing::debug!("Loaded {} biome identifiers", map.len());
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
