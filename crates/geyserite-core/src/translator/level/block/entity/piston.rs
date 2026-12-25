//! Pistons push the player around. Bedrock clients only move the blocks of a piston, so we have to
//! move the player.
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/PistonBlockEntity.java
//! Ported from: org/geysermc/geyser/session/cache/PistonCache.java

use crate::entity::Vec3f;
use crate::level::block::types::BlockState;
use crate::level::physics::{BoundingBox, Direction, COLLISION_TOLERANCE};
use crate::session::cache::piston_cache::{is_slime_block, PistonAction, PistonState};
use crate::session::GeyserSession;
use crate::translator::protocol::java::block_event::{
    place_final_piston_blocks, send_piston_block_entity,
};
use crate::util::block_utils::BlockUtils;

type Vec3d = (f64, f64, f64);

/// Something is attached to a honey block if it is in this space above the block
const ABOVE_HONEY_HEIGHT: f64 = 0.1;

pub fn tick_pistons(session: &GeyserSession) {
    let pistons = {
        let mut cache = session.piston_cache().write();
        cache.reset_player_movement();
        cache.positions()
    };
    if pistons.is_empty() {
        return;
    }

    for position in pistons {
        let moved = session.piston_cache().write().move_piston(position);
        if let Some(piston) = moved {
            push_player(session, &piston);
            send_piston_block_entity(session, &piston);
        }
    }
    move_player(session);

    // After the movement, so that players don't get stuck in blocks
    let finished = session.piston_cache().write().take_final_blocks_to_place();
    for piston in &finished {
        place_final_piston_blocks(session, piston);
    }
    session.piston_cache().write().remove_finished();
}

/// Tells the client where the pistons moved the player to
fn move_player(session: &GeyserSession) {
    let (displacement, motion) = {
        let cache = session.piston_cache().read();
        (cache.player_displacement(), Vec3f::from(cache.player_motion()))
    };
    let vehicle = session.simulated_vehicle();
    let player = session.player_entity();
    let base = player.base();

    if motion != Vec3f::zero() {
        // A slime block throws them
        if let Some(vehicle) = vehicle {
            vehicle.base().set_motion(motion);
        } else {
            base.set_motion(motion);
            player.send_motion(session);
        }
    } else if displacement != (0.0, 0.0, 0.0) && vehicle.is_none() {
        let (x, y, z) = session.collision_manager().player_bounding_box().bottom_center();
        player.move_absolute(
            session,
            Vec3f::new(x as f32, y as f32, z as f32),
            base.yaw(),
            base.pitch(),
            base.head_yaw(),
            displacement.1 > 0.0 || base.is_on_ground(),
            true,
        );
    }
}

fn push_player(session: &GeyserSession, piston: &PistonState) {
    let on_ground = session.simulated_vehicle().map_or_else(
        || session.player_entity().base().is_on_ground(),
        |vehicle| vehicle.base().is_on_ground(),
    );

    // Pushes only count in the direction of the piston. Without this, players next to the side of
    // a block would be pushed too.
    let size = session.active_bounding_box();
    let (x, y, z) = piston.direction.unit_vector();
    let shrink = |axis: i32| (1 - axis.abs()) as f64 * COLLISION_TOLERANCE * 2.0;
    let resize = |x, y, z| {
        session.update_active_bounding_box(|it| {
            it.set_size_x(x);
            it.set_size_y(y);
            it.set_size_z(z);
        });
    };
    resize(size.size_x() - shrink(x), size.size_y() - shrink(y), size.size_z() - shrink(z));

    push_with_block(session, piston, piston.piston_head(), piston.piston_head_pos(), on_ground);
    // Slime blocks last, so that they don't throw players through the blocks in front of them
    for is_slime in [false, true] {
        for (position, java_state) in &piston.attached_blocks {
            let state = BlockState::from_java_id(*java_state);
            if is_slime_block(state) == is_slime {
                push_with_block(session, piston, state, *position, on_ground);
            }
        }
    }

    resize(size.size_x(), size.size_y(), size.size_z());
}

fn push_with_block(
    session: &GeyserSession,
    piston: &PistonState,
    state: BlockState,
    start: (i32, i32, i32),
    on_ground: bool,
) {
    let is_slime = is_slime_block(state);
    let progress = piston.movement_progress(piston.last_progress);
    let (x, y, z) = piston.get_movement();
    let movement = (x as f64, y as f64, z as f64);
    let start = (start.0 as f64, start.1 as f64, start.2 as f64);
    let along = |factor: f64| (movement.0 * factor, movement.1 * factor, movement.2 * factor);
    let add = |a: Vec3d, b: Vec3d| (a.0 + b.0, a.1 + b.1, a.2 + b.2);

    let end = add(start, movement);
    let solid = BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0);
    if solid.check_intersection(end.0, end.1, end.2, &session.active_bounding_box()) {
        touch(session, piston, is_slime, end);
    }

    let position = add(start, along(progress));
    let is_honey = state.block().is_some_and(|block| block.id() == "honey_block");
    if is_honey && on_ground && !piston.direction.is_vertical() && is_above_honey(session, state, position) {
        {
            let mut cache = session.piston_cache().write();
            cache.set_player_collided(true);
            cache.set_player_attached_to_honey(true);
        }
        displace_player(session, along((piston.progress - piston.last_progress).abs() as f64));
        return;
    }

    let Some(collision) = BlockUtils::get_collision(state.java_id()) else { return };
    let extend = along((1.0 - progress).min(0.5));
    let direction = movement_direction(piston);
    let player_box = session.active_bounding_box();
    let mut intersection = 0.0_f64;
    for mut block_box in collision.bounding_boxes().iter().copied() {
        block_box.extend(extend.0, extend.1, extend.2);
        block_box.translate(position.0, position.1, position.2);
        if !block_box.check_intersection(0.0, 0.0, 0.0, &player_box) {
            continue;
        }
        let size = player_box.intersection_size(&block_box, direction);
        if size < player_box.intersection_size(&block_box, direction.reversed()) {
            intersection = intersection.max(size);
        }
    }
    if intersection > 0.0 {
        displace_player(session, along(intersection + 0.01));
        touch(session, piston, is_slime, position);
    }
}

/// The player collides with a block. Slime blocks throw them if they are in front of it.
fn touch(session: &GeyserSession, piston: &PistonState, is_slime: bool, block: Vec3d) {
    let (x, y, z) = session.active_bounding_box().center();
    let (dx, dy, dz) = piston.get_movement();
    let mut cache = session.piston_cache().write();
    cache.set_player_collided(true);
    if !is_slime {
        return;
    }
    cache.set_player_slime_collision(true);

    let mut motion = cache.player_motion();
    let throw = |motion: &mut f32, movement: i32, player: f64, block: f64| {
        if movement != 0 && (player - (block + 0.5)) * movement as f64 > 0.0 {
            *motion = movement as f32;
        }
    };
    throw(&mut motion.0, dx, x, block.0);
    throw(&mut motion.1, dy, y, block.1);
    throw(&mut motion.2, dz, z, block.2);
    cache.set_player_motion(motion);
}

fn is_above_honey(session: &GeyserSession, honey: BlockState, (x, y, z): Vec3d) -> bool {
    let Some(collision) = BlockUtils::get_collision(honey.java_id()) else { return false };
    let Some(block) = collision.bounding_boxes().first() else { return false };
    let above = BoundingBox::new(
        0.5,
        block.max_y() + ABOVE_HONEY_HEIGHT / 2.0,
        0.5,
        block.size_x(),
        ABOVE_HONEY_HEIGHT,
        block.size_z(),
    );
    above.check_intersection(x, y, z, &session.active_bounding_box())
}

fn displace_player(session: &GeyserSession, displacement: Vec3d) {
    let delta = session.piston_cache().write().displace_player(displacement);
    // A piston can't push someone into a wall
    let (x, y, z) = session.collision_manager().correct_active_movement(session, delta);
    session.update_active_bounding_box(|it| it.translate(x, y, z));
}

fn movement_direction(piston: &PistonState) -> Direction {
    use crate::session::cache::PistonDirection;
    let direction = match piston.direction {
        PistonDirection::Down => Direction::Down,
        PistonDirection::Up => Direction::Up,
        PistonDirection::North => Direction::North,
        PistonDirection::South => Direction::South,
        PistonDirection::West => Direction::West,
        PistonDirection::East => Direction::East,
    };
    if piston.action == PistonAction::Pulling { direction.reversed() } else { direction }
}

#[cfg(test)]
mod tests {
    use geyserite_protocol_java::packets::clientbound::{BlockPos, ClientboundBlockEventPacket};

    use super::*;
    use crate::level::block::java_block::JavaBlock;
    use crate::translator::protocol::bedrock::player_auth_input::tests::{place, standing_player};
    use crate::translator::protocol::java::block_event::JavaBlockEventTranslator;
    use crate::translator::PacketTranslator;

    const EAST: u8 = 5;

    /// A piston at x = 6 pushes a block at x = 7 to the east. The player stands at x = 8.5.
    async fn push(block: &str, prepare: impl FnOnce(&GeyserSession)) -> GeyserSession {
        let session = standing_player().await;
        place(&session, (6, 64, 8), "minecraft:piston");
        place(&session, (7, 64, 8), block);
        prepare(&session);
        let event = ClientboundBlockEventPacket {
            position: BlockPos { x: 6, y: 64, z: 8 },
            raw_type: 0,
            raw_value: EAST,
            block_id: JavaBlock::by_identifier("minecraft:piston").unwrap().registry_id(),
        };
        JavaBlockEventTranslator.translate(&session, event);
        session
    }

    fn finish(session: &GeyserSession) -> Vec3f {
        for _ in 0..3 {
            tick_pistons(session);
        }
        session.player_entity().position()
    }

    #[tokio::test]
    async fn pistons_push_the_player() {
        let session = push("minecraft:stone", |_| {}).await;
        let position = finish(&session);
        assert!((position.x - 9.31).abs() < 0.01, "{position:?}");
        assert_eq!((position.y, position.z), (64.0, 8.5));
    }

    #[tokio::test]
    async fn pistons_do_not_push_the_player_into_a_wall() {
        let wall = |session: &GeyserSession| place(session, (9, 64, 8), "minecraft:stone");
        let position = finish(&push("minecraft:stone", wall).await);
        assert!((position.x - 8.7).abs() < 0.01, "{position:?}");
    }

    #[tokio::test]
    async fn slime_blocks_throw_the_player() {
        let session = push("minecraft:slime_block", |_| {}).await;
        tick_pistons(&session);
        assert_eq!(session.player_entity().base().motion(), Vec3f::new(1.0, 0.0, 0.0));
    }

    #[tokio::test]
    async fn honey_blocks_take_the_player_with_them() {
        let on_honey = |session: &GeyserSession| {
            session.player_entity().set_position(session, Vec3f::new(7.5, 64.9375, 8.5));
        };
        let position = finish(&push("minecraft:honey_block", on_honey).await);
        // The head of the piston is higher than honey and pushes too, up to 0.51 blocks per tick
        assert!((position.x - 8.52).abs() < 0.001, "{position:?}");
        assert!((position.y - 64.9375).abs() < 0.01, "{position:?}");
    }
}
