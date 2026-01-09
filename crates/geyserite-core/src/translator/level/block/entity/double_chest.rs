//! Double chest block entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/DoubleChestBlockEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/DoubleChestBlockEntityTranslator.java
//!
//! Translates chest block entity data from Java to Bedrock format.
//! Bedrock needs additional properties for double chests (pairx, pairz, pairlead).

use super::{BlockEntityNbtBuilder, BlockEntityTranslator};

/// Chest type property values
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChestType {
    Single,
    Left,
    Right,
}

/// Horizontal facing direction
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HorizontalFacing {
    North,
    South,
    West,
    East,
}

/// Translator for chest and trapped chest block entities
///
/// Implements RequiresBlockState since double chest properties come from block state.
pub struct DoubleChestBlockEntityTranslator;

impl DoubleChestBlockEntityTranslator {
    /// Calculate the position of the paired chest based on facing and type
    ///
    /// The Java implementation uses block state properties to determine the
    /// paired chest position. Without block state property access, we cannot
    /// properly translate double chests - they will appear as single chests.
    pub fn calculate_pair_position(
        x: i32,
        z: i32,
        facing: HorizontalFacing,
        chest_type: ChestType,
    ) -> Option<(i32, i32, bool)> {
        if chest_type == ChestType::Single {
            return None;
        }

        let is_left = chest_type == ChestType::Left;
        let (pair_x, pair_z) = match facing {
            HorizontalFacing::East => (x, z + if is_left { 1 } else { -1 }),
            HorizontalFacing::West => (x, z + if is_left { -1 } else { 1 }),
            HorizontalFacing::South => (x + if is_left { -1 } else { 1 }, z),
            HorizontalFacing::North => (x + if is_left { 1 } else { -1 }, z),
        };

        Some((pair_x, pair_z, !is_left)) // pairlead is true for right chest
    }
}

impl BlockEntityTranslator for DoubleChestBlockEntityTranslator {
    fn translate_tag(
        &self,
        _java_nbt: Option<&nbtx::Value>,
        _block_state: i32,
        _builder: &mut BlockEntityNbtBuilder,
    ) {
        // Double chest translation requires block state property access to determine:
        // 1. CHEST_TYPE (single/left/right)
        // 2. HORIZONTAL_FACING (north/south/east/west)
        //
        // Without block state property parsing, we cannot calculate pairx/pairz.
        // The chest will function but may not display as connected in Bedrock.
        //
        // When block state properties are available, this should:
        // 1. Check if chest_type != Single
        // 2. Get x, z from builder
        // 3. Call calculate_pair_position()
        // 4. Set pairx, pairz, and optionally pairlead
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calculate_pair_position_left() {
        // Left chest facing east - pair is at z+1
        let result = DoubleChestBlockEntityTranslator::calculate_pair_position(
            0, 0, HorizontalFacing::East, ChestType::Left
        );
        assert_eq!(result, Some((0, 1, false)));
    }

    #[test]
    fn test_calculate_pair_position_right() {
        // Right chest facing east - pair is at z-1, and is pairlead
        let result = DoubleChestBlockEntityTranslator::calculate_pair_position(
            0, 0, HorizontalFacing::East, ChestType::Right
        );
        assert_eq!(result, Some((0, -1, true)));
    }

    #[test]
    fn test_calculate_pair_position_single() {
        // Single chest has no pair
        let result = DoubleChestBlockEntityTranslator::calculate_pair_position(
            0, 0, HorizontalFacing::East, ChestType::Single
        );
        assert_eq!(result, None);
    }

    #[test]
    fn test_calculate_pair_position_south() {
        // Left chest facing south - pair is at x-1
        let result = DoubleChestBlockEntityTranslator::calculate_pair_position(
            5, 10, HorizontalFacing::South, ChestType::Left
        );
        assert_eq!(result, Some((4, 10, false)));
    }
}
