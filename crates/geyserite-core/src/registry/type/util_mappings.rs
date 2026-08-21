//! Utility mappings from mappings/util.json
//!
//! Ported from: org/geysermc/geyser/registry/type/UtilMappings.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/type/UtilMappings.java

use geyserite_api::util::Identifier;
use serde::Deserialize;
use std::sync::OnceLock;

/// Utility mappings loaded from mappings/util.json
///
/// Contains lists of special blocks and entities that need special handling:
/// - Game master blocks (creative-only blocks)
/// - Dangerous block entities (that can crash clients if not handled properly)
/// - Dangerous entities (that can crash clients if not handled properly)
/// - Suspicious-effect holders accepted by brown Mooshrooms
#[derive(Debug, Clone)]
pub struct UtilMappings {
    pub game_master_blocks: Vec<Identifier>,
    pub dangerous_block_entities: Vec<Identifier>,
    pub dangerous_entities: Vec<Identifier>,
    pub suspicious_effect_holders: Vec<Identifier>,
}

#[derive(Deserialize)]
struct UtilMappingsJson {
    game_master_blocks: Vec<String>,
    dangerous_block_entities: Vec<String>,
    dangerous_entities: Vec<String>,
    suspicious_effect_holders: Vec<String>,
}

static LOADED: OnceLock<UtilMappings> = OnceLock::new();

impl UtilMappings {
    /// Path to the util.json mappings file (for external loading support)
    ///
    /// Currently unused - mappings are loaded from the embedded resource
    /// via `include_str!`. If external file loading is needed, this path
    /// constant is available for use with `std::fs::read_to_string`.
    #[allow(dead_code)]
    const INPUT: &'static str = "mappings/util.json";

    /// Gets the loaded util mappings, or loads them if they weren't yet
    pub fn get() -> &'static UtilMappings {
        LOADED.get_or_init(|| {
            Self::load().expect("Failed to load mappings/util.json")
        })
    }

    /// Load util mappings from the embedded JSON file
    fn load() -> Result<Self, Box<dyn std::error::Error>> {
        let json_data = include_str!("../../../../../resources/mappings/util.json");
        let parsed: UtilMappingsJson = serde_json::from_str(json_data)?;

        let game_master_blocks = parsed
            .game_master_blocks
            .iter()
            .filter_map(|s| Identifier::parse(s).ok())
            .collect();

        let dangerous_block_entities = parsed
            .dangerous_block_entities
            .iter()
            .filter_map(|s| Identifier::parse(s).ok())
            .collect();

        let dangerous_entities = parsed
            .dangerous_entities
            .iter()
            .filter_map(|s| Identifier::parse(s).ok())
            .collect();

        let suspicious_effect_holders = parsed
            .suspicious_effect_holders
            .iter()
            .filter_map(|s| Identifier::parse(s).ok())
            .collect();

        Ok(UtilMappings {
            game_master_blocks,
            dangerous_block_entities,
            dangerous_entities,
            suspicious_effect_holders,
        })
    }

    /// Get game master blocks
    pub fn game_master_blocks(&self) -> &[Identifier] {
        &self.game_master_blocks
    }

    /// Get dangerous block entities
    pub fn dangerous_block_entities(&self) -> &[Identifier] {
        &self.dangerous_block_entities
    }

    /// Get dangerous entities
    pub fn dangerous_entities(&self) -> &[Identifier] {
        &self.dangerous_entities
    }

    /// Items that can provide a suspicious-stew effect to a brown Mooshroom.
    ///
    /// Ported from: `UtilMappings.suspiciousEffectHolders` and
    /// `Registries.SUSPICIOUS_EFFECT_HOLDERS`.
    pub fn suspicious_effect_holders(&self) -> &[Identifier] {
        &self.suspicious_effect_holders
    }
}

#[cfg(test)]
mod tests {
    use super::UtilMappings;

    #[test]
    fn loads_exact_26_2_suspicious_effect_holders() {
        let holders = UtilMappings::get().suspicious_effect_holders();
        assert_eq!(holders.len(), 17);
        assert!(holders.iter().any(|id| id.as_string() == "minecraft:golden_dandelion"));
        assert!(holders.iter().any(|id| id.as_string() == "minecraft:closed_eyeblossom"));
        assert!(!holders.iter().any(|id| id.as_string() == "minecraft:brown_mushroom"));
    }
}

/// Loader for util mappings fields
///
/// Instead of re-opening the util mappings file every time a field is loaded,
/// the mappings are parsed once and kept in a static variable.
pub struct UtilMappingsLoader;

impl UtilMappingsLoader {
    /// Load a field from the util mappings using the provided extractor function
    pub fn load<T, F>(extractor: F) -> T
    where
        F: FnOnce(&UtilMappings) -> T,
    {
        extractor(UtilMappings::get())
    }
}
