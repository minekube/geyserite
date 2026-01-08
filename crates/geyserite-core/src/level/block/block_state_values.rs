//! Block state value extraction utilities
//!
//! Ported from: org/geysermc/geyser/level/block/BlockStateValues.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/BlockStateValues.java
//!
//! Provides methods to extract specific values from block states like
//! water level, piston properties, skull rotation, etc.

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
/// Uses the water_levels registry populated during block loading.
pub fn get_water_level(block_state: i32) -> i32 {
    use crate::registry::BlockRegistries;

    // Look up the level from the registry (populated during block loading from blocks.nbt)
    BlockRegistries::water_levels()
        .get(&block_state)
        .unwrap_or(WATER_LEVEL_NONE)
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
/// Uses the lava_levels registry populated during block loading.
pub fn get_lava_level(block_state: i32) -> i32 {
    use crate::registry::BlockRegistries;

    BlockRegistries::lava_levels()
        .get(&block_state)
        .unwrap_or(LAVA_LEVEL_NONE)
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
    use crate::registry::BlockRegistries;

    let Some(mappings) = BlockRegistries::get_default_mappings() else {
        return false;
    };

    let bedrock_block = mappings.get_bedrock_block(block_state);
    let identifier = &bedrock_block.identifier;

    identifier.ends_with(":piston") || identifier.ends_with(":sticky_piston")
}

/// Check if a block state is a sticky piston
///
/// Returns true only for sticky pistons (not normal pistons).
/// Used to determine piston behavior when pushing/pulling blocks.
pub fn is_sticky_piston(block_state: i32) -> bool {
    use crate::registry::BlockRegistries;

    let Some(mappings) = BlockRegistries::get_default_mappings() else {
        return false;
    };

    let bedrock_block = mappings.get_bedrock_block(block_state);
    bedrock_block.identifier.ends_with(":sticky_piston")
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
    use crate::registry::BlockRegistries;

    // Get block mappings
    let Some(mappings) = BlockRegistries::get_default_mappings() else {
        return DEFAULT_SLIPPERINESS;
    };

    // Get the bedrock block to check identifier
    let bedrock_block = mappings.get_bedrock_block(block_state);
    let identifier = &bedrock_block.identifier;

    // Check for special slippery blocks
    if identifier.ends_with(":slime_block") || identifier.ends_with(":slime") {
        return 0.8;
    }

    if identifier.ends_with(":ice") || identifier.ends_with(":packed_ice") {
        return 0.98;
    }

    if identifier.ends_with(":blue_ice") {
        return 0.989;
    }

    DEFAULT_SLIPPERINESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::BlockRegistries;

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

    #[test]
    fn test_water_height_with_mock_registry() {
        // Register mock water block states
        BlockRegistries::water_levels().insert(100, 0); // Source water
        BlockRegistries::water_levels().insert(101, 3); // Flowing water level 3
        BlockRegistries::water_levels().insert(102, 8); // Falling water

        // Source water (level 0): height = 1 - (0+1)/9 = 8/9 ≈ 0.889
        let height = get_water_height(100);
        assert!((height - (8.0 / 9.0)).abs() < 0.001);

        // Flowing water level 3: height = 1 - (3+1)/9 = 5/9 ≈ 0.556
        let height = get_water_height(101);
        assert!((height - (5.0 / 9.0)).abs() < 0.001);

        // Falling water: always full block
        let height = get_water_height(102);
        assert!((height - 1.0).abs() < 0.001);

        // Unknown block: returns -1
        let height = get_water_height(999);
        assert!((height - (-1.0)).abs() < 0.001);
    }

    #[test]
    fn test_lava_height_with_mock_registry() {
        // Register mock lava block states
        BlockRegistries::lava_levels().insert(200, 0); // Source lava
        BlockRegistries::lava_levels().insert(201, 5); // Flowing lava level 5
        BlockRegistries::lava_levels().insert(202, 10); // Falling lava

        // Source lava (level 0): height = 1 - (0+1)/9 = 8/9 ≈ 0.889
        let height = get_lava_height(200);
        assert!((height - (8.0 / 9.0)).abs() < 0.001);

        // Flowing lava level 5: height = 1 - (5+1)/9 = 3/9 = 1/3 ≈ 0.333
        let height = get_lava_height(201);
        assert!((height - (3.0 / 9.0)).abs() < 0.001);

        // Falling lava: always full block
        let height = get_lava_height(202);
        assert!((height - 1.0).abs() < 0.001);

        // Unknown block: returns -1
        let height = get_lava_height(999);
        assert!((height - (-1.0)).abs() < 0.001);
    }

    #[test]
    fn test_waterlogged_detection() {
        // Register mock waterlogged state
        BlockRegistries::waterlogged_states().insert(300, true);

        assert!(is_waterlogged(300));
        assert!(!is_waterlogged(301)); // Not registered = not waterlogged
    }

    #[test]
    fn test_contains_water() {
        // Register mock water and waterlogged states
        BlockRegistries::water_levels().insert(400, 0);
        BlockRegistries::waterlogged_states().insert(401, true);

        assert!(contains_water(400)); // Is water
        assert!(contains_water(401)); // Is waterlogged
        assert!(!contains_water(402)); // Neither
    }
}
