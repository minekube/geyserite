//! Ported from: org/geysermc/geyser/translator/collision/fixes/DoorCollision.java

use super::super::block_collision::TouchedBox;
use crate::level::block::types::BlockState;
use crate::level::physics::{Axis, Direction};

/// Doors are 0.1875 blocks thick on Java but 0.1825 blocks on Bedrock
#[derive(Debug, Clone, Copy)]
pub(in crate::translator::collision) struct DoorCollision {
    facing: Direction,
}

impl DoorCollision {
    pub fn new(state: BlockState) -> Option<Self> {
        let facing = state.facing()?;
        let facing = match (state.is_true("open"), state.value("hinge")) {
            (false, _) => facing,
            (true, Some("right")) => facing.counter_clockwise(),
            (true, _) => facing.clockwise(),
        };
        Some(Self { facing })
    }

    pub fn push(self, mut touched: TouchedBox) {
        let ulp = if self.facing.axis() == Axis::X { touched.ulp_x } else { touched.ulp_z };
        touched.push(self.facing, 0.005 + ulp);
    }
}

#[cfg(test)]
mod tests {
    use crate::translator::collision::block_collision::tests::{full_block, push};

    fn door(open: &str, hinge: &str) -> crate::translator::collision::BlockCollision {
        full_block("oak_door", &[("facing", "north"), ("open", open), ("hinge", hinge)])
    }

    #[test]
    fn a_closed_door_pushes_to_where_it_faces() {
        let player = push(&door("false", "left"), [0.2, 0.0, -0.597], [0.8, 1.8, 0.003]);
        assert!(player.max_z() <= 0.0, "{}", player.max_z());
    }

    #[test]
    fn an_open_door_pushes_to_the_side_of_its_hinge() {
        let player = push(&door("true", "right"), [-0.597, 0.0, 0.2], [0.003, 1.8, 0.8]);
        assert!(player.max_x() <= 0.0, "{}", player.max_x());
        let player = push(&door("true", "left"), [0.997, 0.0, 0.2], [1.597, 1.8, 0.8]);
        assert!(player.min_x() >= 1.0, "{}", player.min_x());
    }
}
