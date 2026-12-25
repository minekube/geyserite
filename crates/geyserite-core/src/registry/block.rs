//! Block registries - manages block mappings between Java and Bedrock
//!
//! Ported from: org/geysermc/geyser/registry/BlockRegistries.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/registry/BlockRegistries.java
//!
//! This module contains:
//! - Java to Bedrock block state mappings
//! - Block identifier lookups
//! - Waterlogged block handling

use once_cell::sync::Lazy;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};

use super::custom_types::CustomSkull;
use super::types::{BedrockBlock, BlockMapping, BlockMappings};
use super::{MappedRegistry, VersionedRegistry};
use crate::level::block::property::ChestType;
use crate::level::physics::Direction;
use crate::translator::collision::block_collision::BlockCollision;

pub use crate::network::DEFAULT_BEDROCK_PROTOCOL;

/// Block registries holder
///
/// Based on Java's BlockRegistries class
pub struct BlockRegistries;

impl BlockRegistries {
    /// Java block state ID to block mapping
    ///
    /// Based on JAVA_BLOCKS in Java
    pub fn java_blocks() -> &'static MappedRegistry<i32, BlockMapping> {
        static REGISTRY: Lazy<MappedRegistry<i32, BlockMapping>> = Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Block identifier to Java block state ID
    ///
    /// Based on JAVA_IDENTIFIER_TO_ID in Java
    pub fn java_identifier_to_id() -> &'static MappedRegistry<String, i32> {
        static REGISTRY: Lazy<MappedRegistry<String, i32>> = Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Canonical Java block identifier for every Java *state* ID. This is
    /// intentionally separate from the Java-to-Bedrock mapping identifier:
    /// piston behavior and generated piston-head states must classify the Java
    /// block even when it maps to a differently named Bedrock palette entry.
    pub fn java_state_identifiers() -> &'static MappedRegistry<i32, String> {
        static REGISTRY: Lazy<MappedRegistry<i32, String>> = Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Versioned block mappings (protocol version specific)
    ///
    /// Based on BLOCKS in Java
    pub fn blocks() -> &'static VersionedRegistry<Arc<BlockMappings>> {
        static REGISTRY: Lazy<VersionedRegistry<Arc<BlockMappings>>> = Lazy::new(VersionedRegistry::new);
        &REGISTRY
    }

    /// Bedrock runtime ID to Java block state ID
    ///
    /// Based on BEDROCK_TO_JAVA_BLOCKS in Java
    pub fn bedrock_to_java() -> &'static VersionedRegistry<MappedRegistry<i32, i32>> {
        static REGISTRY: Lazy<VersionedRegistry<MappedRegistry<i32, i32>>> =
            Lazy::new(VersionedRegistry::new);
        &REGISTRY
    }

    /// The player heads that the server owner has defined as blocks, by the hash of their skin
    pub fn custom_skulls() -> &'static MappedRegistry<String, Arc<CustomSkull>> {
        static REGISTRY: Lazy<MappedRegistry<String, Arc<CustomSkull>>> =
            Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// The same, always in the same order
    pub fn sorted_custom_skulls() -> Vec<Arc<CustomSkull>> {
        let mut hashes = Self::custom_skulls().iter_keys();
        hashes.sort_unstable();
        hashes.iter().filter_map(|hash| Self::custom_skulls().get(hash)).collect()
    }

    /// Waterlogged block states (Java block state IDs that are waterlogged)
    pub fn waterlogged_states() -> &'static MappedRegistry<i32, bool> {
        static REGISTRY: Lazy<MappedRegistry<i32, bool>> = Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Water block levels (Java block state ID -> level 0-15)
    ///
    /// Level 0 = source, 1-7 = flowing, 8-15 = falling (8 = falling source, 9-15 = falling flow)
    pub fn water_levels() -> &'static MappedRegistry<i32, i32> {
        static REGISTRY: Lazy<MappedRegistry<i32, i32>> = Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Lava block levels (Java block state ID -> level 0-15)
    ///
    /// Level 0 = source, 1-7 = flowing, 8-15 = falling (8 = falling source, 9-15 = falling flow)
    pub fn lava_levels() -> &'static MappedRegistry<i32, i32> {
        static REGISTRY: Lazy<MappedRegistry<i32, i32>> = Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Java `Properties.EXTENDED` for normal and sticky piston states.
    ///
    /// `BlockStateValues.canPistonMoveBlock` needs this exact property: an
    /// extended piston is immovable, while the same base block in its
    /// retracted state can be pushed. Populated from the Bedrock palette's
    /// piston-state equivalent when block mappings are loaded.
    pub fn piston_extended() -> &'static MappedRegistry<i32, bool> {
        static REGISTRY: Lazy<MappedRegistry<i32, bool>> = Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Java `Block#pushReaction()` decoded for every Java block state during
    /// registry population. Consumers must use this state-keyed registry,
    /// never re-infer piston semantics from an identifier at movement time.
    pub fn piston_behavior() -> &'static MappedRegistry<i32, crate::level::physics::PistonBehavior> {
        static REGISTRY: Lazy<MappedRegistry<i32, crate::level::physics::PistonBehavior>> =
            Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Lectern `has_book` block state property (Java block state ID -> `Properties.HAS_BOOK`)
    ///
    /// Presence of a Java block state ID in this map means that state is a `minecraft:lectern`
    /// block. There's no per-property Java block state decoder in this port (see
    /// `crate::level::block::chest_block::BlockState::get_chest_type` for the same gap on
    /// chests), so this is populated directly from the raw state ordering during block registry
    /// load - see `BlockRegistryPopulator::register_java_blocks` for the derivation.
    ///
    /// Based on `Properties.HAS_BOOK`, read via `LecternBlock#updateBlock`/`#createTag` in Java.
    pub fn lectern_has_book() -> &'static MappedRegistry<i32, bool> {
        static REGISTRY: Lazy<MappedRegistry<i32, bool>> = Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// `OPEN` block state property (Java block state ID -> `Properties.OPEN`), populated for
    /// every door/trapdoor/fence_gate block state.
    ///
    /// Same gap and same derivation approach as [`BlockRegistries::lectern_has_book`] - see
    /// `BlockRegistryPopulator::register_bedrock_blocks`'s door/trapdoor/fence_gate derivation
    /// comment for the exact per-family combinatorial math. Consumed by
    /// [`crate::translator::sound::block::OpenableSoundInteractionTranslator`].
    ///
    /// Based on `Properties.OPEN`, read via `OpenableSoundInteractionTranslator#translate` in Java.
    pub fn open() -> &'static MappedRegistry<i32, bool> {
        static REGISTRY: Lazy<MappedRegistry<i32, bool>> = Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// `POWERED` block state property (Java block state ID -> `Properties.POWERED`), populated
    /// for `minecraft:lever` and every button block state.
    ///
    /// Same gap and same derivation approach as [`BlockRegistries::lectern_has_book`]. Doors,
    /// trapdoors, fence gates, and comparators also have a `POWERED` property in Java, but nothing
    /// in this port reads it for those block types (only [`BlockRegistries::open`] /
    /// [`BlockRegistries::comparator_compare_mode`] are needed there), so it's intentionally only
    /// populated for lever/button here. Consumed by
    /// [`crate::translator::sound::block::LeverSoundInteractionTranslator`] and
    /// [`crate::translator::sound::block::ButtonSoundInteractionTranslator`].
    ///
    /// Based on `Properties.POWERED`, read via `LeverSoundInteractionTranslator#translate` /
    /// `ButtonSoundInteractionTranslator#translate` in Java.
    pub fn powered() -> &'static MappedRegistry<i32, bool> {
        static REGISTRY: Lazy<MappedRegistry<i32, bool>> = Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Comparator `MODE_COMPARATOR` block state property (Java block state ID -> `true` when
    /// `Properties.MODE_COMPARATOR` is `"compare"`, `false` when `"subtract"`), populated for
    /// every `minecraft:comparator` block state.
    ///
    /// Same gap and same derivation approach as [`BlockRegistries::lectern_has_book`]. Consumed by
    /// [`crate::translator::sound::block::ComparatorSoundInteractionTranslator`].
    ///
    /// Based on `Properties.MODE_COMPARATOR.equals("compare")`, read via
    /// `ComparatorSoundInteractionTranslator#translate` in Java.
    pub fn comparator_compare_mode() -> &'static MappedRegistry<i32, bool> {
        static REGISTRY: Lazy<MappedRegistry<i32, bool>> = Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Chest `CHEST_TYPE` block state property (Java block state ID -> `Properties.CHEST_TYPE`)
    ///
    /// Populated only for Java block states belonging to a `ChestBlock`-family block - see
    /// `crate::level::block::chest_block::CHEST_BLOCK_IDENTIFIERS` for the exact list (plain
    /// chest, trapped chest, and the eight copper chest variants). Presence of a Java block
    /// state ID in this map means that state belongs to one of those blocks; absence means
    /// it doesn't (or the block registry hasn't been populated yet).
    ///
    /// Same gap and same workaround as [`BlockRegistries::lectern_has_book`]: there's no
    /// generic per-property Java block state decoder in this port, so this is populated
    /// directly from the raw combinatorial state ordering during block registry load - see
    /// `BlockRegistryPopulator::register_bedrock_blocks` for the derivation.
    ///
    /// Based on `Properties.CHEST_TYPE`, read via the `BlockInventoryHolder#isValidBlock`
    /// override in `SingleChestInventoryTranslator`'s Java constructor.
    pub fn chest_type() -> &'static MappedRegistry<i32, ChestType> {
        static REGISTRY: Lazy<MappedRegistry<i32, ChestType>> = Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Chest `HORIZONTAL_FACING` block state property (Java block state ID ->
    /// `Properties.HORIZONTAL_FACING`)
    ///
    /// Same population scope, derivation approach, and Java source as
    /// [`BlockRegistries::chest_type`] - the two are always populated together for the same
    /// set of Java block state IDs.
    pub fn chest_horizontal_facing() -> &'static MappedRegistry<i32, Direction> {
        static REGISTRY: Lazy<MappedRegistry<i32, Direction>> = Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Shulker box `Properties.FACING` block state property (Java block state ID -> `Direction`).
    ///
    /// Same population scope, derivation approach, and Java source pattern as
    /// [`BlockRegistries::chest_type`]/[`BlockRegistries::chest_horizontal_facing`], derived in
    /// `BlockRegistryPopulator::register_bedrock_blocks` for all 17 shulker box color
    /// identifiers. Consumed by `ShulkerBoxBlockEntityTranslator` to set the block entity's
    /// "facing" byte (Bedrock stores this in the block actor, not the block state).
    pub fn shulker_box_facing() -> &'static MappedRegistry<i32, Direction> {
        static REGISTRY: Lazy<MappedRegistry<i32, Direction>> = Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Java block state identifier to ID mapping
    ///
    /// Maps block state strings like "minecraft:stone[variant=granite]" to Java IDs.
    /// Based on JAVA_BLOCK_STATE_IDENTIFIER_TO_ID in Java
    pub fn java_block_state_identifier_to_id() -> &'static OnceLock<HashMap<String, i32>> {
        static REGISTRY: OnceLock<HashMap<String, i32>> = OnceLock::new();
        &REGISTRY
    }

    /// The Java block states a click always does something with, so the item in the hand isn't used
    ///
    /// Ported from: `BlockRegistries.INTERACTIVE`
    pub fn interactive() -> &'static OnceLock<HashSet<i32>> {
        static REGISTRY: OnceLock<HashSet<i32>> = OnceLock::new();
        &REGISTRY
    }

    /// Like [`Self::interactive`], but only for players who may build
    ///
    /// Ported from: `BlockRegistries.INTERACTIVE_MAY_BUILD`
    pub fn interactive_may_build() -> &'static OnceLock<HashSet<i32>> {
        static REGISTRY: OnceLock<HashSet<i32>> = OnceLock::new();
        &REGISTRY
    }

    /// Get block mappings for a specific protocol version
    pub fn get_mappings(protocol_version: i32) -> Option<Arc<BlockMappings>> {
        Self::blocks().get(protocol_version)
    }

    /// Get block mappings for the default protocol version.
    ///
    /// Only for identifiers and states. Runtime IDs differ between versions, so whatever is
    /// sent to a client has to come from `GeyserSession::block_mappings()`.
    pub fn get_default_mappings() -> Option<Arc<BlockMappings>> {
        Self::get_mappings(DEFAULT_BEDROCK_PROTOCOL)
    }

    /// Get the Bedrock block for a Java block state ID
    pub fn get_bedrock_block(java_id: i32, protocol_version: i32) -> Option<BedrockBlock> {
        Self::get_mappings(protocol_version)
            .map(|mappings| mappings.get_bedrock_block(java_id).clone())
    }

    /// Block collision data indexed by Java block state ID
    ///
    /// Based on COLLISIONS in Java
    pub fn collisions() -> &'static MappedRegistry<i32, BlockCollision> {
        static REGISTRY: Lazy<MappedRegistry<i32, BlockCollision>> = Lazy::new(MappedRegistry::new);
        &REGISTRY
    }

    /// Get collision for a Java block state ID
    ///
    /// Returns None if the block has no collision (air, passthrough blocks)
    pub fn get_collision(block_id: i32) -> Option<BlockCollision> {
        Self::collisions().get(&block_id)
    }

    /// Load all block registries
    ///
    /// This should be called during Geyser initialization.
    /// Data is loaded from the block palette NBT files.
    pub fn load() {
        // Initialize default block mappings with air
        let default_mappings = BlockMappings {
            bedrock_air: BedrockBlock::default(),
            bedrock_water_id: 0,
            bedrock_moving_block: BedrockBlock::default(),
            bedrock_block_count: 0,
            bedrock_blocks: Vec::new(),
            java_to_bedrock: Vec::new(),
            blocks: Default::default(),
            bedrock_to_java: Default::default(),
            block_palette_nbt: Vec::new(),
            custom_block_properties: Vec::new(),
            custom_states: HashMap::new(),
            item_frames: HashMap::new(),
        };

        Self::blocks().register(DEFAULT_BEDROCK_PROTOCOL, Arc::new(default_mappings));

        tracing::info!("Block registries initialized (skeleton - awaiting full data load)");

        // Note: Full block mappings require loading from resources/blocks/*.json and
        // block_palette.*.nbt files. This involves:
        // 1. Reading NBT data from Geyser's resource files (block_palette.nbt)
        // 2. Parsing block state definitions from blocks.json
        // 3. Building Java->Bedrock mappings (java_to_bedrock Vec)
        // 4. Building Bedrock->Java mappings (bedrock_to_java HashMap)
        // See: BlockRegistryPopulator.java in Java Geyser for full loading logic.
    }
}
