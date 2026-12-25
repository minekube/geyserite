//! Ported from: org/geysermc/geyser/translator/collision/fixes/SeaPickleCollision.java

use super::super::block_collision::TouchedBox;
use crate::level::physics::{Direction, COLLISION_TOLERANCE};

/// Players walk through sea pickles on Bedrock but not on Java
#[derive(Debug, Clone, Copy)]
pub(in crate::translator::collision) struct SeaPickleCollision;

impl SeaPickleCollision {
    pub fn push(self, mut touched: TouchedBox) {
        let height = touched.block.max_y() - touched.block_y as f64;
        touched.push(Direction::Up, height + COLLISION_TOLERANCE * 1.01);
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::block_collision::tests::full_block;
    use crate::level::physics::BoundingBox;

    #[test]
    fn a_player_in_a_sea_pickle_stands_on_it() {
        let mut player = BoundingBox::from_min_max(0.2, 3.0, 0.2, 0.8, 4.8, 0.8);
        full_block("sea_pickle", &[]).push_out(0, 3, 0, &mut player);
        assert_eq!(player.min_y(), 4.0);
    }
}
