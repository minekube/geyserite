//! Block state value extraction utilities
//!
//! Ported from: org/geysermc/geyser/level/block/BlockStateValues.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/BlockStateValues.java
//!
//! Provides methods to extract specific values from block states like
//! water level, piston properties, skull rotation, etc.

use super::types::BlockState;
use super::Fluid;
use crate::level::physics::PistonBehavior;

/// Water level constants
pub const WATER_LEVEL_NONE: i32 = -1;
pub const WATER_LEVEL_FULL: i32 = 0;
pub const WATER_LEVEL_MAX: i32 = 7;

/// Lava level constants
pub const LAVA_LEVEL_NONE: i32 = -1;
pub const LAVA_LEVEL_FULL: i32 = 0;
pub const LAVA_LEVEL_MAX: i32 = 7;

/// Get the water level from a block state
///
/// Returns:
/// - -1 if not water
/// - 0-7 for water levels (0 = source, 1-7 = flowing)
/// - 8-15 for falling water (8 = falling source, 9-15 = falling flow)
///
/// Ported from: BlockStateValues.getWaterLevel() in Java Geyser.
pub fn get_water_level(block_state: i32) -> i32 {
    fluid_level(block_state, "water").unwrap_or(WATER_LEVEL_NONE)
}

fn fluid_level(block_state: i32, fluid: &str) -> Option<i32> {
    let state = BlockState::from_java_id(block_state);
    state.block().filter(|block| block.id() == fluid)?;
    state.number("level")
}

/// Which fluid is in a block, also in a waterlogged one
///
/// Ported from: BlockStateValues.getFluid() in Java Geyser.
pub fn get_fluid(block_state: i32) -> Fluid {
    if get_water_height(block_state) >= 0.0 {
        Fluid::Water
    } else if get_lava_level(block_state) != LAVA_LEVEL_NONE {
        Fluid::Lava
    } else {
        Fluid::Empty
    }
}

/// Number of fluid levels (8 for regular flow, plus 8 for falling = 16 total)
const NUM_FLUID_LEVELS: f64 = 9.0;

/// Get water height from a block state
///
/// This calculates the actual water height for physics/collision.
/// Used in FishingHookEntity for splash sounds and CollisionManager for eye detection.
///
/// Ported from: BlockStateValues.getWaterHeight() in Java Geyser.
///
/// Returns -1.0 if not water.
pub fn get_water_height(block_state: i32) -> f64 {
    use crate::registry::BlockRegistries;

    let mut water_level = get_water_level(block_state);

    // Waterlogged blocks are treated as source water (level 0)
    if BlockRegistries::waterlogged_states().get(&block_state).unwrap_or(false) {
        water_level = 0;
    }

    if water_level >= 0 {
        let water_height = 1.0 - (water_level as f64 + 1.0) / NUM_FLUID_LEVELS;
        // Falling water (level >= 8) is a full block
        if water_level >= 8 {
            return 1.0;
        }
        return water_height;
    }

    -1.0
}

/// Check if a block state is waterlogged
///
/// Many blocks can be waterlogged (slabs, stairs, fences, etc.)
/// Uses the waterlogged_states registry populated during block loading.
///
/// Ported from: BlockRegistries.WATERLOGGED in Java Geyser.
pub fn is_waterlogged(block_state: i32) -> bool {
    use crate::registry::BlockRegistries;

    BlockRegistries::waterlogged_states()
        .get(&block_state)
        .unwrap_or(false)
}

/// Check if a block state contains water (water block or waterlogged)
pub fn contains_water(block_state: i32) -> bool {
    get_water_level(block_state) != WATER_LEVEL_NONE || is_waterlogged(block_state)
}

/// Get the lava level from a block state
///
/// Returns:
/// - -1 if not lava
/// - 0-7 for lava levels (0 = source, 1-7 = flowing)
/// - 8-15 for falling lava (8 = falling source, 9-15 = falling flow)
///
/// Ported from: BlockStateValues.getLavaLevel() in Java Geyser.
pub fn get_lava_level(block_state: i32) -> i32 {
    fluid_level(block_state, "lava").unwrap_or(LAVA_LEVEL_NONE)
}

/// Get lava height from a block state
///
/// This calculates the actual lava height for physics/collision.
///
/// Ported from: BlockStateValues.getLavaHeight() in Java Geyser.
///
/// Returns -1.0 if not lava.
pub fn get_lava_height(block_state: i32) -> f64 {
    let lava_level = get_lava_level(block_state);

    if lava_level >= 0 {
        let lava_height = 1.0 - (lava_level as f64 + 1.0) / NUM_FLUID_LEVELS;
        // Falling lava (level >= 8) is a full block
        if lava_level >= 8 {
            return 1.0;
        }
        return lava_height;
    }

    -1.0
}

/// Check if a block state contains lava
pub fn contains_lava(block_state: i32) -> bool {
    get_lava_level(block_state) != LAVA_LEVEL_NONE
}

/// Check if a block state is a piston (regular or sticky)
///
/// Returns true for both normal and sticky pistons.
pub fn is_piston(block_state: i32) -> bool {
    matches!(
        java_block_identifier(block_state),
        Some("minecraft:piston" | "minecraft:sticky_piston")
    )
}

/// Check if a block state is a sticky piston
///
/// Returns true only for sticky pistons (not normal pistons).
/// Used to determine piston behavior when pushing/pulling blocks.
pub fn is_sticky_piston(block_state: i32) -> bool {
    java_block_identifier(block_state) == Some("minecraft:sticky_piston")
}

/// Whether the given Java block state is a slime or honey block.
///
/// Ported from `BlockStateValues.isBlockSticky(BlockState)`.
pub fn is_block_sticky(block_state: i32) -> bool {
    let Some(identifier) = java_block_identifier(block_state) else {
        return false;
    };
    identifier == "minecraft:slime_block" || identifier == "minecraft:honey_block"
}

/// Whether two Java block states move together through a piston attachment.
///
/// Ported from `BlockStateValues.isBlockAttached(BlockState, BlockState)`:
/// honey sticks to everything except slime, while slime sticks to everything
/// except honey.
pub fn is_block_attached(first: i32, second: i32) -> bool {
    let first_sticky = is_block_sticky(first);
    let second_sticky = is_block_sticky(second);
    if first_sticky && second_sticky {
        return java_block_identifier(first) == java_block_identifier(second);
    }
    first_sticky || second_sticky
}

/// Whether a piston may destroy this state while extending.
///
/// Ported from `BlockStateValues.canPistonDestroyBlock`.
pub fn can_piston_destroy_block(block_state: i32) -> bool {
    let block = BlockState::from_java_id(block_state).block();
    block.is_some_and(|block| block.push_reaction() == PistonBehavior::Destroy)
}

/// Whether a piston may move this Java block state.
///
/// Ported from `BlockStateValues.canPistonMoveBlock`.
pub fn can_piston_move_block(block_state: i32, is_pushing: bool) -> bool {
    use crate::level::block::java_block::BlockClass;
    use crate::util::block_utils::resolve_block;

    if block_state == 0 {
        return true;
    }
    let state = BlockState::from_java_id(block_state);
    let Some(block) = state.block() else { return false };
    // Hardcoded as of 1.20.5
    if matches!(
        block.id(),
        "obsidian" | "crying_obsidian" | "respawn_anchor" | "reinforced_deepslate"
    ) {
        return false;
    }
    // Pistons can only be moved if they aren't extended
    if block.class() == BlockClass::PistonBlock {
        return !state.is_true("extended");
    }
    // Bedrock, end portal frames, etc. can't be moved
    if resolve_block(block_state).is_some_and(|block| block.destroy_time() == -1.0) {
        return false;
    }
    match block.push_reaction() {
        PistonBehavior::Block | PistonBehavior::Destroy => false,
        // Glazed terracotta can only be pushed
        PistonBehavior::PushOnly => is_pushing,
        // Pistons can't move block entities
        PistonBehavior::Normal => block.block_entity_type().is_none(),
    }
}

fn java_block_identifier(block_state: i32) -> Option<&'static str> {
    BlockState::from_java_id(block_state).identifier()
}

/// Default block slipperiness
pub const DEFAULT_SLIPPERINESS: f32 = 0.6;

/// Get the slipperiness of a block
///
/// Slipperiness affects entity movement on blocks:
/// - Slime block: 0.8 (very slippery)
/// - Ice/packed ice: 0.98 (slippery)
/// - Blue ice: 0.989 (most slippery)
/// - Everything else: 0.6 (default)
///
/// Ported from: org/geysermc/geyser/level/block/BlockStateValues.getSlipperiness()
pub fn get_slipperiness(block_state: i32) -> f32 {
    match BlockState::from_java_id(block_state).block().map(|block| block.id()) {
        Some("slime_block") => 0.8,
        Some("ice" | "packed_ice") => 0.98,
        Some("blue_ice") => 0.989,
        _ => DEFAULT_SLIPPERINESS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_water_level_without_registry() {
        // Without block registry loaded, returns WATER_LEVEL_NONE
        // This test verifies the function doesn't panic when registry is empty
        let result = get_water_level(0);
        assert_eq!(result, WATER_LEVEL_NONE);
    }

    #[test]
    fn test_lava_level_without_registry() {
        // Without block registry loaded, returns LAVA_LEVEL_NONE
        // This test verifies the function doesn't panic when registry is empty
        let result = get_lava_level(0);
        assert_eq!(result, LAVA_LEVEL_NONE);
    }

    /// A real state, as the tests of a crate share their registries
    fn state(identifier: &str) -> i32 {
        crate::registry::Registries::load();
        crate::inventory::holder::block::block_state_id(identifier)
    }

    #[test]
    fn fluids_are_as_high_as_on_java() {
        let ninths = |height: f64| (height * 9.0).round() as i32;
        let water = |level| ninths(get_water_height(state(&format!("minecraft:water[level={level}]"))));
        assert_eq!([0, 3, 8].map(water), [8, 5, 9], "falling water fills the whole block");
        let lava = |level| ninths(get_lava_height(state(&format!("minecraft:lava[level={level}]"))));
        assert_eq!([0, 5, 10].map(lava), [8, 3, 9]);
        let stone = state("minecraft:stone");
        assert_eq!((get_water_height(stone), get_lava_height(stone)), (-1.0, -1.0));
    }

    #[test]
    fn waterlogged_blocks_contain_water() {
        let slab = |waterlogged| state(&format!("minecraft:oak_slab[type=bottom,waterlogged={waterlogged}]"));
        assert!(is_waterlogged(slab(true)) && contains_water(slab(true)));
        assert!(!is_waterlogged(slab(false)) && !contains_water(slab(false)));
        assert!(contains_water(state("minecraft:water[level=0]")));
    }

    #[test]
    fn pistons_do_not_move_every_block() {
        crate::registry::Registries::load();
        let state = |block: &str| crate::level::block::java_block::state(block, &[]).java_id();
        let extended = |extended| {
            crate::level::block::java_block::state("piston", &[("extended", extended)]).java_id()
        };
        for movable in [0, state("stone"), state("slime_block"), extended("false")] {
            assert!(can_piston_move_block(movable, true) && can_piston_move_block(movable, false));
        }
        let immovable = ["obsidian", "respawn_anchor", "bedrock", "chest", "grindstone", "torch"];
        for immovable in immovable.map(state).into_iter().chain([extended("true")]) {
            assert!(!can_piston_move_block(immovable, true), "{immovable}");
        }
        let terracotta = state("red_glazed_terracotta");
        assert!(can_piston_move_block(terracotta, true));
        assert!(!can_piston_move_block(terracotta, false));
        let destroyed = ["torch", "candle_cake", "copper_golem_statue", "sulfur_spike", "sculk_vein"];
        for block in destroyed {
            assert!(can_piston_destroy_block(state(block)), "{block}");
        }
        // Their names look like the ones of blocks that break
        for block in ["chest", "sea_lantern", "dead_tube_coral", "honey_block"] {
            assert!(!can_piston_destroy_block(state(block)), "{block}");
        }
    }

    #[test]
    fn ice_and_slime_are_slippery() {
        let slipperiness = |block| get_slipperiness(state(block));
        assert_eq!(slipperiness("minecraft:slime_block"), 0.8);
        assert_eq!(slipperiness("minecraft:packed_ice"), 0.98);
        assert_eq!(slipperiness("minecraft:blue_ice"), 0.989);
        assert_eq!(slipperiness("minecraft:stone"), DEFAULT_SLIPPERINESS);
    }
}
