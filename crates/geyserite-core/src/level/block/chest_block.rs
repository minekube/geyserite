//! Chest block type
//!
//! Ported from: org/geysermc/geyser/level/block/type/ChestBlock.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/ChestBlock.java

/// Java identifiers for every `ChestBlock`-family block.
///
/// Mirrors every `new ChestBlock(...)` construction in
/// `org/geysermc/geyser/level/block/Blocks.java`: plain chest, trapped chest, and the eight
/// copper chest variants. All ten register their block-state properties in the identical
/// order (`HORIZONTAL_FACING` then `CHEST_TYPE` then `WATERLOGGED`), which is what lets
/// `BlockRegistryPopulator::register_bedrock_blocks` derive `CHEST_TYPE`/`HORIZONTAL_FACING`
/// for all of them the same way - see that function's chest derivation comment for the full
/// reasoning and the cross-checks backing it.
///
/// `minecraft:ender_chest` is deliberately excluded - it is a plain `Block`, not a
/// `ChestBlock`, and has no `CHEST_TYPE`/`HORIZONTAL_FACING` state at all.
pub const CHEST_BLOCK_IDENTIFIERS: &[&str] = &[
    "minecraft:chest",
    "minecraft:trapped_chest",
    "minecraft:copper_chest",
    "minecraft:exposed_copper_chest",
    "minecraft:weathered_copper_chest",
    "minecraft:oxidized_copper_chest",
    "minecraft:waxed_copper_chest",
    "minecraft:waxed_exposed_copper_chest",
    "minecraft:waxed_weathered_copper_chest",
    "minecraft:waxed_oxidized_copper_chest",
];

/// Whether `identifier` names a `ChestBlock`-family block (see [`CHEST_BLOCK_IDENTIFIERS`]).
pub fn is_chest_block_identifier(identifier: &str) -> bool {
    CHEST_BLOCK_IDENTIFIERS.contains(&identifier)
}
