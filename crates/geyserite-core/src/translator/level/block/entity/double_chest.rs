//! Double chest block entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/DoubleChestBlockEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/DoubleChestBlockEntityTranslator.java
//!
//! Translates chest block entity data from Java to Bedrock format.
//! Bedrock needs additional properties for double chests (pairx, pairz, pairlead).

use super::{BlockEntityNbtBuilder, BlockEntityTranslator, RequiresBlockState};
use crate::level::block::property::ChestType;
use crate::level::block::types::BlockState;
use crate::level::physics::Direction;

/// Translator for chest and trapped chest block entities
///
/// Implements RequiresBlockState since double chest properties come from block state.
pub struct DoubleChestBlockEntityTranslator;

impl DoubleChestBlockEntityTranslator {
    /// Calculate the position of the paired chest based on facing and type
    ///
    /// Ported from: `DoubleChestBlockEntityTranslator#translateChestValue`'s pair-position
    /// arithmetic.
    pub fn calculate_pair_position(
        x: i32,
        z: i32,
        facing: Direction,
        chest_type: ChestType,
    ) -> Option<(i32, i32, bool)> {
        if chest_type == ChestType::Single {
            return None;
        }

        let is_left = chest_type == ChestType::Left;
        let (pair_x, pair_z) = match facing {
            Direction::East => (x, z + if is_left { 1 } else { -1 }),
            Direction::West => (x, z + if is_left { -1 } else { 1 }),
            Direction::South => (x + if is_left { -1 } else { 1 }, z),
            Direction::North => (x + if is_left { 1 } else { -1 }, z),
            // `Properties.HORIZONTAL_FACING` never yields Up/Down; unreachable in practice.
            Direction::Up | Direction::Down => return None,
        };

        Some((pair_x, pair_z, !is_left)) // pairlead is true for right chest
    }
}

impl BlockEntityTranslator for DoubleChestBlockEntityTranslator {
    fn translate_tag(
        &self,
        _java_nbt: Option<&nbtx::Value>,
        block_state: i32,
        builder: &mut BlockEntityNbtBuilder,
    ) {
        let state = BlockState::from_java_id(block_state);
        let Some(chest_type) = state.get_chest_type() else {
            return;
        };
        if chest_type == ChestType::Single {
            return;
        }
        let Some(facing) = state.get_chest_facing() else {
            return;
        };

        if let Some((pair_x, pair_z, pairlead)) =
            Self::calculate_pair_position(builder.x, builder.z, facing, chest_type)
        {
            builder.put_int("pairx", pair_x);
            builder.put_int("pairz", pair_z);
            if pairlead {
                // Matches Java's `builder.putInt("pairlead", (byte) 1)` - the cast widens back
                // to `int` at the call site, so this is stored as an int tag, not a byte tag.
                builder.put_int("pairlead", 1);
            }
        }
    }
}

impl RequiresBlockState for DoubleChestBlockEntityTranslator {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calculate_pair_position_left() {
        // Left chest facing east - pair is at z+1
        let result = DoubleChestBlockEntityTranslator::calculate_pair_position(
            0, 0, Direction::East, ChestType::Left
        );
        assert_eq!(result, Some((0, 1, false)));
    }

    #[test]
    fn test_calculate_pair_position_right() {
        // Right chest facing east - pair is at z-1, and is pairlead
        let result = DoubleChestBlockEntityTranslator::calculate_pair_position(
            0, 0, Direction::East, ChestType::Right
        );
        assert_eq!(result, Some((0, -1, true)));
    }

    #[test]
    fn test_calculate_pair_position_single() {
        // Single chest has no pair
        let result = DoubleChestBlockEntityTranslator::calculate_pair_position(
            0, 0, Direction::East, ChestType::Single
        );
        assert_eq!(result, None);
    }

    #[test]
    fn test_calculate_pair_position_south() {
        // Left chest facing south - pair is at x-1
        let result = DoubleChestBlockEntityTranslator::calculate_pair_position(
            5, 10, Direction::South, ChestType::Left
        );
        assert_eq!(result, Some((4, 10, false)));
    }

    #[test]
    fn translate_tag_is_a_noop_without_a_registered_chest_type() {
        // BlockRegistries::chest_type() isn't populated outside a full registry load, so
        // BlockState::get_chest_type() returns None for any id here - translate_tag must not
        // panic and must add no fields in that case. Registry-backed CHEST_TYPE/
        // HORIZONTAL_FACING resolution itself is covered by the block registry populator's own
        // tests; this guards translate_tag's early-return behavior.
        let mut builder = BlockEntityNbtBuilder::new(
            crate::translator::level::block::entity::BlockEntityType::Chest,
            0,
            64,
            0,
        );
        DoubleChestBlockEntityTranslator.translate_tag(None, i32::MAX, &mut builder);
        assert!(builder.fields.is_empty());
    }

}
