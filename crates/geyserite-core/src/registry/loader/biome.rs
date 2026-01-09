//! Biome identifier registry loader
//!
//! Ported from: org/geysermc/geyser/registry/loader/BiomeIdentifierRegistryLoader.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/loader/BiomeIdentifierRegistryLoader.java

use std::collections::HashMap;
use std::io::Read;
use serde::Deserialize;

/// Biome entry from mappings file
#[derive(Debug, Deserialize)]
struct BiomeEntry {
    /// The Bedrock network ID for this biome
    #[serde(rename = "bedrock_id")]
    bedrock_id: i32,
}

/// Load biome identifier mappings from a JSON file
///
/// Maps Java biome identifiers to Bedrock biome network IDs.
///
/// As of Bedrock Edition 1.17.10 with the experimental toggle, any unmapped
/// biome identifier sent to the client crashes the client. Therefore, we need
/// a list of all valid Bedrock biome IDs.
pub fn load_biome_identifiers<R: Read>(reader: R) -> Result<HashMap<String, i32>, BiomeLoadError> {
    let biome_entries: HashMap<String, BiomeEntry> = serde_json::from_reader(reader)
        .map_err(|e| BiomeLoadError::Parse(e.to_string()))?;

    let mut biomes = HashMap::with_capacity(biome_entries.len());
    for (key, entry) in biome_entries {
        biomes.insert(key, entry.bedrock_id);
    }

    Ok(biomes)
}

/// Load biome identifiers from the embedded mappings
pub fn load_default_biome_identifiers() -> HashMap<String, i32> {
    // In a real implementation, this would load from resources/mappings/biomes.json
    // For now, return common biome mappings
    let mut biomes = HashMap::new();
    
    // Ocean biomes
    biomes.insert("minecraft:ocean".to_string(), 0);
    biomes.insert("minecraft:deep_ocean".to_string(), 24);
    biomes.insert("minecraft:frozen_ocean".to_string(), 10);
    biomes.insert("minecraft:deep_frozen_ocean".to_string(), 50);
    biomes.insert("minecraft:cold_ocean".to_string(), 46);
    biomes.insert("minecraft:deep_cold_ocean".to_string(), 49);
    biomes.insert("minecraft:lukewarm_ocean".to_string(), 45);
    biomes.insert("minecraft:deep_lukewarm_ocean".to_string(), 48);
    biomes.insert("minecraft:warm_ocean".to_string(), 44);
    
    // Plains biomes
    biomes.insert("minecraft:plains".to_string(), 1);
    biomes.insert("minecraft:sunflower_plains".to_string(), 129);
    
    // Desert biomes
    biomes.insert("minecraft:desert".to_string(), 2);
    
    // Mountain biomes
    biomes.insert("minecraft:mountains".to_string(), 3);
    biomes.insert("minecraft:windswept_hills".to_string(), 3);
    biomes.insert("minecraft:windswept_gravelly_hills".to_string(), 131);
    biomes.insert("minecraft:windswept_forest".to_string(), 34);
    
    // Forest biomes
    biomes.insert("minecraft:forest".to_string(), 4);
    biomes.insert("minecraft:flower_forest".to_string(), 132);
    biomes.insert("minecraft:birch_forest".to_string(), 27);
    biomes.insert("minecraft:old_growth_birch_forest".to_string(), 155);
    biomes.insert("minecraft:dark_forest".to_string(), 29);
    
    // Taiga biomes
    biomes.insert("minecraft:taiga".to_string(), 5);
    biomes.insert("minecraft:old_growth_pine_taiga".to_string(), 32);
    biomes.insert("minecraft:old_growth_spruce_taiga".to_string(), 160);
    biomes.insert("minecraft:snowy_taiga".to_string(), 30);
    
    // Swamp biomes
    biomes.insert("minecraft:swamp".to_string(), 6);
    biomes.insert("minecraft:mangrove_swamp".to_string(), 191);
    
    // River biomes
    biomes.insert("minecraft:river".to_string(), 7);
    biomes.insert("minecraft:frozen_river".to_string(), 11);
    
    // Nether biomes
    biomes.insert("minecraft:nether_wastes".to_string(), 8);
    biomes.insert("minecraft:soul_sand_valley".to_string(), 178);
    biomes.insert("minecraft:crimson_forest".to_string(), 179);
    biomes.insert("minecraft:warped_forest".to_string(), 180);
    biomes.insert("minecraft:basalt_deltas".to_string(), 181);
    
    // End biomes
    biomes.insert("minecraft:the_end".to_string(), 9);
    biomes.insert("minecraft:end_highlands".to_string(), 9);
    biomes.insert("minecraft:end_midlands".to_string(), 9);
    biomes.insert("minecraft:small_end_islands".to_string(), 9);
    biomes.insert("minecraft:end_barrens".to_string(), 9);
    
    // Snow biomes
    biomes.insert("minecraft:snowy_plains".to_string(), 12);
    biomes.insert("minecraft:ice_spikes".to_string(), 140);
    biomes.insert("minecraft:snowy_beach".to_string(), 26);
    biomes.insert("minecraft:snowy_slopes".to_string(), 184);
    biomes.insert("minecraft:frozen_peaks".to_string(), 183);
    biomes.insert("minecraft:jagged_peaks".to_string(), 182);
    biomes.insert("minecraft:grove".to_string(), 185);
    
    // Beach biomes
    biomes.insert("minecraft:beach".to_string(), 16);
    biomes.insert("minecraft:stony_shore".to_string(), 25);
    
    // Jungle biomes
    biomes.insert("minecraft:jungle".to_string(), 21);
    biomes.insert("minecraft:sparse_jungle".to_string(), 23);
    biomes.insert("minecraft:bamboo_jungle".to_string(), 168);
    
    // Badlands biomes
    biomes.insert("minecraft:badlands".to_string(), 37);
    biomes.insert("minecraft:eroded_badlands".to_string(), 165);
    biomes.insert("minecraft:wooded_badlands".to_string(), 38);
    
    // Savanna biomes
    biomes.insert("minecraft:savanna".to_string(), 35);
    biomes.insert("minecraft:savanna_plateau".to_string(), 36);
    biomes.insert("minecraft:windswept_savanna".to_string(), 163);
    
    // Meadow and stony peaks
    biomes.insert("minecraft:meadow".to_string(), 186);
    biomes.insert("minecraft:stony_peaks".to_string(), 189);
    
    // Cave biomes
    biomes.insert("minecraft:dripstone_caves".to_string(), 188);
    biomes.insert("minecraft:lush_caves".to_string(), 187);
    biomes.insert("minecraft:deep_dark".to_string(), 190);
    
    // Cherry grove
    biomes.insert("minecraft:cherry_grove".to_string(), 192);
    
    // Mushroom biomes
    biomes.insert("minecraft:mushroom_fields".to_string(), 14);
    
    biomes
}

/// Error type for biome loading
#[derive(Debug)]
pub enum BiomeLoadError {
    /// Failed to parse biome data
    Parse(String),
    /// IO error
    Io(std::io::Error),
}

impl std::fmt::Display for BiomeLoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Parse(msg) => write!(f, "Failed to parse biome data: {}", msg),
            Self::Io(e) => write!(f, "IO error: {}", e),
        }
    }
}

impl std::error::Error for BiomeLoadError {}

impl From<std::io::Error> for BiomeLoadError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_load_default_biomes() {
        let biomes = load_default_biome_identifiers();
        
        assert!(biomes.contains_key("minecraft:plains"));
        assert_eq!(biomes.get("minecraft:plains"), Some(&1));
        
        assert!(biomes.contains_key("minecraft:nether_wastes"));
        assert_eq!(biomes.get("minecraft:nether_wastes"), Some(&8));
    }

    #[test]
    fn test_load_biomes_from_json() {
        let json = r#"{
            "minecraft:plains": {"bedrock_id": 1},
            "minecraft:desert": {"bedrock_id": 2}
        }"#;
        
        let biomes = load_biome_identifiers(json.as_bytes()).unwrap();
        assert_eq!(biomes.get("minecraft:plains"), Some(&1));
        assert_eq!(biomes.get("minecraft:desert"), Some(&2));
    }
}
