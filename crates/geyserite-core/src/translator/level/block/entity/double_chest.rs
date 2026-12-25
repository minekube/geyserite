//! Ported from: org/geysermc/geyser/translator/level/block/entity/DoubleChestBlockEntityTranslator.java

use nbtx::Value;

use super::BlockEntityTranslator;
use crate::level::block::types::BlockState;
use crate::level::physics::Direction;
use crate::session::GeyserSession;
use crate::util::nbt_map::{Compound, NbtMapExt};

pub struct DoubleChestBlockEntityTranslator;

impl BlockEntityTranslator for DoubleChestBlockEntityTranslator {
    fn translate_tag(
        &self,
        _: &GeyserSession,
        bedrock: &mut Compound,
        _: Option<&Compound>,
        state: BlockState,
    ) {
        let (Some(half @ ("left" | "right")), Some(facing)) = (state.value("type"), state.facing())
        else {
            return;
        };
        let is_left = half == "left";
        let (x, z) = pair_position(bedrock.int("x"), bedrock.int("z"), facing, is_left);
        bedrock.insert("pairx".into(), Value::Int(x));
        bedrock.insert("pairz".into(), Value::Int(z));
        if !is_left {
            bedrock.insert("pairlead".into(), Value::Int(1));
        }
    }

    fn requires_block_state(&self) -> bool {
        true
    }
}

/// Where the other half of a double chest is
///
/// Ported from: `DoubleChestBlockEntityTranslator.translateChestValue`
pub(crate) fn pair_position(x: i32, z: i32, facing: Direction, is_left: bool) -> (i32, i32) {
    let offset = if is_left { 1 } else { -1 };
    match facing {
        Direction::East => (x, z + offset),
        Direction::South => (x - offset, z),
        Direction::West => (x, z - offset),
        Direction::North => (x + offset, z),
        Direction::Up | Direction::Down => (x, z),
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::*;

    #[test]
    fn the_other_half_depends_on_where_the_chest_faces() {
        let left = |facing| pair_position(5, 10, facing, true);
        assert_eq!(left(Direction::East), (5, 11));
        assert_eq!(left(Direction::South), (4, 10));
        assert_eq!(left(Direction::West), (5, 9));
        assert_eq!(left(Direction::North), (6, 10));
        assert_eq!(pair_position(5, 10, Direction::North, false), (4, 10));
    }

    #[tokio::test]
    async fn only_the_right_half_leads() {
        let chest = |half| [("type", half), ("facing", "east")];
        // The test position is 1, 2, 3
        let left = map([("pairx", Value::Int(1)), ("pairz", Value::Int(4))]);
        assert_eq!(translate("chest", &chest("left"), None).await, left);
        let right =
            map([("pairx", Value::Int(1)), ("pairz", Value::Int(2)), ("pairlead", Value::Int(1))]);
        assert_eq!(translate("trapped_chest", &chest("right"), None).await, right);
        assert_eq!(translate("chest", &chest("single"), None).await, map([]));
    }
}
