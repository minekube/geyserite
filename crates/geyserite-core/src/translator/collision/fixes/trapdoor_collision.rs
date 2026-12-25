//! Ported from: org/geysermc/geyser/translator/collision/fixes/TrapdoorCollision.java

use super::super::block_collision::TouchedBox;
use crate::level::block::types::BlockState;
use crate::level::physics::{Axis, Direction};

/// Trapdoors are 0.1875 blocks thick on Java but 0.1825 blocks on Bedrock
#[derive(Debug, Clone, Copy)]
pub(in crate::translator::collision) struct TrapdoorCollision {
    facing: Direction,
}

impl TrapdoorCollision {
    pub fn new(state: BlockState) -> Option<Self> {
        let facing = if state.is_true("open") {
            state.facing()?
        } else if state.value("half") == Some("bottom") {
            Direction::Up
        } else {
            Direction::Down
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
    use crate::translator::collision::block_collision::tests::{assert_near, full_block, push};

    #[test]
    fn an_open_trapdoor_pushes_to_where_it_faces() {
        let trapdoor = full_block("oak_trapdoor", &[("facing", "east"), ("open", "true")]);
        let player = push(&trapdoor, [0.997, 0.0, 0.2], [1.597, 1.8, 0.8]);
        assert!(player.min_x() >= 1.0, "{}", player.min_x());
    }

    #[test]
    fn a_closed_trapdoor_pushes_up_or_down() {
        let trapdoor = |half| full_block("oak_trapdoor", &[("open", "false"), ("half", half)]);
        let player = push(&trapdoor("bottom"), [0.2, 0.997, 0.2], [0.8, 2.797, 0.8]);
        assert_eq!(player.min_y(), 1.0);
        let player = push(&trapdoor("top"), [0.2, -1.797, 0.2], [0.8, 0.003, 0.8]);
        assert_near(player.max_y(), 0.0);
    }
}
