//! Ported from: org/geysermc/geyser/translator/collision/fixes/TurtleEggCollision.java

use super::super::block_collision::TouchedBox;
use crate::level::block::BlockState;
use crate::level::physics::Direction;

/// The box on Bedrock always goes from 0.2 to 0.8 and is 0.45 high
#[derive(Debug, Clone, Copy)]
pub(in crate::translator::collision) struct TurtleEggCollision {
    multiple_eggs: bool,
}

impl TurtleEggCollision {
    pub fn new(state: BlockState) -> Self {
        Self { multiple_eggs: state.number("eggs") > Some(1) }
    }

    pub fn push(self, mut touched: TouchedBox) {
        let (ulp_x, ulp_z) = (touched.ulp_x, touched.ulp_z);
        if self.multiple_eggs {
            // From 0.0625 to 0.9375 on Java
            touched.push(Direction::North, 0.1375 + ulp_z);
            touched.push(Direction::South, 0.1375 + ulp_z);
            touched.push(Direction::East, 0.1375 + ulp_x);
            touched.push(Direction::West, 0.1375 + ulp_x);
        } else {
            // From 0.1875 to 0.75 on Java, so only the north and west side are smaller on Bedrock
            touched.push(Direction::North, 0.0125 + ulp_z);
            touched.push(Direction::West, 0.0125 + ulp_x);
        }
    }

    /// The box on Java is only 0.4375 high, so the player would end up in the block
    pub fn push_up_for_teleport(self) -> f64 {
        0.0125
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use crate::level::block::java_block::JavaBlock;
    use crate::level::physics::BoundingBox;
    use crate::translator::collision::block_collision::tests::{assert_near, push};
    use crate::translator::collision::BlockCollision;

    fn eggs(count: &str) -> BlockCollision {
        let state = JavaBlock::by_identifier("turtle_egg")
            .unwrap()
            .states()
            .find(|state| state.value("eggs") == Some(count))
            .unwrap();
        let (min, max) = if count == "1" { (0.1875, 0.75) } else { (0.0625, 0.9375) };
        let boxes = [BoundingBox::from_min_max(min, 0.0, min, max, 0.4375, max)];
        BlockCollision::for_state(state, &Arc::from(boxes), false).unwrap()
    }

    #[test]
    fn a_player_right_at_one_egg_is_pushed_north_and_west() {
        // This is as far as Bedrock lets the player go
        let north = push(&eggs("1"), [0.2, 0.0, -0.4], [0.8, 1.8, 0.2]);
        assert!(north.max_z() < 0.1875 && north.max_z() > 0.1874, "{}", north.max_z());
        let west = push(&eggs("1"), [-0.4, 0.0, 0.2], [0.2, 1.8, 0.8]);
        assert!(west.max_x() < 0.1875 && west.max_x() > 0.1874, "{}", west.max_x());
        // Bedrock's box is the bigger one on the other sides
        let south = push(&eggs("1"), [0.2, 0.0, 0.74], [0.8, 1.8, 1.34]);
        assert_near(south.min_z(), 0.74);
    }

    #[test]
    fn a_player_right_at_more_eggs_is_pushed_to_every_side() {
        for count in ["2", "3", "4"] {
            let north = push(&eggs(count), [0.2, 0.0, -0.4], [0.8, 1.8, 0.2]);
            assert!(north.max_z() < 0.0625 && north.max_z() > 0.0624, "{}", north.max_z());
            let south = push(&eggs(count), [0.2, 0.0, 0.8], [0.8, 1.8, 1.4]);
            assert!(south.min_z() > 0.9375 && south.min_z() < 0.9376, "{}", south.min_z());
            let west = push(&eggs(count), [-0.4, 0.0, 0.2], [0.2, 1.8, 0.8]);
            assert!(west.max_x() < 0.0625 && west.max_x() > 0.0624, "{}", west.max_x());
            let east = push(&eggs(count), [0.8, 0.0, 0.2], [1.4, 1.8, 0.8]);
            assert!(east.min_x() > 0.9375 && east.min_x() < 0.9376, "{}", east.min_x());
        }
    }

    #[test]
    fn a_teleport_onto_eggs_ends_on_the_higher_box_of_bedrock() {
        assert_eq!(eggs("1").push_up_for_teleport(), 0.0125);
        assert_eq!(eggs("4").push_up_for_teleport(), 0.0125);
    }
}
