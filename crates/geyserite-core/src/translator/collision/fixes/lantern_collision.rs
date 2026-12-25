//! Ported from: org/geysermc/geyser/translator/collision/fixes/LanternCollision.java

use super::super::block_collision::TouchedBox;
use crate::level::block::types::BlockState;
use crate::level::physics::{Direction, COLLISION_TOLERANCE};

const MAX_PUSH_DISTANCE: f64 = 0.0625 + COLLISION_TOLERANCE * 1.01;

/// A lantern is 0.0625 blocks higher on Java
#[derive(Debug, Clone, Copy)]
pub(in crate::translator::collision) struct LanternCollision {
    hanging: bool,
}

impl LanternCollision {
    pub fn new(state: BlockState) -> Self {
        Self { hanging: state.is_true("hanging") }
    }

    pub fn push(self, mut touched: TouchedBox) {
        let direction = if self.hanging { Direction::Down } else { Direction::Up };
        touched.push(direction, MAX_PUSH_DISTANCE);
    }
}

#[cfg(test)]
mod tests {
    use crate::translator::collision::block_collision::tests::{assert_near, full_block, push};

    #[test]
    fn a_standing_lantern_pushes_up_and_a_hanging_one_down() {
        for name in ["lantern", "soul_lantern", "waxed_exposed_copper_lantern"] {
            let standing = full_block(name, &[("hanging", "false")]);
            assert_near(push(&standing, [0.2, 0.95, 0.2], [0.8, 2.75, 0.8]).min_y(), 1.0);
            let hanging = full_block(name, &[("hanging", "true")]);
            assert_near(push(&hanging, [0.2, -1.75, 0.2], [0.8, 0.05, 0.8]).max_y(), 0.0);
        }
    }
}
