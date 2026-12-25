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
use std::sync::{Arc, OnceLock};

use flate2::read::GzDecoder;
use nbtx::{from_be_bytes, Value};
use parking_lot::RwLock;
use valence_nbt as vnbt;

use crate::level::block::java_block::JavaBlock;
use crate::level::block::property::ChestType;
use crate::level::block::types::BlockState;
use crate::level::physics::{BoundingBox, Direction, PistonBehavior};
use crate::registry::block::BlockRegistries;
use crate::registry::populator::custom_block_registry_populator::{
    CustomBlockRegistryPopulator, START_OFFSET, Stage as CustomBlockStage,
};
use crate::registry::populator::conversion;
use crate::translator::collision::BlockCollision;
use crate::registry::types::{BedrockBlock, BedrockBlockStateValue, BlockMapping, BlockMappings};

/// Global storage for blocks.nbt data (used during Bedrock registration)
static BLOCKS_NBT: OnceLock<RwLock<Vec<vnbt::Compound>>> = OnceLock::new();

/// `HORIZONTAL_FACING` value order used by every `ChestBlock`'s `.enumState(HORIZONTAL_FACING,
/// NORTH, SOUTH, WEST, EAST)` call in `Blocks.java` - see the chest derivation comment in
/// `BlockRegistryPopulator::register_bedrock_blocks` for how this is used.
const CHEST_FACING_ORDER: [Direction; 4] = [
    Direction::North,
    Direction::South,
    Direction::West,
    Direction::East,
];

/// `FACING` value order used by every `ShulkerBoxBlock`'s
/// `.enumState(FACING, Direction.NORTH, Direction.EAST, Direction.SOUTH, Direction.WEST,
/// Direction.UP, Direction.DOWN)` call in `Blocks.java` (all 17 identifiers - plain plus the 16
/// dyed colors - use this identical order).
const SHULKER_BOX_FACING_ORDER: [Direction; 6] = [
    Direction::North,
    Direction::East,
    Direction::South,
    Direction::West,
    Direction::Up,
    Direction::Down,
];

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

/// Global storage for Java runtime ID -> identifier mapping (from items.json)
/// The name of every Java block state, by state ID.
static JAVA_STATES: OnceLock<Vec<String>> = OnceLock::new();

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
        CustomBlockRegistryPopulator::populate(CustomBlockStage::Definition);
        Self::populate(Stage::InitJava);
        // Java loads collision/shape registries after Java block states and before custom block
        // registration. Collision geometry is required by movement correction and by the 26.2
        // teleport-position adjustment for Bedrock's taller chest collision.
        Self::load_collisions();
        CustomBlockRegistryPopulator::populate(CustomBlockStage::NonVanillaRegistration);
        CustomBlockRegistryPopulator::populate(CustomBlockStage::VanillaRegistration);
        CustomBlockRegistryPopulator::populate(CustomBlockStage::CustomRegistration);
        Self::populate(Stage::InitBedrock);
        Self::populate(Stage::PostInit);
    }

    /// Load Java block collision geometry from the mappings submodule resource.
    ///
    /// Ported from: `CollisionRegistryLoader.load()` at Geyser `fac896ef3`.
    fn load_collisions() {
        let collision_data =
            match Self::load_gzip_nbt_valence("resources/mappings/collisions.nbt") {
                Ok(nbt) => nbt,
                Err(error) => {
                    tracing::error!("Failed to load collisions.nbt: {error}");
                    return;
                }
            };
        let (indices, collision_shapes) = match Self::parse_collision_data(&collision_data) {
            Ok(data) => data,
            Err(error) => {
                tracing::error!("Failed to parse collisions.nbt: {error}");
                return;
            }
        };

        let mut collisions = HashMap::new();
        for (java_state_id, collision_index) in indices.into_iter().enumerate() {
            let java_state_id = java_state_id as i32;
            let Some(boxes) = collision_shapes.get(collision_index as usize) else {
                tracing::error!(
                    "Collision index {collision_index} for Java block state {java_state_id} is out of range"
                );
                return;
            };
            let state = BlockState::from_java_id(java_state_id);
            if let Some(collision) = BlockCollision::for_state(state, boxes) {
                collisions.insert(java_state_id, collision);
            }
        }

        let loaded = collisions.len();
        BlockRegistries::collisions().set_data(collisions);
        tracing::info!("Loaded {loaded} Java block collision mappings");
    }

    fn parse_collision_data(
        collision_data: &vnbt::Compound,
    ) -> Result<(Vec<i32>, Vec<Vec<BoundingBox>>), String> {
        let indices = match collision_data.get("indices") {
            Some(vnbt::Value::IntArray(indices)) => indices.clone(),
            _ => return Err("missing indices int array".to_string()),
        };
        // Ported from: `CollisionRegistryLoader.load()` (upstream commit 172a66e26, "Update for
        // changes in the mappings-generator datagen-rewrite") - the mappings-generator rewrite
        // renamed this NBT key from "collisions" to "shapes"; the bundled collisions.nbt was
        // regenerated with the new key to match.
        let collision_nodes = match collision_data.get("shapes") {
            Some(vnbt::Value::List(vnbt::List::List(nodes))) => nodes,
            _ => return Err("missing shapes list".to_string()),
        };

        let mut collision_shapes = Vec::with_capacity(collision_nodes.len());
        for (collision_index, collision_node) in collision_nodes.iter().enumerate() {
            let box_nodes = match collision_node {
                vnbt::List::List(nodes) => nodes,
                vnbt::List::End if collision_index == 0 => {
                    collision_shapes.push(Vec::new());
                    continue;
                }
                _ => {
                    return Err(format!(
                        "collision {collision_index} is not a list of bounding boxes"
                    ));
                }
            };
            let mut boxes = Vec::with_capacity(box_nodes.len());
            for (box_index, box_node) in box_nodes.iter().enumerate() {
                let values = match box_node {
                    vnbt::List::Double(values) if values.len() == 6 => values,
                    _ => {
                        return Err(format!(
                            "collision {collision_index} box {box_index} does not contain six doubles"
                        ));
                    }
                };
                boxes.push(BoundingBox::new(
                    values[0], values[1], values[2], values[3], values[4], values[5],
                ));
            }
            // Java sorts by the lowest middle Y to keep correction deterministic.
            boxes.sort_by(|left, right| left.middle_y().total_cmp(&right.middle_y()));
            collision_shapes.push(boxes);
        }

        Ok((indices, collision_shapes))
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

        // Store globally for use during Bedrock registration
        let _ = BLOCKS_NBT.set(RwLock::new(bedrock_mappings));

        let java_states = Self::load_java_block_states();
        if java_states.len() != count {
            tracing::error!(
                "blocks.nbt has {} block states, but block_states.json has {}",
                count,
                java_states.len()
            );
        }
        let java_id_map: HashMap<i32, String> = java_states
            .iter()
            .enumerate()
            .map(|(id, state)| {
                let identifier = state.split('[').next().unwrap_or(state);
                (id as i32, identifier.to_string())
            })
            .collect();
        let state_identifier_to_id: HashMap<String, i32> = java_states
            .iter()
            .enumerate()
            .map(|(id, state)| (state.clone(), id as i32))
            .collect();
        Self::register_interactions(&state_identifier_to_id);
        let _ = JAVA_STATES.set(java_states);
        let _ = BlockRegistries::java_block_state_identifier_to_id().set(state_identifier_to_id);
        let _ = JAVA_ID_TO_IDENTIFIER.set(RwLock::new(java_id_map));

        tracing::info!(
            "Loaded {} Java block state mappings from blocks.nbt",
            count
        );

        Self::register_block_hardness();
    }

    /// Loads which blocks do something when they are clicked
    ///
    /// Ported from: the end of `BlockRegistryPopulator.registerJavaBlocks`
    fn register_interactions(state_ids: &HashMap<String, i32>) {
        #[derive(serde::Deserialize)]
        struct Interactions {
            always_consumes: Vec<String>,
            requires_may_build: Vec<String>,
        }

        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../resources/mappings/interactions.json");
        let interactions: Interactions = match std::fs::read(&path)
            .map_err(|error| error.to_string())
            .and_then(|json| serde_json::from_slice(&json).map_err(|error| error.to_string()))
        {
            Ok(interactions) => interactions,
            Err(error) => {
                tracing::error!("Failed to load {}: {}", path.display(), error);
                return;
            }
        };
        let ids = |states: Vec<String>| {
            states
                .iter()
                .filter_map(|state| {
                    let id = state_ids.get(state);
                    if id.is_none() {
                        tracing::warn!("Unknown block state {state} in {}", path.display());
                    }
                    id.copied()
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

        let manifest_dir = env!("CARGO_MANIFEST_DIR");
        let path = std::path::Path::new(manifest_dir)
            .parent()
            .and_then(|p| p.parent())
            .map(|p| p.join("resources/mappings/block_hardness.json"));

        let path = match path {
            Some(p) => p,
            None => {
                tracing::error!("Failed to construct block_hardness.json path");
                return;
            }
        };

        let file_content = match std::fs::read_to_string(&path) {
            Ok(content) => content,
            Err(e) => {
                tracing::error!("Failed to read block_hardness.json: {}", e);
                return;
            }
        };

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

        tracing::info!("Loaded {} block hardness entries from block_hardness.json", count);
    }

    /// Resolve a Java block state ID to its clean Java identifier (no state properties), using
    /// the `items.json`-derived `firstBlockRuntimeId..lastBlockRuntimeId` ranges.
    ///
    /// Used to look up the registered `Block` (hardness/tool data) for a given block state, e.g.
    /// from `BlockBreakHandler`.
    pub(crate) fn java_identifier_for_state(java_id: i32) -> Option<String> {
        JAVA_ID_TO_IDENTIFIER.get()?.read().get(&java_id).cloned()
    }

    /// The Java identifiers of all blocks, in the order of their ids. A block id is not the id of
    /// one of its states, which is what `BlockRegistries::java_blocks` is indexed by.
    pub fn java_block_identifiers() -> &'static [String] {
        static IDENTIFIERS: OnceLock<Vec<String>> = OnceLock::new();
        let Some(states) = JAVA_STATES.get() else {
            return &[];
        };
        IDENTIFIERS.get_or_init(|| {
            let mut identifiers: Vec<String> = Vec::new();
            for state in states {
                let identifier = state.split('[').next().unwrap_or(state);
                if identifiers.last().map(String::as_str) != Some(identifier) {
                    identifiers.push(identifier.to_string());
                }
            }
            identifiers
        })
    }

    /// Loads the name of every Java block state in state ID order, e.g.
    /// `minecraft:oak_log[axis=y]`.
    pub(crate) fn load_java_block_states() -> Vec<String> {
        JavaBlock::all()
            .iter()
            .flat_map(JavaBlock::states)
            .map(|state| state.to_string())
            .collect()
    }

    /// Whether Bedrock needs water in the second layer of this Java block state.
    ///
    /// Ported from: `BlockRegistryPopulator.registerBedrockBlocks()`'s `waterlogged`.
    fn is_waterlogged(java_state: &str) -> bool {
        let (identifier, properties) = java_state.split_once('[').unwrap_or((java_state, ""));
        properties
            .trim_end_matches(']')
            .split(',')
            .any(|property| property == "waterlogged=true")
            || matches!(
                identifier,
                "minecraft:bubble_column"
                    | "minecraft:kelp"
                    | "minecraft:kelp_plant"
                    | "minecraft:seagrass"
                    | "minecraft:tall_seagrass"
            )
    }

    /// Register Bedrock blocks from block_palette NBT files
    ///
    /// This function:
    /// 1. Loads the Bedrock block palette (all valid block states)
    /// 2. Builds a lookup map from (name + states) -> runtime ID
    /// 3. For each Java block state, builds the corresponding Bedrock tag and finds its runtime ID
    fn register_bedrock_blocks() {
        // Get the blocks.nbt data. Borrow the read guard instead of `.clone()`-ing the
        // whole ~29k-entry Vec<Compound> (each entry is IndexMap-backed with real
        // per-node overhead, so a full clone here duplicates tens of MB for no reason -
        // this function only ever iterates it by reference).
        let blocks_nbt_data = match BLOCKS_NBT.get() {
            Some(data) => data.read(),
            None => {
                tracing::error!("blocks.nbt data not loaded - call register_java_blocks first");
                return;
            }
        };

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

            // Java appends custom block states and then FNV-sorts the complete palette before
            // calculating runtime IDs. Applying substitutions after this point would leave the
            // StartGame palette and chunk/block-update runtime IDs inconsistent.
            let custom_overrides = CustomBlockRegistryPopulator::vanilla_state_overrides();
            let mut palette_blocks = blocks_list.clone();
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
                    identifier: name,
                    waterlogged: false,
                    states: Arc::new(states),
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
            let mut java_to_bedrock: Vec<BedrockBlock> = Vec::with_capacity(java_block_count);
            let mut blocks_map: HashMap<i32, BlockMapping> = HashMap::new();
            let mut bedrock_to_java: HashMap<i32, i32> = HashMap::new();
            let mut java_id_to_identifier: HashMap<String, i32> = HashMap::new();
            // First `minecraft:lectern` Java block state ID seen, used to derive `has_book` below.
            let mut lectern_base_id: Option<i32> = None;
            // First Java block state ID seen per `ChestBlock`-family identifier (there are ten -
            // see `CHEST_BLOCK_IDENTIFIERS`), used to derive `CHEST_TYPE`/`HORIZONTAL_FACING` below.
            let mut chest_family_base_ids: HashMap<String, i32> = HashMap::new();
            // First Java block state ID seen per shulker box color identifier (there are 17: plain
            // + 16 dyed colors), used to derive `Properties.FACING` below.
            let mut shulker_box_base_ids: HashMap<String, i32> = HashMap::new();
            // First Java block state ID seen per identifier, used to derive `OPEN`/`POWERED` for
            // each door/trapdoor/fence_gate/button block *instance* (e.g. "minecraft:oak_door" and
            // "minecraft:iron_door" each get their own base) below.
            let mut door_family_base_ids: HashMap<String, i32> = HashMap::new();
            let mut trapdoor_family_base_ids: HashMap<String, i32> = HashMap::new();
            let mut fence_gate_family_base_ids: HashMap<String, i32> = HashMap::new();
            let mut button_family_base_ids: HashMap<String, i32> = HashMap::new();
            // `minecraft:lever` and comparator are each a single block (no per-material variants).
            let mut lever_base_id: Option<i32> = None;
            let mut comparator_base_id: Option<i32> = None;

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

                // Get the Java block identifier from items.json if no bedrock_identifier override
                let java_id_map = JAVA_ID_TO_IDENTIFIER.get().map(|m| m.read());

                let raw_java_identifier = java_id_map
                    .as_ref()
                    .and_then(|map| map.get(&(java_runtime_id as i32)).cloned());
                if let Some(identifier) = raw_java_identifier.as_deref() {
                    BlockRegistries::java_state_identifiers()
                        .insert(java_runtime_id as i32, identifier.to_string());
                    BlockRegistries::piston_behavior().insert(
                        java_runtime_id as i32,
                        Self::vanilla_piston_behavior(identifier),
                    );
                }
                let effective_identifier = bedrock_identifier.clone().or_else(|| {
                    // No bedrock_identifier override - use Java identifier from items.json
                    java_id_map
                        .as_ref()
                        .and_then(|map| map.get(&(java_runtime_id as i32)).cloned())
                });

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

                let bedrock_block = bedrock_blocks
                    .get(bedrock_runtime_id as usize)
                    .cloned()
                    .unwrap_or_else(|| air_block.clone());

                java_to_bedrock.push(bedrock_block.clone());

                let waterlogged = JAVA_STATES
                    .get()
                    .and_then(|states| states.get(java_runtime_id))
                    .is_some_and(|state| Self::is_waterlogged(state));

                // Create block mapping - use effective_identifier (from NBT override or items.json)
                let identifier = custom_overrides
                    .get(&(java_runtime_id as i32))
                    .map(|state| state.block().identifier().to_string())
                    .or(effective_identifier.clone())
                    .unwrap_or_else(|| bedrock_block.identifier.clone());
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

                // Java's PistonBlock uses `Properties.EXTENDED` to decide
                // whether this state can itself be moved. The corresponding
                // Bedrock palette property is `piston_state` (0=retracted,
                // 1=extended); retain it by Java state ID instead of trying
                // to infer it from the identifier later.
                if identifier == "minecraft:piston" || identifier == "minecraft:sticky_piston" {
                    let extended = nbt_entry
                        .get("state")
                        .and_then(|value| match value {
                            vnbt::Value::Compound(compound) => compound.get("piston_state"),
                            _ => None,
                        })
                        .map(|value| match value {
                            vnbt::Value::Byte(value) => *value != 0,
                            vnbt::Value::Int(value) => *value != 0,
                            vnbt::Value::String(value) => value != "0" && value != "false",
                            _ => false,
                        })
                        .unwrap_or(false);
                    BlockRegistries::piston_extended().insert(java_runtime_id as i32, extended);
                }

                // Derive `Properties.HAS_BOOK` for lecterns.
                //
                // `blocks.nbt`'s per-state "state" compound holds *Bedrock* palette properties
                // (used above purely to look up `bedrock_runtime_id`), not Java's - there's no
                // per-property Java block state decoder in this port to read `HAS_BOOK` off
                // directly (see `BlockRegistries::lectern_has_book` docs). Instead, derive it
                // from the Java block state ID ordering directly, per
                // `org/geysermc/geyser/level/block/type/Block.java`'s `Builder#build()`: Java
                // `Blocks.LECTERN` registers properties in this order (see `Blocks.java`):
                //   .enumState(HORIZONTAL_FACING, NORTH, SOUTH, WEST, EAST)  // 4 values
                //   .booleanState(HAS_BOOK)                                  // 2 values: [true, false]
                //   .booleanState(POWERED)                                   // 2 values: [true, false]
                // `Builder#build()`'s combinatorial expansion makes the *last* registered
                // property vary fastest, so consecutive Java state IDs (relative to the first
                // lectern state) cycle as: [north,true,true], [north,true,false],
                // [north,false,true], [north,false,false], [south,true,true], ... - i.e. every
                // group of 4 states is one `facing` value, and `has_book` is `true` for the
                // first 2 of each group of 4. Cross-checked against the literal state order in
                // `upstream/GeyserMC/mappings/interactions.json`'s `minecraft:lectern[...]`
                // entries, which lists the exact same sequence.
                if identifier == "minecraft:lectern" {
                    let base = *lectern_base_id.get_or_insert(java_runtime_id as i32);
                    let offset_in_facing_group = (java_runtime_id as i32 - base).rem_euclid(4);
                    let has_book = offset_in_facing_group < 2;
                    BlockRegistries::lectern_has_book().insert(java_runtime_id as i32, has_book);
                }

                // Derive `Properties.CHEST_TYPE`/`Properties.HORIZONTAL_FACING` for every
                // `ChestBlock` instance (`minecraft:chest`, `minecraft:trapped_chest`, and the
                // eight copper chest variants - see `CHEST_BLOCK_IDENTIFIERS`). Same gap and
                // same derivation approach as `has_book` above: `blocks.nbt`'s "state" compound
                // holds Bedrock palette properties, not Java's, so there's no direct way to read
                // `CHEST_TYPE`/`HORIZONTAL_FACING` off it - derive from the Java block state ID
                // ordering instead.
                //
                // Every `new ChestBlock(...)` construction in `Blocks.java` registers properties
                // in the identical order:
                //   .enumState(HORIZONTAL_FACING, NORTH, SOUTH, WEST, EAST)  // 4 values
                //   .enumState(CHEST_TYPE, ChestType.VALUES)                 // 3 values: SINGLE, LEFT, RIGHT
                //   .booleanState(WATERLOGGED)                               // 2 values: [true, false]
                // giving 4*3*2 = 24 consecutive states per block. `Builder#build()`'s
                // combinatorial expansion makes the *last* registered property vary fastest (same
                // rule as `has_book` above), so within each block's 24-state run: `waterlogged`
                // cycles fastest (period 2), `chest_type` next (period 6), `facing` slowest
                // (constant across each 24-state run, since there's only one block per 24
                // states here).
                //
                // Cross-checked two ways:
                //   1. `upstream/GeyserMC/mappings/interactions.json`'s literal
                //      `minecraft:chest[facing=...,type=...,waterlogged=...]` and
                //      `minecraft:trapped_chest[...]` entries list exactly this sequence (24
                //      states each, facing outermost, waterlogged innermost).
                //   2. `resources/mappings/items.json`'s `firstBlockRuntimeId`/
                //      `lastBlockRuntimeId` range width is exactly 24 for all ten
                //      `ChestBlock` identifiers, including the eight copper variants (which
                //      aren't individually listed in `interactions.json` - they use the
                //      identical `Blocks.java` builder chain as plain/trapped chest, just
                //      without a second independent literal-list cross-check).
                if crate::level::block::chest_block::is_chest_block_identifier(&identifier) {
                    let base = *chest_family_base_ids
                        .entry(identifier.clone())
                        .or_insert(java_runtime_id as i32);
                    let offset = java_runtime_id as i32 - base;
                    let chest_type_idx = (offset / 2).rem_euclid(3) as usize;
                    let facing_idx = (offset / 6).rem_euclid(4) as usize;
                    BlockRegistries::chest_type()
                        .insert(java_runtime_id as i32, ChestType::VALUES[chest_type_idx]);
                    BlockRegistries::chest_horizontal_facing()
                        .insert(java_runtime_id as i32, CHEST_FACING_ORDER[facing_idx]);
                }

                // Derive `Properties.FACING` for every `ShulkerBoxBlock` instance. Same gap and
                // same derivation approach as `chest_type`/`chest_horizontal_facing` above: no
                // generic per-property Java block state decoder exists in this port, so derive
                // from the raw combinatorial state ordering instead. Every `new
                // ShulkerBoxBlock(...)` construction in `Blocks.java` registers a single
                // `.enumState(FACING, NORTH, EAST, SOUTH, WEST, UP, DOWN)` property (6 values),
                // so each color's 6 consecutive states cycle through `SHULKER_BOX_FACING_ORDER`
                // directly - no other property to divide out first.
                if identifier.ends_with("shulker_box") {
                    let base = *shulker_box_base_ids
                        .entry(identifier.clone())
                        .or_insert(java_runtime_id as i32);
                    let facing_idx = (java_runtime_id as i32 - base).rem_euclid(6) as usize;
                    BlockRegistries::shulker_box_facing()
                        .insert(java_runtime_id as i32, SHULKER_BOX_FACING_ORDER[facing_idx]);
                }

                // Derive `Properties.OPEN`/`Properties.POWERED`/`Properties.MODE_COMPARATOR` for
                // door/trapdoor/fence_gate/lever/button/comparator blocks.
                //
                // Same gap and same derivation approach as `has_book`/`chest_type` above: there's
                // no generic per-property Java block state decoder in this port, so these are
                // populated directly from the raw combinatorial state ordering during block
                // registry load, per each block family's exact builder chain in
                // `upstream/GeyserMC/Geyser/core/src/main/java/org/geysermc/geyser/level/block/Blocks.java`
                // and the ordering rule in `Block.Builder#build()` (last-declared property varies
                // fastest - confirmed by reading that method directly, not assumed):
                //   DoorBlock (all wood + iron + copper variants):
                //     .enumState(HORIZONTAL_FACING, ...4)  .enumState(DOUBLE_BLOCK_HALF)  (2)
                //     .enumState(DOOR_HINGE)  (2)  .booleanState(OPEN)  (2)  .booleanState(POWERED)  (2)
                //     -> 64 states/instance; POWERED fastest (period 1), OPEN next (period 2).
                //   TrapDoorBlock (all wood + iron + copper variants):
                //     .enumState(HORIZONTAL_FACING, ...4)  .enumState(HALF)  (2)
                //     .booleanState(OPEN)  (2)  .booleanState(POWERED)  (2)  .booleanState(WATERLOGGED)  (2)
                //     -> 64 states/instance; WATERLOGGED fastest (period 1), POWERED (period 2), OPEN (period 4).
                //   FenceGateBlock (all wood variants):
                //     .enumState(HORIZONTAL_FACING, ...4)  .booleanState(IN_WALL)  (2)
                //     .booleanState(OPEN)  (2)  .booleanState(POWERED)  (2)
                //     -> 32 states/instance; POWERED fastest (period 1), OPEN next (period 2).
                //   ButtonBlock (all wood + stone + polished_blackstone variants) and the singleton
                //   LEVER block:
                //     .enumState(ATTACH_FACE)  (3)  .enumState(HORIZONTAL_FACING, ...4)  .booleanState(POWERED)  (2)
                //     -> 24 states/instance; POWERED fastest (period 1).
                //   COMPARATOR (singleton, `Properties.MODE_COMPARATOR` values `["compare", "subtract"]`
                //   per `Properties.java`):
                //     .enumState(HORIZONTAL_FACING, ...4)  .enumState(MODE_COMPARATOR)  (2)  .booleanState(POWERED)  (2)
                //     -> 16 states; POWERED fastest (period 1), MODE_COMPARATOR next (period 2).
                // Every family/instance's state range was verified contiguous (one base Java ID
                // per identifier, no interleaving) against this port's actual populated data,
                // *except* `comparator`: `blocks.nbt`'s `bedrock_identifier` override splits Java's
                // single 16-state `minecraft:comparator` block into two different `identifier`
                // groups ("minecraft:powered_comparator"/"minecraft:unpowered_comparator", Bedrock's
                // legacy naming for the POWERED state) that interleave every other Java ID - so
                // comparator can't use the same "first occurrence of this identifier" base-tracking
                // as the other families; it tracks its base by `identifier.contains("comparator")`
                // instead, which spans both groups and lands on the true first state of the whole
                // 16-state run either way (POWERED varies fastest, so java_runtime_id 0 of the run
                // is always seen first regardless of which of the two identifiers it carries).
                if identifier.ends_with("_door") {
                    let base = *door_family_base_ids
                        .entry(identifier.clone())
                        .or_insert(java_runtime_id as i32);
                    let offset = java_runtime_id as i32 - base;
                    let is_open = (offset / 2).rem_euclid(2) == 0;
                    BlockRegistries::open().insert(java_runtime_id as i32, is_open);
                } else if identifier.ends_with("_trapdoor") {
                    let base = *trapdoor_family_base_ids
                        .entry(identifier.clone())
                        .or_insert(java_runtime_id as i32);
                    let offset = java_runtime_id as i32 - base;
                    let is_open = (offset / 4).rem_euclid(2) == 0;
                    BlockRegistries::open().insert(java_runtime_id as i32, is_open);
                } else if identifier.ends_with("_fence_gate") {
                    let base = *fence_gate_family_base_ids
                        .entry(identifier.clone())
                        .or_insert(java_runtime_id as i32);
                    let offset = java_runtime_id as i32 - base;
                    let is_open = (offset / 2).rem_euclid(2) == 0;
                    BlockRegistries::open().insert(java_runtime_id as i32, is_open);
                } else if identifier.ends_with("_button") {
                    let base = *button_family_base_ids
                        .entry(identifier.clone())
                        .or_insert(java_runtime_id as i32);
                    let offset = java_runtime_id as i32 - base;
                    let is_powered = offset.rem_euclid(2) == 0;
                    BlockRegistries::powered().insert(java_runtime_id as i32, is_powered);
                } else if identifier == "minecraft:lever" {
                    let base = *lever_base_id.get_or_insert(java_runtime_id as i32);
                    let offset = java_runtime_id as i32 - base;
                    let is_powered = offset.rem_euclid(2) == 0;
                    BlockRegistries::powered().insert(java_runtime_id as i32, is_powered);
                } else if identifier.contains("comparator") {
                    let base = *comparator_base_id.get_or_insert(java_runtime_id as i32);
                    let offset = java_runtime_id as i32 - base;
                    let is_compare_mode = (offset / 2).rem_euclid(2) == 0;
                    BlockRegistries::comparator_compare_mode()
                        .insert(java_runtime_id as i32, is_compare_mode);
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
                bedrock_to_java
                    .entry(bedrock_runtime_id)
                    .or_insert(java_runtime_id as i32);

                // Track identifier to Java ID
                java_id_to_identifier
                    .entry(identifier)
                    .or_insert(java_runtime_id as i32);
            }

            // Update registries
            BlockRegistries::java_identifier_to_id().set_data(java_id_to_identifier);
            BlockRegistries::java_blocks().set_data(blocks_map.clone());

            // Serialize block palette to LE network NBT for StartGamePacket
            let mut palette_nbt = palette_nbt;
            palette_nbt.insert(
                "blocks".to_string(),
                vnbt::Value::List(vnbt::List::Compound(palette_blocks)),
            );
            let block_palette_nbt = Self::serialize_block_palette_to_le_nbt(&palette_nbt);

            let custom_identifiers: std::collections::HashSet<_> =
                custom_blocks.iter().map(|block| block.identifier()).collect();
            let custom_states = state_to_runtime_id
                .iter()
                .filter(|((identifier, _), _)| custom_identifiers.contains(identifier.as_str()))
                .map(|(key, id)| (key.clone(), *id))
                .collect();

            // Create BlockMappings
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
                bedrock_block_count: bedrock_blocks.len(),
                bedrock_blocks: bedrock_blocks.clone(),
                blocks: blocks_map,
                bedrock_to_java,
                block_palette_nbt,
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

            tracing::info!(
                "Loaded {} Bedrock block states, mapped {} Java block states for protocol {}",
                bedrock_blocks.len(),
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

    /// Load a GZIP-compressed NBT file using valence_nbt
    pub(crate) fn load_gzip_nbt_valence(path: &str) -> Result<vnbt::Compound, String> {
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
        decoder
            .read_to_end(&mut decompressed)
            .map_err(|e| format!("Failed to decompress {}: {}", full_path.display(), e))?;

        // Parse NBT using valence_nbt (Java format = big endian)
        let (compound, _name): (vnbt::Compound, _) =
            vnbt::from_binary(&mut decompressed.as_slice()).map_err(|e| {
                format!("Failed to parse NBT from {}: {:?}", full_path.display(), e)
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
    ) -> HashMap<String, BedrockBlockStateValue> {
        compound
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
            .collect()
    }

    /// Decodes the `pushReaction` assigned by `Blocks.java` before its block
    /// states are expanded. All states of one Java block share that value.
    fn vanilla_piston_behavior(identifier: &str) -> PistonBehavior {
        if matches!(identifier,
            "minecraft:sticky_piston" | "minecraft:piston" | "minecraft:piston_head"
            | "minecraft:moving_piston" | "minecraft:nether_portal" | "minecraft:end_portal"
            | "minecraft:anvil" | "minecraft:chipped_anvil" | "minecraft:damaged_anvil"
            | "minecraft:barrier" | "minecraft:end_gateway" | "minecraft:grindstone"
            | "minecraft:lodestone") {
            return PistonBehavior::Block;
        }
        if identifier.ends_with("_glazed_terracotta") {
            return PistonBehavior::PushOnly;
        }
        // fac896ef3's DESTROY registrations are all members of these exact
        // vanilla families plus the individually named forms below. Keep this
        // classification at registry load time so physics receives a decoded
        // enum for each state instead of classifying while a piston moves.
        if matches!(identifier,
            "minecraft:water" | "minecraft:lava" | "minecraft:mangrove_propagule" | "minecraft:suspicious_sand"
            | "minecraft:suspicious_gravel" | "minecraft:cobweb" | "minecraft:short_grass"
            | "minecraft:fern" | "minecraft:dead_bush" | "minecraft:bush"
            | "minecraft:short_dry_grass" | "minecraft:tall_dry_grass" | "minecraft:seagrass"
            | "minecraft:tall_seagrass" | "minecraft:dandelion" | "minecraft:golden_dandelion"
            | "minecraft:torchflower" | "minecraft:poppy" | "minecraft:blue_orchid"
            | "minecraft:allium" | "minecraft:azure_bluet" | "minecraft:oxeye_daisy"
            | "minecraft:cornflower" | "minecraft:wither_rose" | "minecraft:lily_of_the_valley"
            | "minecraft:brown_mushroom" | "minecraft:red_mushroom" | "minecraft:torch"
            | "minecraft:wall_torch" | "minecraft:fire"
            | "minecraft:soul_fire" | "minecraft:redstone_wire" | "minecraft:wheat"
            | "minecraft:ladder" | "minecraft:lever" | "minecraft:stone_pressure_plate"
            | "minecraft:iron_door" | "minecraft:redstone_torch" | "minecraft:redstone_wall_torch"
            | "minecraft:stone_button" | "minecraft:snow" | "minecraft:cactus"
            | "minecraft:cactus_flower" | "minecraft:sugar_cane" | "minecraft:soul_torch"
            | "minecraft:soul_wall_torch" | "minecraft:copper_torch" | "minecraft:copper_wall_torch"
            | "minecraft:carved_pumpkin" | "minecraft:jack_o_lantern" | "minecraft:cake"
            | "minecraft:repeater" | "minecraft:pumpkin" | "minecraft:melon"
            | "minecraft:attached_pumpkin_stem" | "minecraft:attached_melon_stem"
            | "minecraft:pumpkin_stem" | "minecraft:melon_stem" | "minecraft:vine"
            | "minecraft:glow_lichen" | "minecraft:resin_clump" | "minecraft:lily_pad"
            | "minecraft:nether_wart" | "minecraft:dragon_egg" | "minecraft:cocoa"
            | "minecraft:tripwire_hook" | "minecraft:tripwire" | "minecraft:flower_pot"
            | "minecraft:carrots" | "minecraft:potatoes" | "minecraft:structure_void"
            | "minecraft:kelp" | "minecraft:kelp_plant" | "minecraft:turtle_egg"
            | "minecraft:sea_pickle" | "minecraft:bamboo_sapling" | "minecraft:bamboo"
            | "minecraft:bubble_column" | "minecraft:scaffolding" | "minecraft:bell" | "minecraft:lantern"
            | "minecraft:sweet_berry_bush" | "minecraft:warped_fungus" | "minecraft:warped_roots"
            | "minecraft:nether_sprouts" | "minecraft:crimson_fungus" | "minecraft:weeping_vines"
            | "minecraft:weeping_vines_plant" | "minecraft:twisting_vines"
            | "minecraft:twisting_vines_plant" | "minecraft:crimson_roots"
            | "minecraft:polished_blackstone_pressure_plate" | "minecraft:candle" | "minecraft:shulker_box"
            | "minecraft:budding_amethyst" | "minecraft:amethyst_cluster"
            | "minecraft:large_amethyst_bud" | "minecraft:medium_amethyst_bud"
            | "minecraft:small_amethyst_bud" | "minecraft:sculk_vein"
            | "minecraft:pointed_dripstone" | "minecraft:cave_vines"
            | "minecraft:cave_vines_plant" | "minecraft:spore_blossom" | "minecraft:azalea"
            | "minecraft:flowering_azalea" | "minecraft:moss_carpet" | "minecraft:pink_petals"
            | "minecraft:wildflowers" | "minecraft:leaf_litter" | "minecraft:moss_block"
            | "minecraft:big_dripleaf" | "minecraft:big_dripleaf_stem"
            | "minecraft:small_dripleaf" | "minecraft:hanging_roots" | "minecraft:frogspawn"
            | "minecraft:decorated_pot" | "minecraft:pale_moss_block" | "minecraft:pale_moss_carpet"
            | "minecraft:pale_hanging_moss" | "minecraft:open_eyeblossom"
            | "minecraft:closed_eyeblossom" | "minecraft:firefly_bush")
            || identifier.ends_with("_sapling") || identifier.ends_with("_leaves")
            || identifier.ends_with("_bed") || identifier.ends_with("_flower")
            || identifier.ends_with("_tulip") || identifier.ends_with("_mushroom")
            || identifier.ends_with("_door") || identifier.ends_with("_pressure_plate")
            || identifier.ends_with("_button") || identifier.ends_with("_skull")
            || identifier.ends_with("_wall_skull") || identifier.ends_with("_head")
            || identifier.ends_with("_wall_head") || identifier.ends_with("_shulker_box")
            || identifier.ends_with("_coral") || identifier.ends_with("_coral_fan")
            || identifier.ends_with("_coral_wall_fan") || identifier.ends_with("_lantern")
            || identifier.ends_with("_candle") || identifier.ends_with("_candle_cake")
            || identifier.ends_with("_copper_door") || identifier.ends_with("_copper_golem_statue")
            || identifier.starts_with("minecraft:potted_")
            || matches!(identifier,
                "minecraft:comparator" | "minecraft:sunflower" | "minecraft:lilac"
                | "minecraft:rose_bush" | "minecraft:peony" | "minecraft:tall_grass"
                | "minecraft:large_fern" | "minecraft:chorus_plant" | "minecraft:chorus_flower"
                | "minecraft:torchflower_crop" | "minecraft:pitcher_crop"
                | "minecraft:pitcher_plant" | "minecraft:beetroots") {
            return PistonBehavior::Destroy;
        }
        PistonBehavior::Normal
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
    #[allow(dead_code)]
    fn load_gzip_nbt(path: &str) -> Result<Value, String> {
        // Get the path relative to the crate root
        let manifest_dir = env!("CARGO_MANIFEST_DIR");
        let full_path = std::path::Path::new(manifest_dir)
            .parent() // geyserite-core/
            .and_then(|p| p.parent()) // crates/
            .map(|p| p.join(path))
            .ok_or_else(|| "Failed to construct path".to_string())?;

        // Read the file
        let file = std::fs::File::open(&full_path)
            .map_err(|e| format!("Failed to open {}: {}", full_path.display(), e))?;

        // Decompress GZIP
        let mut decoder = GzDecoder::new(file);
        let mut decompressed = Vec::new();
        decoder
            .read_to_end(&mut decompressed)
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
        decoder
            .read_to_end(&mut decompressed)
            .map_err(|e| format!("Failed to decompress {}: {}", full_path.display(), e))?;

        // Parse NBT (little endian for Bedrock)
        let value: Value = from_le_bytes(&mut decompressed.as_slice())
            .map_err(|e| format!("Failed to parse NBT from {}: {:?}", full_path.display(), e))?;

        Ok(value)
    }

    /// Convert a valence_nbt Compound (the block_palette root) into LE network NBT bytes
    /// for the StartGamePacket's blockPalette field.
    ///
    /// CloudburstMC v388+ writes `helper.writeTag(buffer, packet.getBlockPalette())`
    /// where blockPalette is NbtList<NbtMap>. writeTag writes in **network** NBT format:
    /// - Tag type byte (9 = List)
    /// - Name: VarInt length (0) + empty string
    /// - List element type (10 = Compound)
    /// - Element count (i32 LE)
    /// - Each compound entry (string lengths as VarInt)
    ///
    /// The palette root compound has key "blocks" → List of Compounds.
    fn serialize_block_palette_to_le_nbt(palette: &vnbt::Compound) -> Vec<u8> {
        let blocks = match palette.get("blocks") {
            Some(vnbt::Value::List(vnbt::List::Compound(list))) => list,
            _ => {
                tracing::error!("Block palette missing 'blocks' compound list");
                return Vec::new();
            }
        };

        let mut buf = Vec::with_capacity(512 * 1024); // ~500KB typical

        // Write root tag header: TAG_List (9), empty name (VarInt length = 0)
        buf.push(9); // TAG_List
        write_unsigned_varint_vec(&mut buf, 0); // Empty name (network NBT: VarInt)

        // List header: element type (10 = Compound), count (zigzag32 VarInt)
        buf.push(10); // TAG_Compound elements
        write_zigzag32_varint_vec(&mut buf, blocks.len() as i32);

        // Write each block entry compound
        for block in blocks {
            Self::write_le_compound(&mut buf, block);
            buf.push(0); // End tag for this compound
        }

        tracing::info!(
            "Serialized block palette: {} entries, {} bytes",
            blocks.len(),
            buf.len()
        );
        buf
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

/// The frames that hold neither a map nor a photo
fn item_frames(blocks: &[BedrockBlock]) -> HashMap<(bool, i32), u32> {
    let off = |block: &BedrockBlock, state: &str| {
        matches!(block.states.get(state), Some(BedrockBlockStateValue::Byte(0)))
    };
    let mut frames = HashMap::new();
    for block in blocks {
        let glow = match block.identifier.as_str() {
            "minecraft:frame" => false,
            "minecraft:glow_frame" => true,
            _ => continue,
        };
        if !off(block, "item_frame_map_bit") || !off(block, "item_frame_photo_bit") {
            continue;
        }
        if let Some(BedrockBlockStateValue::Int(facing)) = block.states.get("facing_direction") {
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
    fn test_collision_resource_and_chest_teleport_adjustment_are_loaded() {
        let nbt =
            BlockRegistryPopulator::load_gzip_nbt_valence("resources/mappings/collisions.nbt")
                .expect("26.2 collisions.nbt should load");
        let (indices, shapes) = BlockRegistryPopulator::parse_collision_data(&nbt)
            .expect("26.2 collision data should parse");
        assert!(indices.len() > 29_000, "expected every Java block state");
        assert!(shapes.len() > 100, "expected shared collision shapes");

        crate::registry::Registries::load();
        let identifiers = JAVA_ID_TO_IDENTIFIER
            .get()
            .expect("Java block identifiers should be loaded")
            .read();
        let chest_state = identifiers
            .iter()
            .find_map(|(id, identifier)| (identifier == "minecraft:chest").then_some(*id))
            .expect("chest state should exist");
        let trapped_chest_state = identifiers
            .iter()
            .find_map(|(id, identifier)| (identifier == "minecraft:trapped_chest").then_some(*id))
            .expect("trapped chest state should exist");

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
                assert_eq!(block.identifier == "minecraft:glow_frame", glow);
                assert!(found.insert(id));
            }
        }
    }

    #[test]
    fn test_full_block_registry_population() {
        // Initialize the registries
        crate::registry::Registries::load();

        // Check Java blocks were loaded
        let java_blocks_count = BlockRegistries::java_blocks().len();
        println!("Loaded {} Java block mappings", java_blocks_count);

        // Check Bedrock blocks were loaded
        if let Some(mappings) = BlockRegistries::get_default_mappings() {
            println!(
                "Loaded {} Bedrock block states",
                mappings.bedrock_block_count
            );
            println!("Air runtime ID: {}", mappings.bedrock_air.runtime_id);
            println!("Water runtime ID: {}", mappings.bedrock_water_id);

            // Test a few known blocks
            let stone_bedrock = mappings.get_bedrock_block(1);
            println!("Java ID 1 -> Bedrock: {}", stone_bedrock.identifier);
        }
    }

    #[test]
    fn test_lectern_has_book_derivation() {
        // Initialize the registries (idempotent - other tests in this module do the same).
        crate::registry::Registries::load();

        // `minecraft:lectern`'s Java block state range per resources/mappings/items.json
        // ("firstBlockRuntimeId": 20784, "lastBlockRuntimeId": 20799 - 16 states: 4 facings x
        // has_book x powered). Base shifted from the pre-`upstream/GeyserMC/mappings@efe0f2c`
        // value of 20582 because that pin (Java 26.1/26.2 mappings) inserts new block states
        // earlier in the global Java block-state ID space (e.g. the copper-block family
        // reorganization and new Sulfur/Cinnabar block states) - expected, version-correct
        // movement, not a bug; re-derived directly from the new pin's items.json.
        let lectern_states: Vec<(i32, bool)> = (20784..=20799)
            .map(|id| {
                (
                    id,
                    BlockRegistries::lectern_has_book()
                        .get(&id)
                        .unwrap_or(false),
                )
            })
            .collect();

        // Every lectern state must have been registered.
        for id in 20784..=20799 {
            assert!(
                BlockRegistries::lectern_has_book().get(&id).is_some(),
                "expected java block state {id} to be registered as a lectern"
            );
        }

        // Expected has_book sequence, derived directly from Java's
        // `Blocks.LECTERN`/`Block.Builder#build()` combinatorial ordering (facing outermost,
        // then has_book, then powered - see the derivation comment in
        // `register_java_blocks` above) and cross-checked against the literal state list in
        // `upstream/GeyserMC/mappings/interactions.json`'s `minecraft:lectern[...]` entries:
        // per facing value, the first two states (powered=true/false) have has_book=true, the
        // next two have has_book=false.
        let expected: Vec<bool> = (0..16).map(|offset: i32| offset % 4 < 2).collect();
        let actual: Vec<bool> = lectern_states
            .iter()
            .map(|(_, has_book)| *has_book)
            .collect();
        assert_eq!(
            actual, expected,
            "has_book pattern must repeat [true,true,false,false] per facing group of 4 states"
        );

        // A non-lectern block state must never appear in this registry.
        // Java ID 1 is stone in vanilla's block state list (used by other tests in this file).
        assert!(BlockRegistries::lectern_has_book().get(&1).is_none());
    }

    #[test]
    fn test_chest_type_and_facing_derivation() {
        // Initialize the registries (idempotent - other tests in this module do the same).
        crate::registry::Registries::load();

        // `HORIZONTAL_FACING`/`CHEST_TYPE`/`WATERLOGGED` ordering per every `ChestBlock`'s
        // builder chain in `Blocks.java` (facing outermost, then chest_type, then
        // waterlogged fastest) - see the chest derivation comment above
        // `register_bedrock_blocks`.
        let expected_type_for_offset =
            |offset: i32| -> ChestType { ChestType::VALUES[((offset / 2) % 3) as usize] };
        let expected_facing_for_offset =
            |offset: i32| -> Direction { CHEST_FACING_ORDER[((offset / 6) % 4) as usize] };

        // Verify against `resources/mappings/items.json`'s exact `firstBlockRuntimeId`/
        // `lastBlockRuntimeId` ranges (24 states each: 4 facings x 3 chest types x 2
        // waterlogged) for a representative sample: plain chest, trapped chest, and one
        // copper variant. Bases below are re-derived from `upstream/GeyserMC/mappings@efe0f2c`
        // (Java 26.1/26.2 mappings) - they shifted from the pre-bump values (3786/11005/26893)
        // because that pin inserts new block states earlier in the global Java block-state ID
        // space (copper-block family reorganization, new Sulfur/Cinnabar states); each range's
        // width (24) is unchanged, confirming this is a pure base-offset shift, not a
        // structural change to these blocks.
        let ranges: &[(&str, std::ops::RangeInclusive<i32>)] = &[
            ("minecraft:chest", 3987..=4010),
            ("minecraft:trapped_chest", 11207..=11230),
            // Copper chest uses the identical `Blocks.java` `ChestBlock` builder chain as
            // chest/trapped_chest, but (per the derivation comment's cross-check note) isn't
            // independently listed in `interactions.json` - confirming its range width is 24
            // and the formula holds is the best available confirmation for this block short
            // of a second literal source.
            ("minecraft:copper_chest", 29568..=29591),
        ];

        for (identifier, range) in ranges {
            assert_eq!(
                range.clone().count(),
                24,
                "{identifier} must have exactly 24 states"
            );
            let base = *range.start();
            for id in range.clone() {
                let offset = id - base;
                assert_eq!(
                    BlockRegistries::chest_type().get(&id),
                    Some(expected_type_for_offset(offset)),
                    "{identifier} state {id} (offset {offset}) chest_type mismatch"
                );
                assert_eq!(
                    BlockRegistries::chest_horizontal_facing().get(&id),
                    Some(expected_facing_for_offset(offset)),
                    "{identifier} state {id} (offset {offset}) facing mismatch"
                );
            }
        }

        // Cross-check the full literal ordering for `minecraft:chest` against
        // `upstream/GeyserMC/mappings/interactions.json`'s `minecraft:chest[facing=...,
        // type=...,waterlogged=...]` entries (24 states, facing outermost, then type, then
        // waterlogged) - same rigor as `test_lectern_has_book_derivation` above.
        let expected_chest_sequence: [(Direction, ChestType); 24] = [
            (Direction::North, ChestType::Single),
            (Direction::North, ChestType::Single),
            (Direction::North, ChestType::Left),
            (Direction::North, ChestType::Left),
            (Direction::North, ChestType::Right),
            (Direction::North, ChestType::Right),
            (Direction::South, ChestType::Single),
            (Direction::South, ChestType::Single),
            (Direction::South, ChestType::Left),
            (Direction::South, ChestType::Left),
            (Direction::South, ChestType::Right),
            (Direction::South, ChestType::Right),
            (Direction::West, ChestType::Single),
            (Direction::West, ChestType::Single),
            (Direction::West, ChestType::Left),
            (Direction::West, ChestType::Left),
            (Direction::West, ChestType::Right),
            (Direction::West, ChestType::Right),
            (Direction::East, ChestType::Single),
            (Direction::East, ChestType::Single),
            (Direction::East, ChestType::Left),
            (Direction::East, ChestType::Left),
            (Direction::East, ChestType::Right),
            (Direction::East, ChestType::Right),
        ];
        for (offset, (facing, chest_type)) in expected_chest_sequence.iter().enumerate() {
            let id = 3987 + offset as i32;
            assert_eq!(
                BlockRegistries::chest_horizontal_facing().get(&id),
                Some(*facing)
            );
            assert_eq!(BlockRegistries::chest_type().get(&id), Some(*chest_type));
        }

        // Non-chest block states must never appear in either registry.
        // Java ID 1 is stone in vanilla's block state list (used by other tests in this file).
        assert!(BlockRegistries::chest_type().get(&1).is_none());
        assert!(BlockRegistries::chest_horizontal_facing().get(&1).is_none());
        // `minecraft:ender_chest` is a plain `Block`, not a `ChestBlock` - it must not appear
        // either, even though it's adjacent to chest concerns. Base re-derived from
        // `upstream/GeyserMC/mappings@efe0f2c` items.json (shifted from 9374 pre-bump; width
        // unchanged at 8 states).
        for id in 9575..=9582 {
            assert!(
                BlockRegistries::chest_type().get(&id).is_none(),
                "ender_chest state {id} must not have CHEST_TYPE"
            );
        }
    }

    #[test]
    fn test_shulker_box_facing_derivation() {
        // Initialize the registries (idempotent - other tests in this module do the same).
        crate::registry::Registries::load();

        let mappings = BlockRegistries::get_default_mappings()
            .expect("block mappings must be loaded for this test");

        // Discover each shulker box color's base ID dynamically (the minimum Java state ID for
        // that identifier) rather than hardcoding global IDs that shift across mappings pin
        // bumps - see the chest derivation test above for why those need re-deriving each bump.
        let mut bases_by_identifier: std::collections::HashMap<&str, i32> = std::collections::HashMap::new();
        for mapping in mappings.blocks.values() {
            if mapping.identifier.ends_with("shulker_box") {
                bases_by_identifier
                    .entry(mapping.identifier.as_str())
                    .and_modify(|base| *base = (*base).min(mapping.java_id))
                    .or_insert(mapping.java_id);
            }
        }

        // All 17 identifiers (plain + 16 dyed colors) must be present.
        assert_eq!(
            bases_by_identifier.len(),
            17,
            "expected 17 shulker box identifiers, found {}: {:?}",
            bases_by_identifier.len(),
            bases_by_identifier.keys().collect::<Vec<_>>()
        );

        for (identifier, base) in &bases_by_identifier {
            for (offset, expected_facing) in SHULKER_BOX_FACING_ORDER.iter().enumerate() {
                let id = base + offset as i32;
                assert_eq!(
                    BlockRegistries::shulker_box_facing().get(&id),
                    Some(*expected_facing),
                    "{identifier} state {id} (offset {offset}) facing mismatch"
                );
            }
        }

        // A non-shulker-box block state must never appear in this registry.
        assert!(BlockRegistries::shulker_box_facing().get(&1).is_none());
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

    /// Verifies the `OPEN`/`POWERED`/`comparator_compare_mode` derivation added alongside
    /// `has_book`/`chest_type` above. Ranges below were confirmed against this port's actual
    /// populated data (contiguous, correctly sized per the `Blocks.java` combinatorial math in
    /// the derivation comment) before being hardcoded here as expected values.
    ///
    /// Bases re-derived from `upstream/GeyserMC/mappings@efe0f2c` (Java 26.1/26.2 mappings)
    /// after the submodule pin bump - each shifted from its pre-bump value because that pin
    /// inserts new block states earlier in the global Java block-state ID space (copper-block
    /// family reorganization, new Sulfur/Cinnabar states), but every range's width is unchanged,
    /// confirming these are pure base-offset shifts, not structural changes to these blocks.
    #[test]
    fn test_door_trapdoor_button_lever_comparator_derivation() {
        crate::registry::Registries::load();

        // `minecraft:iron_door`: 64 contiguous states (facing x half x hinge x open x powered),
        // POWERED fastest (period 1), OPEN next (period 2) - so `open` alternates every 2 states.
        // (was 6596..=6659 pre-bump)
        for id in 6797..=6860 {
            let offset = id - 6797;
            let expected_open = (offset / 2) % 2 == 0;
            assert_eq!(
                BlockRegistries::open().get(&id),
                Some(expected_open),
                "iron_door state {id} (offset {offset}) open mismatch"
            );
        }

        // `minecraft:iron_trapdoor`: 64 contiguous states, WATERLOGGED fastest (period 1),
        // POWERED next (period 2), OPEN next (period 4). (was 12365..=12428 pre-bump)
        for id in 12567..=12630 {
            let offset = id - 12567;
            let expected_open = (offset / 4) % 2 == 0;
            assert_eq!(
                BlockRegistries::open().get(&id),
                Some(expected_open),
                "iron_trapdoor state {id} (offset {offset}) open mismatch"
            );
        }

        // `minecraft:lever`: 24 contiguous states (attach_face x facing x powered), POWERED
        // fastest (period 1). (was 6570..=6593 pre-bump)
        for id in 6771..=6794 {
            let offset = id - 6771;
            let expected_powered = offset % 2 == 0;
            assert_eq!(
                BlockRegistries::powered().get(&id),
                Some(expected_powered),
                "lever state {id} (offset {offset}) powered mismatch"
            );
        }

        // `minecraft:stone_button`: 24 contiguous states, same structure as lever.
        // (was 6694..=6717 pre-bump)
        for id in 6895..=6918 {
            let offset = id - 6895;
            let expected_powered = offset % 2 == 0;
            assert_eq!(
                BlockRegistries::powered().get(&id),
                Some(expected_powered),
                "stone_button state {id} (offset {offset}) powered mismatch"
            );
        }

        // Comparator: 16 contiguous states (facing x mode x powered), POWERED fastest (period 1),
        // MODE_COMPARATOR next (period 2, values ["compare","subtract"] - index 0 = compare).
        // Also cross-checks that both `bedrock_identifier`-split halves
        // ("powered_comparator"/"unpowered_comparator") resolve through the same base, since
        // POWERED alternates every single ID within this range. (was 11061..=11076 pre-bump)
        for id in 11263..=11278 {
            let offset = id - 11263;
            let expected_compare = (offset / 2) % 2 == 0;
            assert_eq!(
                BlockRegistries::comparator_compare_mode().get(&id),
                Some(expected_compare),
                "comparator state {id} (offset {offset}) compare-mode mismatch"
            );
        }

        // A block with none of these properties must never appear in any of the three registries.
        assert!(BlockRegistries::open().get(&1).is_none());
        assert!(BlockRegistries::powered().get(&1).is_none());
        assert!(BlockRegistries::comparator_compare_mode().get(&1).is_none());
    }

    /// Regression coverage for Geyser 26.2's `ChaosCubedConverter`: older palettes substitute
    /// the Sulfur/Cinnabar families rather than silently resolving them to air, while v1001 and
    /// v2168 keep the native definitions. This also proves all five `PaletteVersion` tables were
    /// registered rather than one palette being reused for every protocol.
    #[test]
    fn test_26_2_block_palette_remaps_are_versioned_and_non_air() {
        crate::registry::Registries::load();
        let java_identifiers = JAVA_ID_TO_IDENTIFIER
            .get()
            .expect("Java block identifiers should be loaded")
            .read();

        for (java_identifier, fallback_identifier) in [
            ("minecraft:sulfur", "minecraft:yellow_concrete"),
            ("minecraft:cinnabar", "minecraft:red_concrete"),
        ] {
            let java_state = java_identifiers
                .iter()
                .find_map(|(id, identifier)| (identifier == java_identifier).then_some(*id))
                .expect("26.2 Java block state should be present");

            for protocol in [BEDROCK_V924, BEDROCK_V944, BEDROCK_V975] {
                let mappings = BlockRegistries::get_mappings(protocol)
                    .expect("fallback block palette should be registered");
                let mapped = mappings.get_bedrock_block(java_state);
                assert_eq!(mapped.identifier, fallback_identifier, "v{protocol}");
                assert_ne!(mapped.identifier, "minecraft:air", "v{protocol}");
            }

            for protocol in [BEDROCK_V1001, BEDROCK_V2168, BEDROCK_V2169, BEDROCK_V2193, BEDROCK_V2225, BEDROCK_V2259] {
                let native_mappings = BlockRegistries::get_mappings(protocol)
                    .expect("native block palette should be registered");
                let native = native_mappings.get_bedrock_block(java_state);
                assert_eq!(native.identifier, java_identifier, "v{protocol} should be native");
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
        let java = JAVA_ID_TO_IDENTIFIER.get().unwrap().read();
        let entries = BLOCKS_NBT.get().unwrap().read();
        for PaletteVersion { protocol_version: protocol, remapper, .. } in PALETTE_VERSIONS {
            let mappings = BlockRegistries::get_mappings(protocol).unwrap();
            for (id, entry) in entries.iter().enumerate() {
                let name = match entry.get("bedrock_identifier") {
                    Some(vnbt::Value::String(name)) => format!("minecraft:{name}"),
                    _ => java[&(id as i32)].clone(),
                };
                let states = match entry.get("state") {
                    Some(vnbt::Value::Compound(states)) => BlockRegistryPopulator::compound_to_state_string(states),
                    _ => String::new(),
                };
                let sent = &mappings.java_to_bedrock[id];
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
                assert_eq!((sent.identifier.clone(), sent_states.join(",")), remapper(&name, states), "v{protocol} {id}");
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
                assert!(mappings.bedrock_blocks.iter().any(|block| block.identifier == *name), "{name}");
            }
        }
    }

    #[test]
    fn piston_behavior_decoder_matches_java_push_reaction_families() {
        assert_eq!(
            BlockRegistryPopulator::vanilla_piston_behavior("minecraft:obsidian"),
            PistonBehavior::Normal
        );
        assert_eq!(
            BlockRegistryPopulator::vanilla_piston_behavior("minecraft:piston"),
            PistonBehavior::Block
        );
        assert_eq!(
            BlockRegistryPopulator::vanilla_piston_behavior("minecraft:oak_sapling"),
            PistonBehavior::Destroy
        );
        assert_eq!(
            BlockRegistryPopulator::vanilla_piston_behavior("minecraft:red_glazed_terracotta"),
            PistonBehavior::PushOnly
        );
        // These individual entries do not share an identifier suffix. They
        // guard the source-decoded `Blocks.java` dataset against falling back
        // to a hand-wavy material classifier.
        for identifier in [
            "minecraft:allium",
            "minecraft:potted_azure_bluet",
            "minecraft:chorus_plant",
            "minecraft:shulker_box",
            "minecraft:lantern",
            "minecraft:mangrove_propagule",
        ] {
            assert_eq!(
                BlockRegistryPopulator::vanilla_piston_behavior(identifier),
                PistonBehavior::Destroy,
                "{identifier}"
            );
        }
    }

    #[test]
    fn register_block_hardness_loads_known_values() {
        crate::level::block::blocks::clear_blocks();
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
