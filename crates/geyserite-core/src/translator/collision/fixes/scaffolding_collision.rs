//! Ported from: org/geysermc/geyser/translator/collision/fixes/ScaffoldingCollision.java

use super::super::block_collision::BlockCollision;
use crate::level::block::types::BlockState;
use crate::level::physics::{BoundingBox, COLLISION_TOLERANCE};
use crate::session::GeyserSession;

/// Bedrock only lets players climb in scaffolding if their entity flags say that they are in it
#[derive(Debug, Clone, Copy)]
pub(in crate::translator::collision) struct ScaffoldingCollision {
    /// Whether it has a floor
    bottom: bool,
}

impl ScaffoldingCollision {
    pub fn new(state: BlockState) -> Self {
        Self { bottom: state.is_true("bottom") && state.number("distance") != Some(0) }
    }

    pub fn correct_position(
        self,
        scaffolding: &BlockCollision,
        session: &GeyserSession,
        (x, y, z): (i32, i32, i32),
        player: &mut BoundingBox,
    ) {
        let collisions = session.collision_manager();

        // Don't check below the player
        let mut shifted = *player;
        shifted.set_size_y(player.size_y() - 0.001);
        shifted.set_middle_y(player.middle_y() + 0.002);
        let intersected = scaffolding.check_intersection_i(x, y, z, &shifted);

        let can_stand_on = player.min_y() >= (y + 1) as f64 && !session.sneaking();
        // The floor is 0.125 blocks high on Java, on Bedrock there is none
        if !can_stand_on && self.bottom && player.min_y() >= y as f64 {
            let distance = y as f64 + 0.125 - player.min_y();
            if distance.abs() < 0.125 + COLLISION_TOLERANCE * 1.01 {
                player.translate(0.0, distance, 0.0);
            }
        }

        if intersected {
            collisions.set_touching_scaffolding(true);
            collisions.set_on_scaffolding(true);
            return;
        }
        // Check slightly below the player
        let mut shifted = *player;
        shifted.set_size_y(player.size_y() + 0.001);
        shifted.set_middle_y(player.middle_y() - 0.002);
        if scaffolding.check_intersection_i(x, y, z, &shifted) {
            collisions.set_on_scaffolding(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::level::physics::BoundingBox;
    use crate::session::GeyserSession;
    use crate::translator::collision::block_collision::tests::{assert_near, full_block};

    #[tokio::test]
    async fn a_player_knows_if_they_are_in_or_on_scaffolding() {
        let session = GeyserSession::for_test().await;
        let collisions = session.collision_manager();
        let scaffolding = full_block("scaffolding", &[("bottom", "false")]);
        for (feet_y, touching, on) in [(0.5, true, true), (1.0, false, true), (1.5, false, false)] {
            collisions.set_touching_scaffolding(false);
            collisions.set_on_scaffolding(false);
            let mut player = BoundingBox::from_min_max(0.2, feet_y, 0.2, 0.8, feet_y + 1.8, 0.8);
            scaffolding.correct_position(&session, 0, 0, 0, &mut player);
            assert_eq!(collisions.is_touching_scaffolding(), touching, "in it at {feet_y}");
            assert_eq!(collisions.is_on_scaffolding(), on, "on it at {feet_y}");
        }
    }

    #[tokio::test]
    async fn the_floor_of_scaffolding_lifts_the_player() {
        let session = GeyserSession::for_test().await;
        let floor = full_block("scaffolding", &[("bottom", "true"), ("distance", "1")]);
        let mut player = BoundingBox::from_min_max(0.2, 0.0, 0.2, 0.8, 1.8, 0.8);
        floor.correct_position(&session, 0, 0, 0, &mut player);
        assert_near(player.min_y(), 0.125);
    }
}
