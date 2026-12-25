//! Ported from: org/geysermc/geyser/translator/collision/fixes/BellCollision.java

use super::super::block_collision::TouchedBox;
use crate::level::block::types::BlockState;
use crate::level::physics::{Direction, COLLISION_TOLERANCE};

const MAX_PUSH_DISTANCE: f64 = 0.1875 + COLLISION_TOLERANCE * 1.01;

/// A bell on the ground is 0.1875 blocks higher on Java than on Bedrock
#[derive(Debug, Clone, Copy)]
pub(in crate::translator::collision) struct BellCollision {
    standing: bool,
}

impl BellCollision {
    pub fn new(state: BlockState) -> Self {
        Self { standing: state.value("attachment") == Some("floor") }
    }

    pub fn push(self, mut touched: TouchedBox) {
        if self.standing {
            touched.push(Direction::Up, MAX_PUSH_DISTANCE);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::translator::collision::block_collision::tests::{assert_near, full_block, push};

    #[test]
    fn only_a_standing_bell_lifts_the_player() {
        let feet_y = |attachment| {
            let bell = full_block("bell", &[("attachment", attachment)]);
            push(&bell, [0.2, 0.85, 0.2], [0.8, 2.65, 0.8]).min_y()
        };
        assert_near(feet_y("floor"), 1.0);
        assert_near(feet_y("ceiling"), 0.85);
    }
}
