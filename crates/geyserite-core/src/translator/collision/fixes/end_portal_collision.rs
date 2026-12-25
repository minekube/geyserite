//! Ported from: org/geysermc/geyser/translator/collision/fixes/EndPortalCollision.java

use super::super::block_collision::TouchedBox;
use crate::level::block::types::BlockState;
use crate::level::physics::{Direction, COLLISION_TOLERANCE};

const MAX_PUSH_DISTANCE: f64 = 0.1875 + COLLISION_TOLERANCE * 1.01;

/// Players bump into the eye in an end portal frame on Java, on Bedrock they don't
#[derive(Debug, Clone, Copy)]
pub(in crate::translator::collision) struct EndPortalCollision {
    eye: bool,
}

impl EndPortalCollision {
    pub fn new(state: BlockState) -> Self {
        Self { eye: state.is_true("eye") }
    }

    pub fn push(self, mut touched: TouchedBox) {
        if self.eye {
            touched.push(Direction::Up, MAX_PUSH_DISTANCE);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::translator::collision::block_collision::tests::{assert_near, full_block, push};

    #[test]
    fn only_a_frame_with_an_eye_lifts_the_player() {
        let feet_y = |eye| {
            let frame = full_block("end_portal_frame", &[("eye", eye)]);
            push(&frame, [0.2, 0.85, 0.2], [0.8, 2.65, 0.8]).min_y()
        };
        assert_near(feet_y("true"), 1.0);
        assert_near(feet_y("false"), 0.85);
    }
}
