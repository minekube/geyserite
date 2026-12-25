//! Ported from: org/geysermc/geyser/translator/collision/fixes/ConduitCollision.java

use super::super::block_collision::TouchedBox;
use crate::level::physics::{Direction, COLLISION_TOLERANCE};

const MAX_PUSH_DISTANCE: f64 = 0.1875 + COLLISION_TOLERANCE * 1.01;

/// A conduit floats a bit above the ground on Java, on Bedrock it stands on it
#[derive(Debug, Clone, Copy)]
pub(in crate::translator::collision) struct ConduitCollision;

impl ConduitCollision {
    pub fn push(self, mut touched: TouchedBox) {
        touched.push(Direction::Up, MAX_PUSH_DISTANCE);
    }
}

#[cfg(test)]
mod tests {
    use crate::translator::collision::block_collision::tests::{full_block, push};

    #[test]
    fn a_conduit_lifts_the_player() {
        let conduit = full_block("conduit", &[]);
        assert_eq!(push(&conduit, [0.2, 0.85, 0.2], [0.8, 2.65, 0.8]).min_y(), 1.0);
    }
}
