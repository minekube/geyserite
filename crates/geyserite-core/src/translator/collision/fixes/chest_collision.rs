//! Ported from: org/geysermc/geyser/translator/collision/fixes/ChestCollision.java

use super::super::block_collision::BlockCollision;
use crate::level::physics::{BoundingBox, CollisionManager, COLLISION_TOLERANCE};
use crate::session::GeyserSession;

/// A chest is 0.875 blocks high on Java but 0.95 blocks on Bedrock
#[derive(Debug, Clone, Copy)]
pub(in crate::translator::collision) struct ChestCollision;

impl ChestCollision {
    pub fn push_up_for_teleport(self) -> f64 {
        0.075
    }

    /// Lets a player who landed on the chest fall the rest of the way to where it ends on Java
    pub fn correct_position(
        self,
        chest: &BlockCollision,
        session: &GeyserSession,
        (x, y, z): (i32, i32, i32),
        player_box: &mut BoundingBox,
    ) {
        let player = session.player_entity();
        if !player.is_colliding_vertically() {
            return;
        }

        // Slightly bigger to see if the player really is at the block
        let mut expanded = *player_box;
        expanded.set_size_y(player_box.size_y() + COLLISION_TOLERANCE * 2.0);
        let velocity = player.last_tick_end_velocity().y as f64;
        let position = player.position();
        if velocity > 0.0
            || expanded.min_y() - position.y as f64 > 0.0
            || chest.check_intersection_i(x, y, z, &expanded)
        {
            return;
        }

        let mut previous = *player_box;
        previous.set_middle_x(position.x as f64);
        previous.set_middle_y(position.y as f64 + player_box.size_y() / 2.0);
        previous.set_middle_z(position.z as f64);

        // How far the player could have fallen with the velocity of the last tick
        let movement = (0.0, velocity, 0.0);
        let (_, fall, _) = CollisionManager::correct_movement_for_collisions(
            session, movement, &previous, true, false,
        );
        let fall = fall.max(velocity);
        // Better don't move the player silently if they fell almost as far, and never move them up
        if (velocity - fall).abs() <= COLLISION_TOLERANCE || fall > COLLISION_TOLERANCE {
            return;
        }
        previous.translate(0.0, fall, 0.0);
        player_box.set_middle_y(previous.middle_y());
    }
}
