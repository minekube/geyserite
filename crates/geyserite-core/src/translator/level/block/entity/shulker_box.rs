//! Shulker box block entity translator
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/ShulkerBoxBlockEntityTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/level/block/entity/ShulkerBoxBlockEntityTranslator.java
//!
//! Translates shulker box block entity data from Java to Bedrock format.
//! The main translation is setting the facing direction.

use super::{BlockEntityNbtBuilder, BlockEntityTranslator};

/// Block face direction enum
///
/// Ported from: org/geysermc/geyser/level/block/property/Direction.java
/// The ordinal values match Java's Direction enum used in block states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BlockFacing {
    Down = 0,
    Up = 1,
    North = 2,
    South = 3,
    West = 4,
    East = 5,
}

impl BlockFacing {
    /// Get facing from ordinal value
    pub fn from_ordinal(ordinal: u8) -> Option<Self> {
        match ordinal {
            0 => Some(Self::Down),
            1 => Some(Self::Up),
            2 => Some(Self::North),
            3 => Some(Self::South),
            4 => Some(Self::West),
            5 => Some(Self::East),
            _ => None,
        }
    }
}

/// Translator for shulker box block entities
///
/// Implements RequiresBlockState since the facing direction comes from the block state.
pub struct ShulkerBoxBlockEntityTranslator;

impl ShulkerBoxBlockEntityTranslator {
    /// Extract the facing direction from a shulker box block state.
    ///
    /// Shulker box block states encode the facing direction in the state value. The Java
    /// implementation uses `blockState.getValue(Properties.FACING).ordinal()`; this port has no
    /// generic per-property Java block state decoder, so `Properties.FACING` is derived directly
    /// from the raw combinatorial state ordering at block registry load time and looked up here
    /// via `BlockRegistries::shulker_box_facing()` - see
    /// `BlockRegistryPopulator::register_bedrock_blocks`'s shulker box derivation comment for how.
    fn get_facing_direction(block_state: i32) -> BlockFacing {
        use crate::level::physics::Direction;
        use crate::registry::BlockRegistries;

        match BlockRegistries::shulker_box_facing().get(&block_state) {
            Some(Direction::Down) => BlockFacing::Down,
            Some(Direction::Up) => BlockFacing::Up,
            Some(Direction::North) => BlockFacing::North,
            Some(Direction::South) => BlockFacing::South,
            Some(Direction::West) => BlockFacing::West,
            Some(Direction::East) => BlockFacing::East,
            // Matches the pre-existing default when the state isn't tracked (e.g. registry not
            // yet populated) - UP is the default shulker box placement direction.
            None => BlockFacing::Up,
        }
    }
}

impl BlockEntityTranslator for ShulkerBoxBlockEntityTranslator {
    fn translate_tag(
        &self,
        _java_nbt: Option<&nbtx::Value>,
        block_state: i32,
        builder: &mut BlockEntityNbtBuilder,
    ) {
        // Set the facing direction from the block state
        // Bedrock uses a "facing" byte field with the same ordinal values as Java
        let facing = Self::get_facing_direction(block_state);
        builder.put_byte("facing", facing as i8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::translator::level::block::entity::{BlockEntityType, NbtValue};
    use std::collections::HashMap;

    fn create_test_builder() -> BlockEntityNbtBuilder {
        BlockEntityNbtBuilder::new(BlockEntityType::ShulkerBox, 0, 64, 0)
    }

    #[test]
    fn test_translate_sets_facing() {
        let translator = ShulkerBoxBlockEntityTranslator;
        let mut builder = create_test_builder();

        translator.translate_tag(None, 0, &mut builder);

        // Should have facing field
        let facing = builder.fields.iter().find(|(k, _)| k == "facing");
        assert!(facing.is_some(), "Should have facing field");

        if let Some((_, NbtValue::Byte(value))) = facing {
            // Default is UP (ordinal 1)
            assert_eq!(*value, BlockFacing::Up as i8);
        } else {
            panic!("facing should be a Byte value");
        }
    }

    #[test]
    fn test_translate_with_nbt() {
        let translator = ShulkerBoxBlockEntityTranslator;
        let mut builder = create_test_builder();

        // Even with Java NBT, the facing should be set from block state
        let compound = HashMap::new();
        let java_nbt = nbtx::Value::Compound(compound);

        translator.translate_tag(Some(&java_nbt), 0, &mut builder);

        // Should still have facing field
        let has_facing = builder.fields.iter().any(|(k, _)| k == "facing");
        assert!(has_facing, "Should have facing field");
    }

    #[test]
    fn test_block_facing_ordinals() {
        assert_eq!(BlockFacing::Down as u8, 0);
        assert_eq!(BlockFacing::Up as u8, 1);
        assert_eq!(BlockFacing::North as u8, 2);
        assert_eq!(BlockFacing::South as u8, 3);
        assert_eq!(BlockFacing::West as u8, 4);
        assert_eq!(BlockFacing::East as u8, 5);
    }

    #[test]
    fn test_block_facing_from_ordinal() {
        assert_eq!(BlockFacing::from_ordinal(0), Some(BlockFacing::Down));
        assert_eq!(BlockFacing::from_ordinal(1), Some(BlockFacing::Up));
        assert_eq!(BlockFacing::from_ordinal(5), Some(BlockFacing::East));
        assert_eq!(BlockFacing::from_ordinal(6), None);
    }
}
