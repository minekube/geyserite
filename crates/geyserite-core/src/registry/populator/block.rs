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

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::io::Read;
use std::sync::Arc;

use flate2::read::GzDecoder;
#[cfg(test)]
use nbtx::{from_be_bytes, Value};
use parking_lot::Mutex;
use valence_nbt as vnbt;

use crate::level::block::java_block::JavaBlock;
use crate::level::block::types::BlockState;
use crate::level::physics::BoundingBox;
use crate::registry::block::BlockRegistries;
use crate::registry::populator::custom_block_registry_populator::{
    CustomBlockRegistryPopulator, START_OFFSET, Stage as CustomBlockStage,
};
use crate::registry::populator::conversion;
use crate::translator::collision::BlockCollision;
use crate::registry::types::{
    BedrockBlock, BedrockBlockStateValue, BedrockBlockStates, BlockMappings,
};

/// What blocks.nbt says about the Java block states, until the Bedrock blocks are registered
static BLOCKS_NBT: Mutex<Vec<vnbt::Compound>> = Mutex::new(Vec::new());

/// One Bedrock block palette and its protocol-specific Java-to-Bedrock remapper.
///
/// Ported from `BlockRegistryPopulator.registerBedrockBlocks()` at Geyser fac896ef3.
#[derive(Clone, Copy)]
struct PaletteVersion {
    resource_version: &'static str,
    protocol_version: i32,
    remapper: BlockStateRemapper,
}

type BlockStateRemapper = fn(&str, String) -> (String, String);

const BEDROCK_V924: i32 = 924;
const BEDROCK_V944: i32 = 944;
const BEDROCK_V975: i32 = 975;
const BEDROCK_V1001: i32 = 1001;
const BEDROCK_V2168: i32 = 2168;
const BEDROCK_V2169: i32 = 2169;
const BEDROCK_V2193: i32 = 2193;
const BEDROCK_V2225: i32 = 2225;
const BEDROCK_V2259: i32 = 2259;

/// Every Bedrock palette, the oldest first. 26.45 has the one of 26.40.
const PALETTE_VERSIONS: [PaletteVersion; 9] = [
    PaletteVersion {
        resource_version: "26_0",
        protocol_version: BEDROCK_V924,
        remapper: BlockRegistryPopulator::golden_dandelion_remap,
    },
    PaletteVersion {
        resource_version: "26_10",
        protocol_version: BEDROCK_V944,
        remapper: BlockRegistryPopulator::chaos_cubed_remap,
    },
    PaletteVersion {
        resource_version: "26_20",
        protocol_version: BEDROCK_V975,
        remapper: BlockRegistryPopulator::chaos_cubed_remap,
    },
    PaletteVersion {
        resource_version: "26_30",
        protocol_version: BEDROCK_V1001,
        remapper: BlockRegistryPopulator::remap_to_26_40,
    },
    PaletteVersion {
        resource_version: "26_40",
        protocol_version: BEDROCK_V2168,
        remapper: BlockRegistryPopulator::remap_to_26_40,
    },
    PaletteVersion {
        resource_version: "26_40",
        protocol_version: BEDROCK_V2169,
        remapper: BlockRegistryPopulator::remap_to_26_40,
    },
    PaletteVersion {
        resource_version: "26_50",
        protocol_version: BEDROCK_V2193,
        remapper: |block, states| (block.to_owned(), conversion::to_26_50(block, states)),
    },
    PaletteVersion {
        resource_version: "26_60",
        protocol_version: BEDROCK_V2225,
        remapper: |block, states| (block.to_owned(), conversion::to_26_60(block, states)),
    },
    PaletteVersion {
        resource_version: "26_70",
        protocol_version: BEDROCK_V2259,
        remapper: |block, states| (block.to_owned(), states),
    },
];

/// Java's `ChaosCubedConverter.BLOCK_MAPPINGS`.
///
/// The 26.0 palette reaches this through `GoldenDandelionConverter`, which delegates to
/// `ChaosCubedConverter` after handling golden dandelions. The 26.10 and 26.20 palettes use
/// this remapper directly; 26.30 has these blocks itself.
const CHAOS_CUBED_BLOCK_MAPPINGS: &[(&str, &str)] = &[
    ("minecraft:potent_sulfur", "minecraft:yellow_concrete"),
    ("minecraft:sulfur_spike", "minecraft:pointed_dripstone"),
    ("minecraft:sulfur", "minecraft:yellow_concrete"),
    ("minecraft:sulfur_slab", "minecraft:bamboo_slab"),
    (
        "minecraft:sulfur_double_slab",
        "minecraft:bamboo_double_slab",
    ),
    ("minecraft:sulfur_stairs", "minecraft:bamboo_stairs"),
    ("minecraft:sulfur_wall", "minecraft:end_stone_brick_wall"),
    ("minecraft:polished_sulfur", "minecraft:yellow_concrete"),
    ("minecraft:polished_sulfur_slab", "minecraft:bamboo_slab"),
    (
        "minecraft:polished_sulfur_double_slab",
        "minecraft:bamboo_double_slab",
    ),
    (
        "minecraft:polished_sulfur_stairs",
        "minecraft:bamboo_stairs",
    ),
    (
        "minecraft:polished_sulfur_wall",
        "minecraft:end_stone_brick_wall",
    ),
    ("minecraft:sulfur_bricks", "minecraft:yellow_concrete"),
    ("minecraft:sulfur_brick_slab", "minecraft:bamboo_slab"),
    (
        "minecraft:sulfur_brick_double_slab",
        "minecraft:bamboo_double_slab",
    ),
    ("minecraft:sulfur_brick_stairs", "minecraft:bamboo_stairs"),
    (
        "minecraft:sulfur_brick_wall",
        "minecraft:end_stone_brick_wall",
    ),
    ("minecraft:chiseled_sulfur", "minecraft:yellow_concrete"),
    ("minecraft:cinnabar", "minecraft:red_concrete"),
    ("minecraft:cinnabar_slab", "minecraft:mangrove_slab"),
    (
        "minecraft:cinnabar_double_slab",
        "minecraft:mangrove_double_slab",
    ),
    ("minecraft:cinnabar_stairs", "minecraft:mangrove_stairs"),
    ("minecraft:cinnabar_wall", "minecraft:red_nether_brick_wall"),
    ("minecraft:polished_cinnabar", "minecraft:red_concrete"),
    (
        "minecraft:polished_cinnabar_slab",
        "minecraft:mangrove_slab",
    ),
    (
        "minecraft:polished_cinnabar_double_slab",
        "minecraft:mangrove_double_slab",
    ),
    (
        "minecraft:polished_cinnabar_stairs",
        "minecraft:mangrove_stairs",
    ),
    (
        "minecraft:polished_cinnabar_wall",
        "minecraft:red_nether_brick_wall",
    ),
    ("minecraft:cinnabar_bricks", "minecraft:red_concrete"),
    ("minecraft:cinnabar_brick_slab", "minecraft:mangrove_slab"),
    (
        "minecraft:cinnabar_brick_double_slab",
        "minecraft:mangrove_double_slab",
    ),
    (
        "minecraft:cinnabar_brick_stairs",
        "minecraft:mangrove_stairs",
    ),
    (
        "minecraft:cinnabar_brick_wall",
        "minecraft:red_nether_brick_wall",
    ),
    ("minecraft:chiseled_cinnabar", "minecraft:red_concrete"),
];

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
        CustomBlockRegistryPopulator::populate(CustomBlockStage::Definition);
        Self::populate(Stage::InitJava);
        // Java loads collision/shape registries after Java block states and before custom block
        // registration. Collision geometry is required by movement correction and by the 26.2
        // teleport-position adjustment for Bedrock's taller chest collision.
        Self::load_collisions();
        Self::load_shapes();
        CustomBlockRegistryPopulator::populate(CustomBlockStage::NonVanillaRegistration);
        CustomBlockRegistryPopulator::populate(CustomBlockStage::VanillaRegistration);
        CustomBlockRegistryPopulator::populate(CustomBlockStage::CustomRegistration);
        Self::populate(Stage::InitBedrock);
        Self::populate(Stage::PostInit);
    }

    /// The boxes every block state has in a file of the mappings, and at which place in it they are
    fn load_boxes(name: &str) -> Result<Vec<(i32, Arc<[BoundingBox]>)>, String> {
        let file = Self::load_gzip_nbt_valence(&format!("resources/mappings/{name}"))?;
        let (indices, shapes) = Self::parse_shapes(&file)?;
        indices
            .into_iter()
            .map(|index| match shapes.get(index as usize) {
                Some(boxes) => Ok((index, boxes.clone())),
                None => Err(format!("there is no shape {index}")),
            })
            .collect()
    }

    /// Ported from: org/geysermc/geyser/registry/loader/CollisionRegistryLoader.java
    fn load_collisions() {
        let states = match Self::load_boxes("collisions.nbt") {
            Ok(states) => states,
            Err(error) => return tracing::error!("Failed to load collisions.nbt: {error}"),
        };
        let collisions: HashMap<_, _> = (0..)
            .zip(&states)
            .filter_map(|(java_id, (index, boxes))| {
                // The mappings put the full block there
                let is_solid = *index == 1;
                let state = BlockState::from_java_id(java_id);
                Some((java_id, BlockCollision::for_state(state, boxes, is_solid)?))
            })
            .collect();
        tracing::debug!("Loaded {} Java block collision mappings", collisions.len());
        BlockRegistries::collisions().set_data(collisions);
    }

    /// Ported from: org/geysermc/geyser/registry/loader/BlockShapeRegistryLoader.java
    fn load_shapes() {
        match Self::load_boxes("block_shapes.nbt") {
            Ok(states) => {
                let shapes = states.into_iter().map(|(_, boxes)| boxes).collect();
                let _ = BlockRegistries::shapes().set(shapes);
            }
            Err(error) => tracing::error!("Failed to load block_shapes.nbt: {error}"),
        }
    }

    fn parse_shapes(file: &vnbt::Compound) -> Result<(Vec<i32>, Vec<Arc<[BoundingBox]>>), String> {
        let Some(vnbt::Value::IntArray(indices)) = file.get("indices") else {
            return Err("missing indices int array".to_string());
        };
        let Some(vnbt::Value::List(vnbt::List::List(shapes))) = file.get("shapes") else {
            return Err("missing shapes list".to_string());
        };
        let parse_box = |values: &vnbt::List| match values {
            vnbt::List::Double(values) => match values[..] {
                [x, y, z, width, height, depth] => {
                    Some(BoundingBox::new(x, y, z, width, height, depth))
                }
                _ => None,
            },
            _ => None,
        };
        let shapes = shapes.iter().enumerate().map(|(index, shape)| {
            let boxes: Option<Vec<_>> = match shape {
                vnbt::List::List(boxes) => boxes.iter().map(parse_box).collect(),
                // Blocks without a box have a list without a type
                vnbt::List::End => Some(Vec::new()),
                _ => None,
            };
            let mut boxes = boxes.ok_or_else(|| format!("shape {index} is not a list of boxes"))?;
            // Java sorts by the lowest middle Y to keep correction deterministic.
            boxes.sort_by(|left, right| left.middle_y().total_cmp(&right.middle_y()));
            Ok(boxes.into())
        });
        Ok((indices.clone(), shapes.collect::<Result<_, String>>()?))
    }

    /// Register Java blocks from mappings/blocks.nbt and items.json
    ///
    /// Uses valence_nbt which correctly parses the Geyser NBT format.
    /// Stores the NBT data globally for use during Bedrock registration.
    fn register_java_blocks() {
        // Load blocks.nbt using valence_nbt
        let mut blocks_nbt = match Self::load_gzip_nbt_valence("resources/mappings/blocks.nbt") {
            Ok(nbt) => nbt,
            Err(e) => {
                tracing::error!("Failed to load blocks.nbt: {}", e);
                return;
            }
        };

        // Extract bedrock_mappings list. `Compound` is IndexMap-backed and each of the
        // ~29k block-state sub-compounds carries real per-node overhead, so this list is
        // tens of MB - take ownership via `remove` instead of `get().clone()` to avoid
        // briefly holding two full copies of it.
        let bedrock_mappings = match blocks_nbt.remove("bedrock_mappings") {
            Some(vnbt::Value::List(vnbt::List::Compound(list))) => list,
            _ => {
                tracing::error!("blocks.nbt missing bedrock_mappings compound list");
                return;
            }
        };

        let count = bedrock_mappings.len();

        *BLOCKS_NBT.lock() = bedrock_mappings;

        if JavaBlock::vanilla_states() != count {
            tracing::error!(
                "blocks.nbt has {} block states, but block_states.json has {}",
                count,
                JavaBlock::vanilla_states()
            );
        }
        Self::register_interactions();

        tracing::debug!(
            "Loaded {} Java block state mappings from blocks.nbt",
            count
        );

        Self::register_block_hardness();
    }

    /// Loads which blocks do something when they are clicked
    ///
    /// Ported from: the end of `BlockRegistryPopulator.registerJavaBlocks`
    fn register_interactions() {
        #[derive(serde::Deserialize)]
        struct Interactions {
            always_consumes: Vec<String>,
            requires_may_build: Vec<String>,
        }

        let interactions: Interactions = serde_json::from_str(&crate::resources::text("mappings/interactions.json"))
            .expect("the file is part of the binary");
        let ids = |states: Vec<String>| {
            states
                .iter()
                .filter_map(|state| {
                    let id = BlockState::by_identifier(state).map(|state| state.java_id());
                    if id.is_none() {
                        tracing::warn!("Unknown block state {state} in interactions.json");
                    }
                    id
                })
                .collect()
        };
        let _ = BlockRegistries::interactive().set(ids(interactions.always_consumes));
        let _ = BlockRegistries::interactive_may_build().set(ids(interactions.requires_may_build));
    }

    /// Load per-block destroy time / correct-tool-for-drops / block-registry-ID data into
    /// `crate::level::block`'s block registry.
    ///
    /// Ported from: org/geysermc/geyser/level/block/Blocks.java (via
    /// `resources/mappings/block_hardness.json`, extracted from that exact file by
    /// `tools/extract_block_hardness.ts` - Blocks.java itself has no machine-readable form).
    fn register_block_hardness() {
        use crate::level::block::blocks::register_block;
        use crate::level::block::Block;

        let file_content = crate::resources::text("mappings/block_hardness.json");
        let data: serde_json::Value = match serde_json::from_str(&file_content) {
            Ok(v) => v,
            Err(e) => {
                tracing::error!("Failed to parse block_hardness.json: {}", e);
                return;
            }
        };

        let mut count = 0;
        if let serde_json::Value::Object(entries) = data {
            for (identifier, entry) in entries {
                let destroy_time = entry
                    .get("destroyTime")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0) as f32;
                let requires_correct_tool = entry
                    .get("requiresCorrectTool")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let java_id = entry
                    .get("javaId")
                    .and_then(|v| v.as_i64())
                    .map(|v| v as i32)
                    .unwrap_or(-1);

                // Blocks.java registers bare identifiers (e.g. "stone"); Java's `Key.key(...)`
                // auto-namespaces those to "minecraft:stone" - match that here so lookups by
                // the fully-qualified identifier (as used by `items.json`/`BlockState`) hit.
                let identifier = if identifier.contains(':') {
                    identifier
                } else {
                    format!("minecraft:{identifier}")
                };

                let mut block = Block::new(identifier);
                block.destroy_time = destroy_time;
                block.requires_correct_tool_for_drops = requires_correct_tool;
                block.java_id = java_id;
                register_block(block);
                count += 1;
            }
        }

        tracing::debug!("Loaded {} block hardness entries from block_hardness.json", count);
    }

    /// Whether Bedrock needs water in the second layer of this Java block state.
    ///
    /// Ported from: `BlockRegistryPopulator.registerBedrockBlocks()`'s `waterlogged`.
    fn is_waterlogged(state: BlockState) -> bool {
        state.is_true("waterlogged")
            || matches!(
                state.identifier(),
                Some(
                    "minecraft:bubble_column"
                        | "minecraft:kelp"
                        | "minecraft:kelp_plant"
                        | "minecraft:seagrass"
                        | "minecraft:tall_seagrass"
                )
            )
    }

    /// Register Bedrock blocks from block_palette NBT files
    ///
    /// This function:
    /// 1. Loads the Bedrock block palette (all valid block states)
    /// 2. Builds a lookup map from (name + states) -> runtime ID
    /// 3. For each Java block state, builds the corresponding Bedrock tag and finds its runtime ID
    fn register_bedrock_blocks() {
        // Nothing needs them after this, and they are tens of megabytes
        let blocks_nbt_data = std::mem::take(&mut *BLOCKS_NBT.lock());
        if blocks_nbt_data.is_empty() {
            tracing::error!("blocks.nbt data not loaded - call register_java_blocks first");
            return;
        }
        let non_vanilla_overrides = CustomBlockRegistryPopulator::non_vanilla_state_overrides();
        let mut shared_identifiers = HashSet::new();
        let mut shared_states = HashSet::new();

        let mut previous: Option<(&str, Arc<BlockMappings>)> = None;
        for palette_version in PALETTE_VERSIONS {
            if let Some((_, mappings)) =
                previous.as_ref().filter(|(version, _)| *version == palette_version.resource_version)
            {
                BlockRegistries::blocks().register(palette_version.protocol_version, mappings.clone());
                continue;
            }

            let palette_path = format!(
                "resources/bedrock/block_palette.{}.nbt",
                palette_version.resource_version
            );

            // Load palette using valence_nbt for proper state handling
            let mut palette_nbt = match Self::load_gzip_nbt_valence(&palette_path) {
                Ok(nbt) => nbt,
                Err(e) => {
                    tracing::error!("Failed to load {}: {}", palette_path, e);
                    continue;
                }
            };

            // Extract blocks list from palette
            let blocks_list = match palette_nbt.remove("blocks") {
                Some(vnbt::Value::List(vnbt::List::Compound(list))) => list,
                _ => {
                    tracing::error!("{} missing blocks compound list", palette_path);
                    continue;
                }
            };

            // Java appends custom block states and then FNV-sorts the complete palette before
            // calculating runtime IDs. Applying substitutions after this point would leave the
            // StartGame palette and chunk/block-update runtime IDs inconsistent.
            let custom_overrides = CustomBlockRegistryPopulator::vanilla_state_overrides();
            let mut palette_blocks = blocks_list;
            let custom_blocks = CustomBlockRegistryPopulator::registered_blocks();
            for custom_block in &custom_blocks {
                palette_blocks.extend(CustomBlockRegistryPopulator::custom_block_states(custom_block.as_ref()));
            }
            if !custom_blocks.is_empty() {
                palette_blocks.sort_by_key(|entry| {
                    let name = entry
                        .get("name")
                        .and_then(|value| match value {
                            vnbt::Value::String(name) => Some(name.as_str()),
                            _ => None,
                        })
                        .unwrap_or_default();
                    Self::fnv1_64(name.as_bytes())
                });
            }

            // Build a lookup map: (name, states_string) -> runtime_id
            // We convert states compound to a sorted string for hashing
            let mut state_to_runtime_id: HashMap<(String, String), i32> = HashMap::new();
            let mut bedrock_blocks: Vec<BedrockBlock> = Vec::with_capacity(palette_blocks.len());
            let mut name_to_first_runtime_id: HashMap<String, i32> = HashMap::new();

            for (runtime_id, block_entry) in palette_blocks.iter().enumerate() {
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
                name_to_first_runtime_id
                    .entry(name.clone())
                    .or_insert(runtime_id as i32);

                let states = block_entry
                    .get("states")
                    .and_then(|value| match value {
                        vnbt::Value::Compound(states) => Some(Self::bedrock_palette_states(states)),
                        _ => None,
                    })
                    .unwrap_or_default();
                bedrock_blocks.push(BedrockBlock {
                    runtime_id: runtime_id as i32,
                    identifier: share(&mut shared_identifiers, name.as_str().into()),
                    states: share(&mut shared_states, states),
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
            let moving_block_runtime_id = name_to_first_runtime_id
                .get("minecraft:moving_block")
                .copied()
                .unwrap_or(air_runtime_id);

            let air_block = bedrock_blocks
                .get(air_runtime_id as usize)
                .cloned()
                .unwrap_or_default();

            // Now map each Java block state to Bedrock
            let java_block_count = blocks_nbt_data.len();
            let mut java_to_bedrock: Vec<i32> = Vec::with_capacity(java_block_count);
            for (java_runtime_id, nbt_entry) in blocks_nbt_data.iter().enumerate() {
                // Get bedrock_identifier override from NBT, or fall back to Java identifier from items.json
                // Blocks without an explicit bedrock_identifier use the same identifier as Java
                let bedrock_identifier =
                    nbt_entry.get("bedrock_identifier").and_then(|v| match v {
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

                let java_state = BlockState::from_java_id(java_runtime_id as i32);
                let java_identifier = java_state.identifier();
                let effective_identifier =
                    bedrock_identifier.or_else(|| java_identifier.map(str::to_string));

                let (effective_identifier, state_str) = match effective_identifier {
                    Some(identifier) => {
                        let (identifier, states) =
                            (palette_version.remapper)(&identifier, state_str);
                        (Some(identifier), states)
                    }
                    None => (None, state_str),
                };

                // Try to find the Bedrock runtime ID
                let mut bedrock_runtime_id = if let Some(ref identifier) = effective_identifier {
                    let state = (identifier.clone(), state_str);
                    state_to_runtime_id.get(&state).copied().unwrap_or_else(|| {
                        tracing::error!(
                            "{} has no block {}[{}] for Java state {java_runtime_id}",
                            palette_path,
                            state.0,
                            state.1
                        );
                        name_to_first_runtime_id.get(identifier).copied().unwrap_or(air_runtime_id)
                    })
                } else {
                    // Unknown block - default to air
                    air_runtime_id
                };

                if let Some(custom_state) = custom_overrides.get(&(java_runtime_id as i32)) {
                    let custom_name = custom_state.block().identifier().to_string();
                    let custom_states = Self::custom_state_properties_string(custom_state.as_ref());
                    bedrock_runtime_id = state_to_runtime_id
                        .get(&(custom_name, custom_states))
                        .copied()
                        .unwrap_or_else(|| {
                            tracing::error!(java_runtime_id, "Custom block state was absent from the constructed Bedrock palette");
                            air_runtime_id
                        });
                }

                java_to_bedrock.push(bedrock_runtime_id);

                // Register waterlogged state if detected
                if Self::is_waterlogged(java_state) {
                    BlockRegistries::waterlogged_states().insert(java_runtime_id as i32, true);
                }

            }

            if let Some(last) = non_vanilla_overrides.iter().map(|(state, _)| state.java_id()).max() {
                // The IDs between them are air
                java_to_bedrock.resize(last as usize + 1, air_runtime_id);
            }
            for (java_state, custom_state) in &non_vanilla_overrides {
                let identifier = custom_state.block().identifier();
                let states = Self::custom_state_properties_string(custom_state.as_ref());
                let Some(runtime_id) = state_to_runtime_id.get(&(identifier.to_string(), states)) else {
                    tracing::warn!("Unable to find custom block for {identifier}");
                    continue;
                };
                java_to_bedrock[java_state.java_id() as usize] = *runtime_id;
                if java_state.waterlogged() {
                    BlockRegistries::waterlogged_states().insert(java_state.java_id(), true);
                }
            }

            let custom_identifiers: HashSet<_> =
                custom_blocks.iter().map(|block| block.identifier()).collect();
            let custom_states = state_to_runtime_id
                .iter()
                .filter(|((identifier, _), _)| custom_identifiers.contains(identifier.as_str()))
                .map(|(key, id)| (key.clone(), *id))
                .collect();

            let bedrock_block_count = bedrock_blocks.len();
            let block_mappings = BlockMappings {
                item_frames: item_frames(&bedrock_blocks),
                custom_states,
                java_to_bedrock,
                bedrock_air: air_block,
                bedrock_water_id: water_runtime_id,
                bedrock_moving_block: bedrock_blocks
                    .get(moving_block_runtime_id as usize)
                    .cloned()
                    .unwrap_or_default(),
                bedrock_blocks,
                custom_block_properties: Self::data_driven_blocks(&palette_version)
                    .into_iter()
                    .chain(CustomBlockRegistryPopulator::registered_blocks().iter().enumerate().map(
                        |(block_id, block)| {
                            let properties = CustomBlockRegistryPopulator::block_property_data(
                                block.as_ref(),
                                START_OFFSET + block_id as i32,
                                palette_version.protocol_version,
                            );
                            (block.identifier().to_string(), Self::serialize_network_compound(&properties))
                        },
                    ))
                    .collect(),
            };

            let block_mappings = Arc::new(block_mappings);
            BlockRegistries::blocks().register(palette_version.protocol_version, block_mappings.clone());
            previous = Some((palette_version.resource_version, block_mappings));

            tracing::debug!(
                "Loaded {} Bedrock block states, mapped {} Java block states for protocol {}",
                bedrock_block_count,
                java_block_count,
                palette_version.protocol_version
            );
        }
    }

    fn remap_to_26_40(identifier: &str, states: String) -> (String, String) {
        (identifier.to_owned(), conversion::to_26_40(identifier, states))
    }

    /// The vanilla blocks a client has to be told about, since 26.50 it doesn't know them itself.
    fn data_driven_blocks(palette_version: &PaletteVersion) -> Vec<(String, Vec<u8>)> {
        if palette_version.protocol_version < BEDROCK_V2193 {
            return Vec::new();
        }
        let path = format!("resources/bedrock/data_driven_blocks.{}.nbt", palette_version.resource_version);
        let blocks = match Self::load_gzip_nbt_valence(&path) {
            Ok(blocks) => blocks,
            Err(e) => {
                tracing::error!("Failed to load {path}: {e}");
                return Vec::new();
            }
        };
        blocks
            .iter()
            .filter_map(|(name, properties)| match properties {
                vnbt::Value::Compound(properties) => {
                    Some((name.clone(), Self::serialize_network_compound(properties)))
                }
                _ => None,
            })
            .collect()
    }

    /// Port of `ChaosCubedConverter.convertBlock`. `potent_sulfur` is the one mapping whose
    /// fallback cannot retain states, matching Java's `withoutStates(replacement)` call.
    ///
    /// Ported from: org/geysermc/geyser/registry/populator/conversion/ChaosCubedConverter.java
    fn chaos_cubed_remap(identifier: &str, states: String) -> (String, String) {
        let states = conversion::to_26_40(identifier, states);
        let Some((_, replacement)) = CHAOS_CUBED_BLOCK_MAPPINGS
            .iter()
            .find(|(source, _)| *source == identifier)
        else {
            return (identifier.to_owned(), states);
        };

        let remapped_states = if identifier == "minecraft:potent_sulfur" {
            String::new()
        } else {
            states
        };
        ((*replacement).to_owned(), remapped_states)
    }

    /// Port of `GoldenDandelionConverter.convertBlock`, which delegates to Chaos Cubed for all
    /// other state names.
    ///
    /// Ported from: org/geysermc/geyser/registry/populator/conversion/GoldenDandelionConverter.java
    fn golden_dandelion_remap(identifier: &str, states: String) -> (String, String) {
        if identifier == "minecraft:golden_dandelion" {
            ("minecraft:dandelion".to_owned(), String::new())
        } else {
            Self::chaos_cubed_remap(identifier, states)
        }
    }

    /// Reconstructs each property's typed value from a `CustomBlockState`'s stringified
    /// `properties()` map, cross-referenced against its parent block's declared `PropertyType`
    /// schema. The `CustomBlockState` trait only exposes stringified values (`"true"`/`"false"`
    /// for booleans, matching Java's `CustomBlockState.property()` contract), but the Bedrock
    /// state-key and NBT-palette formats need the original typed value back - booleans as a
    /// `0`/`1` digit, not `"true"`/`"false"`, matching `compound_to_state_string`'s
    /// `Byte -> to_string()` handling.
    fn custom_state_typed_properties(
        state: &dyn geyserite_api::block::custom::CustomBlockState,
    ) -> Vec<(String, geyserite_api::block::custom::property::PropertyValue)> {
        use geyserite_api::block::custom::property::{PropertyType, PropertyValue};

        let schema = state.block().properties();
        let mut properties: Vec<_> = state
            .properties()
            .into_iter()
            .map(|(name, value_str)| {
                let property_type = schema.get(&name).map(|property| property.property_type());
                let value = match property_type {
                    Some(PropertyType::Boolean) => PropertyValue::Boolean((value_str == "true") as u8),
                    Some(PropertyType::Integer) => PropertyValue::Integer(value_str.parse().unwrap_or(0)),
                    _ => PropertyValue::String(value_str),
                };
                (name, value)
            })
            .collect();
        properties.sort_by(|(left, _), (right, _)| left.cmp(right));
        properties
    }

    pub(super) fn custom_state_properties_string(state: &dyn geyserite_api::block::custom::CustomBlockState) -> String {
        use geyserite_api::block::custom::property::PropertyValue;

        Self::custom_state_typed_properties(state)
            .into_iter()
            .map(|(name, value)| match value {
                PropertyValue::Boolean(value) => format!("{name}={value}"),
                PropertyValue::Integer(value) => format!("{name}={value}"),
                PropertyValue::String(value) => format!("{name}={value}"),
            })
            .collect::<Vec<_>>()
            .join(",")
    }

    /// Java's `fnv164` ordering used after custom states are appended. Despite its nearby
    /// comment calling it FNV-1a, the reference implementation multiplies before XORing.
    fn fnv1_64(bytes: &[u8]) -> u64 {
        const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
        const PRIME: u64 = 0x0000_0100_0000_01b3;
        bytes.iter().fold(OFFSET_BASIS, |hash, byte| hash.wrapping_mul(PRIME) ^ u64::from(*byte))
    }

    /// A GZIP-compressed file of `resources/`
    fn load_gzip(path: &str) -> Result<Vec<u8>, String> {
        let name = path.strip_prefix("resources/").unwrap_or(path);
        let file = crate::resources::read(name).ok_or_else(|| format!("There is no {path}"))?;
        let mut decompressed = Vec::new();
        GzDecoder::new(&*file)
            .read_to_end(&mut decompressed)
            .map_err(|e| format!("Failed to decompress {path}: {e}"))?;
        Ok(decompressed)
    }

    /// Load a GZIP-compressed NBT file using valence_nbt
    pub(crate) fn load_gzip_nbt_valence(path: &str) -> Result<vnbt::Compound, String> {
        let decompressed = Self::load_gzip(path)?;

        // Parse NBT using valence_nbt (Java format = big endian)
        let (compound, _name): (vnbt::Compound, _) =
            vnbt::from_binary(&mut decompressed.as_slice()).map_err(|e| {
                format!("Failed to parse NBT from {}: {:?}", path, e)
            })?;

        Ok(compound)
    }

    /// Convert a valence_nbt Compound to a deterministic string representation for hashing
    ///
    /// This creates a sorted key=value representation that can be used as a HashMap key.
    /// Block states in Minecraft are simple key-value pairs, so this works well.
    /// Retains the exact primitive state payload from one Bedrock palette
    /// entry. `PistonBlockEntity#buildMovingBlockTag` embeds this compound in
    /// its `movingBlock` field, so reducing it to an identifier/runtime ID is
    /// not sufficient.
    fn bedrock_palette_states(
        compound: &vnbt::Compound,
    ) -> Arc<BedrockBlockStates> {
        let mut states: Vec<_> = compound
            .iter()
            .filter_map(|(name, value)| {
                let value = match value {
                    vnbt::Value::Byte(value) => BedrockBlockStateValue::Byte(*value),
                    vnbt::Value::Short(value) => BedrockBlockStateValue::Short(*value),
                    vnbt::Value::Int(value) => BedrockBlockStateValue::Int(*value),
                    vnbt::Value::Long(value) => BedrockBlockStateValue::Long(*value),
                    vnbt::Value::String(value) => BedrockBlockStateValue::String(value.clone()),
                    // Bedrock palette block states are Java Edition's
                    // Byte/Int/String primitive state values. Preserve all
                    // representable variants and reject structural values;
                    // they cannot occur in a palette `states` compound.
                    _ => return None,
                };
                Some((name.clone(), value))
            })
            .collect();
        states.sort_unstable_by(|(left, _), (right, _)| left.cmp(right));
        states.into()
    }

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
    #[cfg(test)]
    fn load_gzip_nbt(path: &str) -> Result<Value, String> {
        // Big endian for Java-format NBT files
        from_be_bytes(&mut Self::load_gzip(path)?.as_slice())
            .map_err(|e| format!("Failed to parse NBT from {path}: {e:?}"))
    }

    /// Serializes one named compound in Bedrock's network-NBT form. StartGame block properties
    /// store a raw compound after their identifier rather than a palette list.
    pub(crate) fn serialize_network_compound(compound: &vnbt::Compound) -> Vec<u8> {
        let mut buf = Vec::new();
        buf.push(10); // TAG_Compound
        write_unsigned_varint_vec(&mut buf, 0); // empty root name
        Self::write_le_compound(&mut buf, compound);
        buf.push(0);
        buf
    }

    /// Write a valence_nbt Compound's contents (without the outer tag header) in network NBT format.
    /// Network NBT uses unsigned VarInt for string lengths instead of u16 LE.
    fn write_le_compound(buf: &mut Vec<u8>, compound: &vnbt::Compound) {
        for (key, value) in compound.iter() {
            let tag_type = Self::vnbt_tag_type(value);
            buf.push(tag_type);
            // Write name (network NBT: VarInt length)
            let name_bytes = key.as_bytes();
            write_unsigned_varint_vec(buf, name_bytes.len() as u32);
            buf.extend_from_slice(name_bytes);
            // Write value
            Self::write_le_value(buf, value);
        }
    }

    /// Write a valence_nbt Value in **network** NBT format (value only, no tag type or name).
    ///
    /// Network NBT (verified against `prismarine-nbt`'s `nbt-varint.json` schema, the exact
    /// format the e2e mock client decodes) uses zigzag32/zigzag64 VarInt for standalone
    /// `Int`/`Long` values (and `Int`/`Long`-typed list elements, which route through the same
    /// per-type switch as standalone fields), and zigzag32 VarInt for every list/array element
    /// count. `IntArray`/`LongArray` are the odd one out: their *count* is zigzag32 but their
    /// *elements* stay native fixed-width `i32`/`i64`. Only `Short`/`Float`/`Double`/`Byte` stay
    /// fixed-width throughout.
    fn write_le_value(buf: &mut Vec<u8>, value: &vnbt::Value) {
        match value {
            vnbt::Value::Byte(v) => buf.push(*v as u8),
            vnbt::Value::Short(v) => buf.extend_from_slice(&v.to_le_bytes()),
            vnbt::Value::Int(v) => write_zigzag32_varint_vec(buf, *v),
            vnbt::Value::Long(v) => write_zigzag64_varint_vec(buf, *v),
            vnbt::Value::Float(v) => buf.extend_from_slice(&v.to_le_bytes()),
            vnbt::Value::Double(v) => buf.extend_from_slice(&v.to_le_bytes()),
            vnbt::Value::ByteArray(arr) => {
                write_zigzag32_varint_vec(buf, arr.len() as i32);
                // valence_nbt ByteArray is Vec<i8>, reinterpret as u8
                for b in arr {
                    buf.push(*b as u8);
                }
            }
            vnbt::Value::String(s) => {
                let bytes = s.as_bytes();
                write_unsigned_varint_vec(buf, bytes.len() as u32);
                buf.extend_from_slice(bytes);
            }
            vnbt::Value::List(list) => {
                match list {
                    vnbt::List::End => {
                        buf.push(0); // TAG_End
                        write_zigzag32_varint_vec(buf, 0);
                    }
                    vnbt::List::Byte(items) => {
                        buf.push(1);
                        write_zigzag32_varint_vec(buf, items.len() as i32);
                        for v in items {
                            buf.push(*v as u8);
                        }
                    }
                    vnbt::List::Short(items) => {
                        buf.push(2);
                        write_zigzag32_varint_vec(buf, items.len() as i32);
                        for v in items {
                            buf.extend_from_slice(&v.to_le_bytes());
                        }
                    }
                    vnbt::List::Int(items) => {
                        buf.push(3);
                        write_zigzag32_varint_vec(buf, items.len() as i32);
                        for v in items {
                            write_zigzag32_varint_vec(buf, *v);
                        }
                    }
                    vnbt::List::Long(items) => {
                        buf.push(4);
                        write_zigzag32_varint_vec(buf, items.len() as i32);
                        for v in items {
                            write_zigzag64_varint_vec(buf, *v);
                        }
                    }
                    vnbt::List::Float(items) => {
                        buf.push(5);
                        write_zigzag32_varint_vec(buf, items.len() as i32);
                        for v in items {
                            buf.extend_from_slice(&v.to_le_bytes());
                        }
                    }
                    vnbt::List::Double(items) => {
                        buf.push(6);
                        write_zigzag32_varint_vec(buf, items.len() as i32);
                        for v in items {
                            buf.extend_from_slice(&v.to_le_bytes());
                        }
                    }
                    vnbt::List::String(items) => {
                        buf.push(8);
                        write_zigzag32_varint_vec(buf, items.len() as i32);
                        for s in items {
                            let bytes = s.as_bytes();
                            write_unsigned_varint_vec(buf, bytes.len() as u32);
                            buf.extend_from_slice(bytes);
                        }
                    }
                    vnbt::List::Compound(items) => {
                        buf.push(10);
                        write_zigzag32_varint_vec(buf, items.len() as i32);
                        for c in items {
                            Self::write_le_compound(buf, c);
                            buf.push(0); // End tag
                        }
                    }
                    vnbt::List::ByteArray(items) => {
                        buf.push(7);
                        write_zigzag32_varint_vec(buf, items.len() as i32);
                        for arr in items {
                            write_zigzag32_varint_vec(buf, arr.len() as i32);
                            for b in arr {
                                buf.push(*b as u8);
                            }
                        }
                    }
                    vnbt::List::IntArray(items) => {
                        buf.push(11);
                        write_zigzag32_varint_vec(buf, items.len() as i32);
                        for arr in items {
                            write_zigzag32_varint_vec(buf, arr.len() as i32);
                            for v in arr {
                                buf.extend_from_slice(&v.to_le_bytes());
                            }
                        }
                    }
                    vnbt::List::LongArray(items) => {
                        buf.push(12);
                        write_zigzag32_varint_vec(buf, items.len() as i32);
                        for arr in items {
                            write_zigzag32_varint_vec(buf, arr.len() as i32);
                            for v in arr {
                                buf.extend_from_slice(&v.to_le_bytes());
                            }
                        }
                    }
                    vnbt::List::List(_) => {
                        // Nested lists - rare, skip for block palette
                        buf.push(9);
                        write_zigzag32_varint_vec(buf, 0);
                    }
                }
            }
            vnbt::Value::Compound(c) => {
                Self::write_le_compound(buf, c);
                buf.push(0); // End tag
            }
            vnbt::Value::IntArray(arr) => {
                write_zigzag32_varint_vec(buf, arr.len() as i32);
                for v in arr {
                    buf.extend_from_slice(&v.to_le_bytes());
                }
            }
            vnbt::Value::LongArray(arr) => {
                write_zigzag32_varint_vec(buf, arr.len() as i32);
                for v in arr {
                    buf.extend_from_slice(&v.to_le_bytes());
                }
            }
        }
    }

    /// Get NBT tag type ID for a valence_nbt Value
    fn vnbt_tag_type(value: &vnbt::Value) -> u8 {
        match value {
            vnbt::Value::Byte(_) => 1,
            vnbt::Value::Short(_) => 2,
            vnbt::Value::Int(_) => 3,
            vnbt::Value::Long(_) => 4,
            vnbt::Value::Float(_) => 5,
            vnbt::Value::Double(_) => 6,
            vnbt::Value::ByteArray(_) => 7,
            vnbt::Value::String(_) => 8,
            vnbt::Value::List(_) => 9,
            vnbt::Value::Compound(_) => 10,
            vnbt::Value::IntArray(_) => 11,
            vnbt::Value::LongArray(_) => 12,
        }
    }
}

/// Write an unsigned VarInt to a Vec<u8>.
/// Used for network NBT string lengths in block palette serialization.
fn write_unsigned_varint_vec(buf: &mut Vec<u8>, mut value: u32) {
    loop {
        let mut byte = (value & 0x7F) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        buf.push(byte);
        if value == 0 {
            break;
        }
    }
}

/// Write a list/array element count as a zigzag32-encoded VarInt.
///
/// Network NBT (Bedrock's "little varint" NBT variant) encodes every list and array count this
/// way - not as a raw little-endian `i32` like standard NBT does. Only tag names/strings use a
/// plain (non-zigzag) VarInt length; confirmed against `prismarine-nbt`'s `nbt-varint.json`
/// schema (`list`/`byteArray`/`intArray`/`longArray` all declare `countType: "zigzag32"`).
fn write_zigzag32_varint_vec(buf: &mut Vec<u8>, value: i32) {
    let zigzag = ((value << 1) ^ (value >> 31)) as u32;
    write_unsigned_varint_vec(buf, zigzag);
}

/// Write a signed 64-bit value as a zigzag64-encoded VarInt.
///
/// Network NBT encodes standalone `Long` values (and `Long`-typed list elements, which route
/// through the same per-type switch as standalone fields) this way - confirmed against
/// `prismarine-nbt`'s `nbt-varint.json` schema (`nbtSwitch.long: "zigzag64"`). `LongArray`
/// elements are a different tag (11/12) and stay native fixed-width `i64`, unlike this.
fn write_zigzag64_varint_vec(buf: &mut Vec<u8>, value: i64) {
    let zigzag = ((value << 1) ^ (value >> 63)) as u64;
    let mut value = zigzag;
    loop {
        let mut byte = (value & 0x7F) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        buf.push(byte);
        if value == 0 {
            break;
        }
    }
}

/// The value of the set that is equal, so that all versions keep the same one
fn share<T: Hash + Eq + ?Sized>(shared: &mut HashSet<Arc<T>>, value: Arc<T>) -> Arc<T> {
    if let Some(known) = shared.get(&value) {
        return known.clone();
    }
    shared.insert(value.clone());
    value
}

/// The frames that hold neither a map nor a photo
fn item_frames(blocks: &[BedrockBlock]) -> HashMap<(bool, i32), u32> {
    let off = |block: &BedrockBlock, state: &str| {
        matches!(block.state(state), Some(BedrockBlockStateValue::Byte(0)))
    };
    let mut frames = HashMap::new();
    for block in blocks {
        let glow = match &*block.identifier {
            "minecraft:frame" => false,
            "minecraft:glow_frame" => true,
            _ => continue,
        };
        if !off(block, "item_frame_map_bit") || !off(block, "item_frame_photo_bit") {
            continue;
        }
        if let Some(BedrockBlockStateValue::Int(facing)) = block.state("facing_direction") {
            frames.insert((glow, *facing), block.runtime_id as u32);
        }
    }
    frames
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::custom_types::CustomSkull;

    #[test]
    fn the_palette_has_every_state_of_a_custom_skull() {
        let skull = CustomSkull::new("abc").unwrap();
        let states: Vec<_> = CustomBlockRegistryPopulator::custom_block_states(skull.block.as_ref())
            .iter()
            .map(|entry| match entry.get("states") {
                Some(vnbt::Value::Compound(states)) => {
                    BlockRegistryPopulator::compound_to_state_string(states)
                }
                _ => panic!("a state without properties"),
            })
            .collect();
        assert_eq!(states.len(), 21);
        let floor = (0..16).map(|rotation| skull.floor_state(rotation));
        let walls = [0, 90, 180, 270].map(|degrees| skull.wall_state(degrees));
        for state in floor.chain(walls) {
            assert!(states.contains(&state), "{state} is not in {states:?}");
        }
    }

    /// Regression test for a real bug: `write_le_value` used to encode `Int`/`Long` values and
    /// every list/array count as fixed little-endian `i32`/`i64`, but network NBT (the format
    /// Bedrock's StartGame packet uses for `BlockProperties`) encodes those as zigzag32/zigzag64
    /// VarInt instead - confirmed against `prismarine-nbt`'s `nbt-varint.json` schema, the exact
    /// decoder the e2e mock client uses. Because `custom_block_properties` was always empty
    /// before the custom-block event pipeline existed, this had never been exercised on the
    /// wire; the first real custom block (obsidian) desynced the mock client's NBT parser with
    /// "unexpected tag end". Checks the exact wire bytes against hand-computed zigzag encodings
    /// (this port's own `nbt.rs` reader doesn't implement zigzag decoding, so it can't serve as
    /// a round-trip oracle here - `bash e2e/auto-client/converge.sh --mock`, which decodes with
    /// the real `prismarine-nbt` library, is the end-to-end proof).
    #[test]
    fn write_le_value_encodes_int_as_zigzag32_varint() {
        let mut buf = Vec::new();
        BlockRegistryPopulator::write_le_value(&mut buf, &vnbt::Value::Int(2));
        // zigzag32(2) = (2 << 1) ^ (2 >> 31) = 4 -> single VarInt byte 0x04.
        assert_eq!(buf, vec![0x04]);

        let mut buf = Vec::new();
        BlockRegistryPopulator::write_le_value(&mut buf, &vnbt::Value::Int(-1));
        // zigzag32(-1) = (-1 << 1) ^ (-1 >> 31) = -2 ^ -1 = 1 -> single VarInt byte 0x01.
        assert_eq!(buf, vec![0x01]);
    }

    #[test]
    fn write_le_value_encodes_compound_list_count_as_zigzag32_varint_not_fixed_le() {
        let entry = vnbt::Compound::new();
        let mut buf = Vec::new();
        BlockRegistryPopulator::write_le_value(&mut buf, &vnbt::Value::List(vnbt::List::Compound(vec![entry.clone(), entry])));
        // tag(10) + zigzag32(2)=4 as a single VarInt byte + 2x (empty compound + end tag).
        assert_eq!(buf, vec![10, 0x04, 0, 0]);
    }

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
    fn every_state_has_its_boxes_and_chests_are_higher_on_bedrock() {
        for file in ["collisions.nbt", "block_shapes.nbt"] {
            let states = BlockRegistryPopulator::load_boxes(file).unwrap();
            assert_eq!(states.len(), JavaBlock::vanilla_states(), "{file}");
        }

        crate::registry::Registries::load();
        let first_state = |block| JavaBlock::by_identifier(block).unwrap().states().next().unwrap();
        let chest_state = first_state("minecraft:chest").java_id();
        let trapped_chest_state = first_state("minecraft:trapped_chest").java_id();

        assert_eq!(
            BlockRegistries::get_collision(chest_state)
                .expect("chest collision should be registered")
                .push_up_for_teleport(),
            0.075
        );
        assert_eq!(
            BlockRegistries::get_collision(trapped_chest_state)
                .expect("trapped chest collision should be registered")
                .push_up_for_teleport(),
            0.0,
            "the Java ^chest$ collision remapper must not match trapped_chest"
        );
    }

    #[test]
    fn test_load_block_palette() {
        let result =
            BlockRegistryPopulator::load_gzip_nbt("resources/bedrock/block_palette.1_21_110.nbt");
        if result.is_ok() {
            let nbt = result.unwrap();
            assert!(matches!(nbt, Value::Compound(_)));

            // Check that blocks list exists
            if let Value::Compound(root) = nbt {
                assert!(root.contains_key("blocks"));
                if let Some(Value::List(list)) = root.get("blocks") {
                    println!("Found {} Bedrock block states", list.len());
                    assert!(
                        list.len() > 1000,
                        "Expected at least 1000 Bedrock block states"
                    );
                }
            }
        } else {
            println!("Note: block_palette.nbt not found, skipping test");
        }
    }

    #[test]
    fn every_direction_has_its_item_frame() {
        use crate::registry::DEFAULT_BEDROCK_PROTOCOL;
        use geyserite_protocol_java::packets::clientbound::Direction;

        crate::registry::Registries::load();
        let blocks = BlockRegistries::blocks().get(DEFAULT_BEDROCK_PROTOCOL).unwrap();
        let mut found = std::collections::HashSet::new();
        for glow in [false, true] {
            for facing in (0..6).filter_map(Direction::from_id) {
                let id = blocks.item_frame(glow, facing).unwrap();
                let block = &blocks.bedrock_blocks[id as usize];
                assert_eq!(&*block.identifier == "minecraft:glow_frame", glow);
                assert!(found.insert(id));
            }
        }
    }

    #[test]
    fn test_full_block_registry_population() {
        // Initialize the registries
        crate::registry::Registries::load();

        // Check Bedrock blocks were loaded
        if let Some(mappings) = BlockRegistries::get_default_mappings() {
            println!(
                "Loaded {} Bedrock block states",
                mappings.bedrock_blocks.len()
            );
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
                println!(
                    "Valence NBT root keys: {:?}",
                    compound.keys().collect::<Vec<_>>()
                );

                if let Some(vnbt::Value::List(vnbt::List::Compound(list))) =
                    compound.get("bedrock_mappings")
                {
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

                    println!(
                        "Empty: {}, With bedrock_identifier: {}, With state: {}",
                        empty, with_identifier, with_state
                    );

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
        let blocks_nbt =
            BlockRegistryPopulator::load_gzip_nbt("resources/mappings/blocks.nbt").unwrap();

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

                println!(
                    "Empty compounds: {}, Non-empty: {}",
                    empty_count, non_empty_count
                );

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
        let palette_nbt =
            BlockRegistryPopulator::load_gzip_nbt("resources/bedrock/block_palette.1_21_110.nbt")
                .unwrap();

        if let Value::Compound(root) = &palette_nbt {
            println!(
                "\n\nBedrock palette root keys: {:?}",
                root.keys().collect::<Vec<_>>()
            );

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

    #[test]
    fn test_26_2_block_palette_remaps_are_versioned_and_non_air() {
        crate::registry::Registries::load();

        for (java_identifier, fallback_identifier) in [
            ("minecraft:sulfur", "minecraft:yellow_concrete"),
            ("minecraft:cinnabar", "minecraft:red_concrete"),
        ] {
            let java_state =
                JavaBlock::by_identifier(java_identifier).unwrap().states().next().unwrap().java_id();

            for protocol in [BEDROCK_V924, BEDROCK_V944, BEDROCK_V975] {
                let mappings = BlockRegistries::get_mappings(protocol)
                    .expect("fallback block palette should be registered");
                let mapped = mappings.get_bedrock_block(java_state);
                assert_eq!(&*mapped.identifier, fallback_identifier, "v{protocol}");
                assert_ne!(&*mapped.identifier, "minecraft:air", "v{protocol}");
            }

            for protocol in [BEDROCK_V1001, BEDROCK_V2168, BEDROCK_V2169, BEDROCK_V2193, BEDROCK_V2225, BEDROCK_V2259] {
                let native_mappings = BlockRegistries::get_mappings(protocol)
                    .expect("native block palette should be registered");
                let native = native_mappings.get_bedrock_block(java_state);
                assert_eq!(&*native.identifier, java_identifier, "v{protocol} should be native");
            }
        }
    }

    /// Confirms the current 26.40 protocols are registered by `BlockRegistryPopulator` as their
    /// own entries. An absent entry makes `GeyserSession::block_mappings()` fall back to a
    /// different palette (or none at all when it is also the default), which risks a client
    /// disconnect after spawn on a palette hash/content mismatch.
    #[test]
    fn test_26_40_block_palettes_are_registered_natively_not_via_fallback() {
        crate::registry::Registries::load();

        for protocol in [BEDROCK_V2168, BEDROCK_V2169, BEDROCK_V2193, BEDROCK_V2225, BEDROCK_V2259] {
            assert!(
                BlockRegistries::get_mappings(protocol).is_some(),
                "v{protocol} must have its own registered block mappings entry"
            );
        }
    }

    /// What the mappings say about a Java state has to be in the palette word by word
    #[test]
    fn every_java_state_has_its_block_in_every_version() {
        crate::registry::Registries::load();
        let mut nbt = BlockRegistryPopulator::load_gzip_nbt_valence("resources/mappings/blocks.nbt").unwrap();
        let Some(vnbt::Value::List(vnbt::List::Compound(entries))) = nbt.remove("bedrock_mappings") else {
            panic!("blocks.nbt has no mappings");
        };
        for PaletteVersion { protocol_version: protocol, remapper, .. } in PALETTE_VERSIONS {
            let mappings = BlockRegistries::get_mappings(protocol).unwrap();
            for (id, entry) in entries.iter().enumerate() {
                let name = match entry.get("bedrock_identifier") {
                    Some(vnbt::Value::String(name)) => format!("minecraft:{name}"),
                    _ => BlockState::from_java_id(id as i32).identifier().unwrap().to_string(),
                };
                let states = match entry.get("state") {
                    Some(vnbt::Value::Compound(states)) => BlockRegistryPopulator::compound_to_state_string(states),
                    _ => String::new(),
                };
                let sent = mappings.get_bedrock_block(id as i32);
                let mut sent_states: Vec<_> = sent
                    .states
                    .iter()
                    .map(|(name, value)| match value {
                        BedrockBlockStateValue::Byte(value) => format!("{name}={value}"),
                        BedrockBlockStateValue::Short(value) => format!("{name}={value}"),
                        BedrockBlockStateValue::Int(value) => format!("{name}={value}"),
                        BedrockBlockStateValue::Long(value) => format!("{name}={value}"),
                        BedrockBlockStateValue::String(value) => format!("{name}={value}"),
                    })
                    .collect();
                sent_states.sort();
                assert_eq!((sent.identifier.to_string(), sent_states.join(",")), remapper(&name, states), "v{protocol} {id}");
            }
        }
    }

    #[test]
    fn clients_since_26_50_are_told_about_data_driven_blocks() {
        crate::registry::Registries::load();
        for (protocol, count) in [(BEDROCK_V2169, 0), (BEDROCK_V2193, 98), (BEDROCK_V2225, 98), (BEDROCK_V2259, 125)] {
            let mappings = BlockRegistries::get_mappings(protocol).unwrap();
            let vanilla: Vec<_> = mappings
                .custom_block_properties
                .iter()
                .filter(|(name, _)| name.starts_with("minecraft:"))
                .collect();
            assert_eq!(vanilla.len(), count, "v{protocol}");
            // Every one of them is in the palette
            for (name, _) in vanilla {
                assert!(mappings.bedrock_blocks.iter().any(|block| *block.identifier == **name), "{name}");
            }
        }
    }

    #[test]
    fn register_block_hardness_loads_known_values() {
        BlockRegistryPopulator::register_block_hardness();

        let stone = crate::level::block::blocks::get_block("minecraft:stone")
            .expect("stone must be registered");
        assert_eq!(stone.destroy_time(), 1.5);
        assert!(stone.requires_correct_tool_for_drops());
        assert_eq!(stone.java_id, 1);

        let bedrock = crate::level::block::blocks::get_block("minecraft:bedrock")
            .expect("bedrock must be registered");
        assert_eq!(bedrock.destroy_time(), -1.0);
        assert!(!bedrock.requires_correct_tool_for_drops());

        let air = crate::level::block::blocks::get_block("minecraft:air")
            .expect("air must be registered");
        assert_eq!(air.destroy_time(), 0.0);
        assert!(!air.requires_correct_tool_for_drops());

        assert!(crate::level::block::blocks::block_count() > 1000);
    }
}
