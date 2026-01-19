//! Block registry populator
//!
//! Ported from: org/geysermc/geyser/registry/populator/BlockRegistryPopulator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/populator/BlockRegistryPopulator.java
//!
//! Loads block mappings from NBT files and populates the block registries.
//!
//! The mapping process works as follows:
//! 1. Load blocks.nbt which contains Java block state -> Bedrock state mappings
//! 2. Load block_palette.nbt which contains all Bedrock block states and their runtime IDs
//! 3. For each Java block state:
//!    - Get the bedrock_identifier (or use Java identifier if not specified)
//!    - Get the state compound (block state properties)
//!    - Build an NBT tag with {name, states}
//!    - Look up this tag in the Bedrock palette to get the runtime ID

use std::collections::HashMap;
use std::io::Read;
use std::sync::OnceLock;

use flate2::read::GzDecoder;
use nbtx::{from_be_bytes, Value};
use parking_lot::RwLock;
use valence_nbt as vnbt;

use crate::registry::block::{BlockRegistries, DEFAULT_BEDROCK_PROTOCOL};
use crate::registry::types::{BedrockBlock, BlockMapping, BlockMappings};

/// Global storage for blocks.nbt data (used during Bedrock registration)
static BLOCKS_NBT: OnceLock<RwLock<Vec<vnbt::Compound>>> = OnceLock::new();

/// Global storage for Java runtime ID -> identifier mapping (from items.json)
static JAVA_ID_TO_IDENTIFIER: OnceLock<RwLock<HashMap<i32, String>>> = OnceLock::new();

/// Population stages
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Pre-initialization
    PreInit,
    /// Initialize Java blocks
    InitJava,
    /// Initialize Bedrock blocks
    InitBedrock,
    /// Post-initialization cleanup
    PostInit,
}

/// Block registry populator
///
/// Loads block mappings from resource files and populates the registries.
pub struct BlockRegistryPopulator;

impl BlockRegistryPopulator {
    /// Populate block registries for a given stage
    pub fn populate(stage: Stage) {
        match stage {
            Stage::PreInit | Stage::PostInit => {
                // Pre/post stages are hooks for future cleanup operations
            }
            Stage::InitJava => {
                Self::register_java_blocks();
            }
            Stage::InitBedrock => {
                Self::register_bedrock_blocks();
            }
        }
    }

    /// Load all block registries (convenience method)
    pub fn load_all() {
        Self::populate(Stage::PreInit);
        Self::populate(Stage::InitJava);
        Self::populate(Stage::InitBedrock);
        Self::populate(Stage::PostInit);
    }

    /// Register Java blocks from mappings/blocks.nbt and items.json
    ///
    /// Uses valence_nbt which correctly parses the Geyser NBT format.
    /// Stores the NBT data globally for use during Bedrock registration.
    fn register_java_blocks() {
        // Load blocks.nbt using valence_nbt
        let blocks_nbt = match Self::load_gzip_nbt_valence("resources/mappings/blocks.nbt") {
            Ok(nbt) => nbt,
            Err(e) => {
                tracing::error!("Failed to load blocks.nbt: {}", e);
                return;
            }
        };

        // Extract bedrock_mappings list
        let bedrock_mappings = match blocks_nbt.get("bedrock_mappings") {
            Some(vnbt::Value::List(vnbt::List::Compound(list))) => list.clone(),
            _ => {
                tracing::error!("blocks.nbt missing bedrock_mappings compound list");
                return;
            }
        };

        let count = bedrock_mappings.len();

        // Store globally for use during Bedrock registration
        let _ = BLOCKS_NBT.set(RwLock::new(bedrock_mappings));

        // Load items.json to get Java block identifiers
        let java_id_map = Self::load_java_block_identifiers();
        let id_count = java_id_map.len();
        let _ = JAVA_ID_TO_IDENTIFIER.set(RwLock::new(java_id_map));

        tracing::info!(
            "Loaded {} Java block state mappings from blocks.nbt, {} Java block identifiers from items.json",
            count,
            id_count
        );
    }

    /// Load Java block identifiers from items.json
    ///
    /// items.json contains firstBlockRuntimeId and lastBlockRuntimeId which tell us
    /// which Java runtime IDs correspond to each block identifier.
    fn load_java_block_identifiers() -> HashMap<i32, String> {
        let mut id_to_identifier: HashMap<i32, String> = HashMap::new();

        // Load items.json
        let manifest_dir = env!("CARGO_MANIFEST_DIR");
        let items_path = std::path::Path::new(manifest_dir)
            .parent()
            .and_then(|p| p.parent())
            .map(|p| p.join("resources/mappings/items.json"));

        let items_path = match items_path {
            Some(p) => p,
            None => {
                tracing::error!("Failed to construct items.json path");
                return id_to_identifier;
            }
        };

        let file_content = match std::fs::read_to_string(&items_path) {
            Ok(content) => content,
            Err(e) => {
                tracing::error!("Failed to read items.json: {}", e);
                return id_to_identifier;
            }
        };

        let items: serde_json::Value = match serde_json::from_str(&file_content) {
            Ok(v) => v,
            Err(e) => {
                tracing::error!("Failed to parse items.json: {}", e);
                return id_to_identifier;
            }
        };

        // Process each item entry
        if let serde_json::Value::Object(items_map) = items {
            for (java_identifier, item_data) in items_map {
                if let serde_json::Value::Object(data) = item_data {
                    // Check for firstBlockRuntimeId (indicates this item has a block form)
                    if let Some(first_id) = data.get("firstBlockRuntimeId").and_then(|v| v.as_i64()) {
                        let first_id = first_id as i32;
                        let last_id = data
                            .get("lastBlockRuntimeId")
                            .and_then(|v| v.as_i64())
                            .map(|v| v as i32)
                            .unwrap_or(first_id);

                        // Map all block state IDs in this range to the identifier
                        for id in first_id..=last_id {
                            id_to_identifier.insert(id, java_identifier.clone());
                        }
                    }
                }
            }
        }

        id_to_identifier
    }

    /// Register Bedrock blocks from block_palette NBT files
    ///
    /// This function:
    /// 1. Loads the Bedrock block palette (all valid block states)
    /// 2. Builds a lookup map from (name + states) -> runtime ID
    /// 3. For each Java block state, builds the corresponding Bedrock tag and finds its runtime ID
    fn register_bedrock_blocks() {
        // Get the blocks.nbt data
        let blocks_nbt_data = match BLOCKS_NBT.get() {
            Some(data) => data.read().clone(),
            None => {
                tracing::error!("blocks.nbt data not loaded - call register_java_blocks first");
                return;
            }
        };

        // Protocol version to palette file mapping
        let palette_versions = vec![
            ("1_21_110", DEFAULT_BEDROCK_PROTOCOL),
        ];

        for (version_str, protocol_version) in palette_versions {
            let palette_path = format!("resources/bedrock/block_palette.{}.nbt", version_str);

            // Load palette using valence_nbt for proper state handling
            let palette_nbt = match Self::load_gzip_nbt_valence(&palette_path) {
                Ok(nbt) => nbt,
                Err(e) => {
                    tracing::error!("Failed to load {}: {}", palette_path, e);
                    continue;
                }
            };

            // Extract blocks list from palette
            let blocks_list = match palette_nbt.get("blocks") {
                Some(vnbt::Value::List(vnbt::List::Compound(list))) => list,
                _ => {
                    tracing::error!("{} missing blocks compound list", palette_path);
                    continue;
                }
            };

            // Build a lookup map: (name, states_string) -> runtime_id
            // We convert states compound to a sorted string for hashing
            let mut state_to_runtime_id: HashMap<(String, String), i32> = HashMap::new();
            let mut bedrock_blocks: Vec<BedrockBlock> = Vec::with_capacity(blocks_list.len());
            let mut name_to_first_runtime_id: HashMap<String, i32> = HashMap::new();

            for (runtime_id, block_entry) in blocks_list.iter().enumerate() {
                let name = block_entry
                    .get("name")
                    .and_then(|v| match v {
                        vnbt::Value::String(s) => Some(s.clone()),
                        _ => None,
                    })
                    .unwrap_or_else(|| "minecraft:air".to_string());

                // Get states compound and convert to string for hashing
                let states_str = block_entry
                    .get("states")
                    .and_then(|v| match v {
                        vnbt::Value::Compound(c) => Some(Self::compound_to_state_string(c)),
                        _ => None,
                    })
                    .unwrap_or_default();

                // Store in lookup map
                state_to_runtime_id.insert((name.clone(), states_str), runtime_id as i32);

                // Track first occurrence of each block name (for fallback)
                name_to_first_runtime_id.entry(name.clone()).or_insert(runtime_id as i32);

                bedrock_blocks.push(BedrockBlock {
                    runtime_id: runtime_id as i32,
                    identifier: name,
                    waterlogged: false,
                });
            }

            // Get air and water runtime IDs
            let air_runtime_id = name_to_first_runtime_id
                .get("minecraft:air")
                .copied()
                .unwrap_or(0);
            let water_runtime_id = name_to_first_runtime_id
                .get("minecraft:water")
                .copied()
                .unwrap_or(0);

            let air_block = bedrock_blocks
                .get(air_runtime_id as usize)
                .cloned()
                .unwrap_or_default();

            // Now map each Java block state to Bedrock
            let java_block_count = blocks_nbt_data.len();
            let mut java_to_bedrock: Vec<BedrockBlock> = Vec::with_capacity(java_block_count);
            let mut blocks_map: HashMap<i32, BlockMapping> = HashMap::new();
            let mut bedrock_to_java: HashMap<i32, i32> = HashMap::new();
            let mut java_id_to_identifier: HashMap<String, i32> = HashMap::new();

            for (java_runtime_id, nbt_entry) in blocks_nbt_data.iter().enumerate() {
                // Get bedrock_identifier override from NBT, or fall back to Java identifier from items.json
                // Blocks without an explicit bedrock_identifier use the same identifier as Java
                let bedrock_identifier = nbt_entry
                    .get("bedrock_identifier")
                    .and_then(|v| match v {
                        vnbt::Value::String(s) => Some(format!("minecraft:{}", s)),
                        _ => None,
                    });

                // Get state compound and convert to string for lookup
                let state_str = nbt_entry
                    .get("state")
                    .and_then(|v| match v {
                        vnbt::Value::Compound(c) => Some(Self::compound_to_state_string(c)),
                        _ => None,
                    })
                    .unwrap_or_default();

                // Get the Java block identifier from items.json if no bedrock_identifier override
                let java_id_map = JAVA_ID_TO_IDENTIFIER
                    .get()
                    .map(|m| m.read());

                let effective_identifier = bedrock_identifier.clone().or_else(|| {
                    // No bedrock_identifier override - use Java identifier from items.json
                    java_id_map
                        .as_ref()
                        .and_then(|map| map.get(&(java_runtime_id as i32)).cloned())
                });

                // Try to find the Bedrock runtime ID
                let bedrock_runtime_id = if let Some(ref identifier) = effective_identifier {
                    // Look up with states
                    state_to_runtime_id
                        .get(&(identifier.clone(), state_str))
                        .copied()
                        .or_else(|| {
                            // Fallback: try just the identifier without specific states
                            name_to_first_runtime_id.get(identifier).copied()
                        })
                        .unwrap_or(air_runtime_id)
                } else {
                    // Unknown block - default to air
                    air_runtime_id
                };

                let bedrock_block = bedrock_blocks
                    .get(bedrock_runtime_id as usize)
                    .cloned()
                    .unwrap_or_else(|| air_block.clone());

                java_to_bedrock.push(bedrock_block.clone());

                // Detect waterlogged state from Java block state properties
                let waterlogged = nbt_entry
                    .get("state")
                    .and_then(|v| match v {
                        vnbt::Value::Compound(c) => c.get("waterlogged"),
                        _ => None,
                    })
                    .map(|v| match v {
                        vnbt::Value::Byte(1) => true,
                        vnbt::Value::String(s) => s == "true",
                        _ => false,
                    })
                    .unwrap_or(false);

                // Create block mapping - use effective_identifier (from NBT override or items.json)
                let identifier = effective_identifier.clone().unwrap_or_else(|| bedrock_block.identifier.clone());
                let mapping = BlockMapping {
                    java_id: java_runtime_id as i32,
                    bedrock_runtime_id,
                    identifier: identifier.clone(),
                    waterlogged,
                };

                blocks_map.insert(java_runtime_id as i32, mapping);

                // Register waterlogged state if detected
                if waterlogged {
                    BlockRegistries::waterlogged_states().insert(java_runtime_id as i32, true);
                }

                // Detect water/lava level from block state properties
                // The "level" property is an integer 0-15 where:
                // - 0 = source block
                // - 1-7 = flowing levels
                // - 8-15 = falling variants (8 = falling source, 9-15 = falling flow)
                if let Some(ref id) = effective_identifier {
                    let is_water = id.ends_with(":water");
                    let is_lava = id.ends_with(":lava");

                    if is_water || is_lava {
                        let level = nbt_entry
                            .get("state")
                            .and_then(|v| match v {
                                vnbt::Value::Compound(c) => c.get("level"),
                                _ => None,
                            })
                            .and_then(|v| match v {
                                vnbt::Value::Int(i) => Some(*i),
                                vnbt::Value::Byte(b) => Some(*b as i32),
                                vnbt::Value::Short(s) => Some(*s as i32),
                                vnbt::Value::String(s) => s.parse::<i32>().ok(),
                                _ => None,
                            })
                            .unwrap_or(0); // Default to source level if not specified

                        if is_water {
                            BlockRegistries::water_levels().insert(java_runtime_id as i32, level);
                        } else {
                            BlockRegistries::lava_levels().insert(java_runtime_id as i32, level);
                        }
                    }
                }

                // Build reverse mapping (first Java ID wins)
                bedrock_to_java.entry(bedrock_runtime_id).or_insert(java_runtime_id as i32);

                // Track identifier to Java ID
                java_id_to_identifier.entry(identifier).or_insert(java_runtime_id as i32);
            }

            // Update registries
            BlockRegistries::java_identifier_to_id().set_data(java_id_to_identifier);
            BlockRegistries::java_blocks().set_data(blocks_map.clone());

            // Create BlockMappings
            let block_mappings = BlockMappings {
                java_to_bedrock,
                bedrock_air: air_block,
                bedrock_water_id: water_runtime_id,
                bedrock_block_count: bedrock_blocks.len(),
                blocks: blocks_map,
                bedrock_to_java,
            };

            BlockRegistries::blocks().register(protocol_version, block_mappings);

            tracing::info!(
                "Loaded {} Bedrock block states, mapped {} Java block states for protocol {}",
                bedrock_blocks.len(),
                java_block_count,
                protocol_version
            );
        }
    }

    /// Load a GZIP-compressed NBT file using valence_nbt
    fn load_gzip_nbt_valence(path: &str) -> Result<vnbt::Compound, String> {
        // Get the path relative to the crate root
        let manifest_dir = env!("CARGO_MANIFEST_DIR");
        let full_path = std::path::Path::new(manifest_dir)
            .parent()
            .and_then(|p| p.parent())
            .map(|p| p.join(path))
            .ok_or_else(|| "Failed to construct path".to_string())?;

        // Read the file
        let file = std::fs::File::open(&full_path)
            .map_err(|e| format!("Failed to open {}: {}", full_path.display(), e))?;

        // Decompress GZIP
        let mut decoder = GzDecoder::new(file);
        let mut decompressed = Vec::new();
        decoder.read_to_end(&mut decompressed)
            .map_err(|e| format!("Failed to decompress {}: {}", full_path.display(), e))?;

        // Parse NBT using valence_nbt (Java format = big endian)
        let (compound, _name): (vnbt::Compound, _) = vnbt::from_binary(&mut decompressed.as_slice())
            .map_err(|e| format!("Failed to parse NBT from {}: {:?}", full_path.display(), e))?;

        Ok(compound)
    }

    /// Convert a valence_nbt Compound to a deterministic string representation for hashing
    ///
    /// This creates a sorted key=value representation that can be used as a HashMap key.
    /// Block states in Minecraft are simple key-value pairs, so this works well.
    fn compound_to_state_string(compound: &vnbt::Compound) -> String {
        use std::collections::BTreeMap;

        // Collect state key-value pairs into a sorted map
        let mut state_map: BTreeMap<&str, String> = BTreeMap::new();

        for (key, value) in compound.iter() {
            let value_str = match value {
                vnbt::Value::String(s) => s.clone(),
                vnbt::Value::Byte(b) => b.to_string(),
                vnbt::Value::Short(s) => s.to_string(),
                vnbt::Value::Int(i) => i.to_string(),
                vnbt::Value::Long(l) => l.to_string(),
                vnbt::Value::Float(f) => f.to_string(),
                vnbt::Value::Double(d) => d.to_string(),
                _ => continue, // Skip complex types
            };
            state_map.insert(key.as_str(), value_str);
        }

        // Build a deterministic string: "key1=val1,key2=val2,..."
        state_map
            .iter()
            .map(|(k, v)| format!("{}={}", k, v))
            .collect::<Vec<_>>()
            .join(",")
    }

    /// Load a GZIP-compressed NBT file using nbtx
    #[allow(dead_code)]
    fn load_gzip_nbt(path: &str) -> Result<Value, String> {
        // Get the path relative to the crate root
        let manifest_dir = env!("CARGO_MANIFEST_DIR");
        let full_path = std::path::Path::new(manifest_dir)
            .parent()  // geyserite-core/
            .and_then(|p| p.parent())  // crates/
            .map(|p| p.join(path))
            .ok_or_else(|| "Failed to construct path".to_string())?;

        // Read the file
        let file = std::fs::File::open(&full_path)
            .map_err(|e| format!("Failed to open {}: {}", full_path.display(), e))?;

        // Decompress GZIP
        let mut decoder = GzDecoder::new(file);
        let mut decompressed = Vec::new();
        decoder.read_to_end(&mut decompressed)
            .map_err(|e| format!("Failed to decompress {}: {}", full_path.display(), e))?;

        // Parse NBT (big endian for Java-format NBT files)
        let value: Value = from_be_bytes(&mut decompressed.as_slice())
            .map_err(|e| format!("Failed to parse NBT from {}: {:?}", full_path.display(), e))?;

        Ok(value)
    }

    /// Load a GZIP-compressed NBT file with little-endian format (for Bedrock)
    #[allow(dead_code)]
    fn load_gzip_nbt_le(path: &str) -> Result<Value, String> {
        use nbtx::from_le_bytes;

        // Get the path relative to the crate root
        let manifest_dir = env!("CARGO_MANIFEST_DIR");
        let full_path = std::path::Path::new(manifest_dir)
            .parent()
            .and_then(|p| p.parent())
            .map(|p| p.join(path))
            .ok_or_else(|| "Failed to construct path".to_string())?;

        // Read the file
        let file = std::fs::File::open(&full_path)
            .map_err(|e| format!("Failed to open {}: {}", full_path.display(), e))?;

        // Decompress GZIP
        let mut decoder = GzDecoder::new(file);
        let mut decompressed = Vec::new();
        decoder.read_to_end(&mut decompressed)
            .map_err(|e| format!("Failed to decompress {}: {}", full_path.display(), e))?;

        // Parse NBT (little endian for Bedrock)
        let value: Value = from_le_bytes(&mut decompressed.as_slice())
            .map_err(|e| format!("Failed to parse NBT from {}: {:?}", full_path.display(), e))?;

        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_load_blocks_nbt() {
        // This test requires the resource files to be present
        let result = BlockRegistryPopulator::load_gzip_nbt("resources/mappings/blocks.nbt");
        if result.is_ok() {
            let nbt = result.unwrap();
            assert!(matches!(nbt, Value::Compound(_)));

            // Check that bedrock_mappings list exists
            if let Value::Compound(root) = nbt {
                assert!(root.contains_key("bedrock_mappings"));
                if let Some(Value::List(list)) = root.get("bedrock_mappings") {
                    println!("Found {} Java block state mappings", list.len());
                    assert!(list.len() > 1000, "Expected at least 1000 block states");
                }
            }
        } else {
            println!("Note: blocks.nbt not found, skipping test");
        }
    }

    #[test]
    fn test_load_block_palette() {
        let result = BlockRegistryPopulator::load_gzip_nbt("resources/bedrock/block_palette.1_21_110.nbt");
        if result.is_ok() {
            let nbt = result.unwrap();
            assert!(matches!(nbt, Value::Compound(_)));

            // Check that blocks list exists
            if let Value::Compound(root) = nbt {
                assert!(root.contains_key("blocks"));
                if let Some(Value::List(list)) = root.get("blocks") {
                    println!("Found {} Bedrock block states", list.len());
                    assert!(list.len() > 1000, "Expected at least 1000 Bedrock block states");
                }
            }
        } else {
            println!("Note: block_palette.nbt not found, skipping test");
        }
    }

    #[test]
    fn test_full_block_registry_population() {
        // Initialize the registries
        BlockRegistryPopulator::load_all();

        // Check Java blocks were loaded
        let java_blocks_count = BlockRegistries::java_blocks().len();
        println!("Loaded {} Java block mappings", java_blocks_count);

        // Check Bedrock blocks were loaded
        if let Some(mappings) = BlockRegistries::get_default_mappings() {
            println!("Loaded {} Bedrock block states", mappings.bedrock_block_count);
            println!("Air runtime ID: {}", mappings.bedrock_air.runtime_id);
            println!("Water runtime ID: {}", mappings.bedrock_water_id);

            // Test a few known blocks
            let stone_bedrock = mappings.get_bedrock_block(1);
            println!("Java ID 1 -> Bedrock: {}", stone_bedrock.identifier);
        }
    }

    #[test]
    fn test_valence_nbt_parsing() {
        // Test parsing with valence_nbt
        let result = BlockRegistryPopulator::load_gzip_nbt_valence("resources/mappings/blocks.nbt");
        match result {
            Ok(compound) => {
                println!("Valence NBT root keys: {:?}", compound.keys().collect::<Vec<_>>());

                if let Some(vnbt::Value::List(vnbt::List::Compound(list))) = compound.get("bedrock_mappings") {
                    println!("Total entries: {}", list.len());

                    // Count empty vs non-empty
                    let mut with_identifier = 0;
                    let mut with_state = 0;
                    let mut empty = 0;

                    for entry in list.iter() {
                        if entry.is_empty() {
                            empty += 1;
                        } else {
                            if entry.contains_key("bedrock_identifier") {
                                with_identifier += 1;
                            }
                            if entry.contains_key("state") {
                                with_state += 1;
                            }
                        }
                    }

                    println!("Empty: {}, With bedrock_identifier: {}, With state: {}", empty, with_identifier, with_state);

                    // Print first 10 non-empty entries
                    let mut printed = 0;
                    for (i, entry) in list.iter().enumerate() {
                        if !entry.is_empty() && printed < 10 {
                            println!("\n--- Entry {} ---", i);
                            for (k, v) in entry.iter() {
                                println!("  {}: {:?}", k, v);
                            }
                            printed += 1;
                        }
                    }
                } else {
                    println!("bedrock_mappings not found or wrong type");
                }
            }
            Err(e) => println!("Valence NBT parsing failed: {}", e),
        }
    }

    #[test]
    fn test_inspect_nbt_structure() {
        // Print the first few entries to understand the NBT structure
        let blocks_nbt = BlockRegistryPopulator::load_gzip_nbt("resources/mappings/blocks.nbt").unwrap();

        if let Value::Compound(root) = &blocks_nbt {
            println!("Root keys: {:?}", root.keys().collect::<Vec<_>>());

            if let Some(Value::List(list)) = root.get("bedrock_mappings") {
                println!("Total entries: {}", list.len());

                // Count empty vs non-empty compounds
                let mut empty_count = 0;
                let mut non_empty_count = 0;
                let mut first_non_empty_idx = None;

                for (i, entry) in list.iter().enumerate() {
                    if let Value::Compound(c) = entry {
                        if c.is_empty() {
                            empty_count += 1;
                        } else {
                            non_empty_count += 1;
                            if first_non_empty_idx.is_none() {
                                first_non_empty_idx = Some(i);
                            }
                        }
                    }
                }

                println!("Empty compounds: {}, Non-empty: {}", empty_count, non_empty_count);

                if let Some(idx) = first_non_empty_idx {
                    println!("\nFirst non-empty entry at index {}:", idx);
                    if let Value::Compound(c) = &list[idx] {
                        for (k, v) in c.iter() {
                            println!("  {}: {:?}", k, v);
                        }
                    }
                }

                // Print first 5 entries
                for (i, entry) in list.iter().take(5).enumerate() {
                    println!("\n--- Java block state {} ---", i);
                    if let Value::Compound(block) = entry {
                        if block.is_empty() {
                            println!("  (empty compound)");
                        } else {
                            for (key, value) in block.iter() {
                                println!("  {}: {:?}", key, value);
                            }
                        }
                    }
                }
            }
        }

        // Also check Bedrock palette structure
        let palette_nbt = BlockRegistryPopulator::load_gzip_nbt("resources/bedrock/block_palette.1_21_110.nbt").unwrap();

        if let Value::Compound(root) = &palette_nbt {
            println!("\n\nBedrock palette root keys: {:?}", root.keys().collect::<Vec<_>>());

            if let Some(Value::List(list)) = root.get("blocks") {
                // Print first 5 entries
                for (i, entry) in list.iter().take(5).enumerate() {
                    println!("\n--- Bedrock block state {} ---", i);
                    if let Value::Compound(block) = entry {
                        for (key, value) in block.iter() {
                            // Truncate long values
                            let val_str = format!("{:?}", value);
                            if val_str.len() > 100 {
                                println!("  {}: {}...", key, &val_str[..100]);
                            } else {
                                println!("  {}: {}", key, val_str);
                            }
                        }
                    }
                }
            }
        }
    }
}
