//! Pistons move blocks and push the player around. Bedrock clients only show the moving blocks of a
//! piston, so we have to tell them which ones move, and we have to move the player.
//!
//! Ported from: org/geysermc/geyser/translator/level/block/entity/PistonBlockEntity.java
//! Ported from: org/geysermc/geyser/session/cache/PistonCache.java

use std::collections::{HashMap, HashSet, VecDeque};

use bedrock_protocol_rs::packet::UpdateBlockPacket;
use nbtx::Value;

use super::{bedrock_only_tag, block_state_nbt, constant_tag, piston_tag};
use crate::entity::Vec3f;
use crate::level::block::java_block::BlockClass;
use crate::level::block::types::BlockState;
use crate::level::block::update::update_block;
use crate::level::block::{
    can_piston_destroy_block, can_piston_move_block, is_block_attached, is_block_sticky,
};
use crate::level::physics::{BoundingBox, Direction, COLLISION_TOLERANCE};
use crate::registry::BlockMappings;
use crate::session::cache::piston_cache::{is_slime_block, PistonAction, PistonState};
use crate::session::GeyserSession;
use crate::util::block_entity_utils::update_block_entity;
use crate::util::block_utils::BlockUtils;

type BlockPos = (i32, i32, i32);
type Vec3d = (f64, f64, f64);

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
            update_block_entity(session, &moving_piston_tag(&piston), piston.position);
        }
    }
    move_player(session);

    // After the movement, so that players don't get stuck in blocks
    let finished = session.piston_cache().write().take_final_blocks_to_place();
    for piston in &finished {
        place_final_blocks(session, piston);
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
    let (x, y, z) = piston.get_movement();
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
    start: BlockPos,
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
    // Also on something that lies on the honey, such as a carpet
    let height = 1.5 - block.max_y();
    let above =
        BoundingBox::new(0.5, block.max_y() + height / 2.0, 0.5, block.size_x(), height, block.size_z());
    above.check_intersection(x, y, z, &session.active_bounding_box())
}

fn displace_player(session: &GeyserSession, displacement: Vec3d) {
    let delta = session.piston_cache().write().displace_player(displacement);
    // A piston can't push someone into a wall
    let (x, y, z) = session.collision_manager().correct_active_movement(session, delta);
    session.update_active_bounding_box(|it| it.translate(x, y, z));
}

fn movement_direction(piston: &PistonState) -> Direction {
    let direction = piston.direction;
    if piston.action == PistonAction::Pulling { direction.reversed() } else { direction }
}

fn add(a: BlockPos, b: BlockPos) -> BlockPos {
    (a.0 + b.0, a.1 + b.1, a.2 + b.2)
}

/// Starts to push or pull what is in front of the piston, unless it does that already
///
/// Ported from: `PistonBlockEntity.setAction(PistonValueType)`
pub fn set_action(session: &GeyserSession, piston: PistonState, action: PistonAction) {
    if piston.action != action {
        start_with(session, piston, action, find_affected_blocks);
    }
}

/// Starts to push or pull these blocks, which are given by their positions
///
/// Ported from: `PistonBlockEntity.setAction(PistonValueType, Map)`
pub fn start(
    session: &GeyserSession,
    piston: PistonState,
    action: PistonAction,
    blocks: HashMap<BlockPos, i32>,
) {
    start_with(session, piston, action, |_, _| {
        if blocks.len() <= 12 { blocks } else { HashMap::new() }
    });
}

fn start_with(
    session: &GeyserSession,
    mut piston: PistonState,
    action: PistonAction,
    find_blocks: impl FnOnce(&GeyserSession, &PistonState) -> HashMap<BlockPos, i32>,
) {
    if !piston.placed_final_blocks {
        piston.placed_final_blocks = true;
        place_final_blocks(session, &piston);
    }
    session.piston_cache().write().remove_moving_blocks(&piston);

    piston.action = action;
    piston.attached_blocks.clear();
    // Blocks only move when pushing or pulling with sticky pistons
    let moves_blocks = action == PistonAction::Pushing
        || (action == PistonAction::Pulling && piston.sticky);
    if moves_blocks {
        piston.attached_blocks = find_blocks(session, &piston);
        for position in piston.attached_blocks.keys() {
            update_block(session, 0, *position);
        }
    }
    if action != PistonAction::Pushing {
        remove_piston_head(session, &piston);
    }
    piston.placed_final_blocks = false;
    piston.time_since_completion = 0;
    // Both are set, so that even pistons that take 0 ticks are animated
    piston.progress = if action == PistonAction::Pushing { 0.0 } else { 1.0 };
    piston.last_progress = piston.progress;

    {
        let mut cache = session.piston_cache().write();
        if moves_blocks {
            for position in piston.attached_blocks.keys() {
                cache.add_moving_block(*position, piston.position);
            }
            cache.add_moving_block(piston.piston_head_pos(), piston.position);
        }
        cache.set_piston(piston.position, piston.clone());
    }
    if moves_blocks {
        create_moving_blocks(session, &piston);
    }
    update_block_entity(session, &moving_piston_tag(&piston), piston.position);
}

fn remove_piston_head(session: &GeyserSession, piston: &PistonState) {
    let position = piston.block_in_front();
    let state = session.block_at(position);
    let is_head = state.block().is_some_and(|block| block.id() == "piston_head");
    // With Erosion the server removes the head, but only we know that the client has to know
    if is_head || (session.erosion().is_active() && state.java_id() == 0) {
        update_block(session, 0, position);
    }
}

/// Finds the blocks that will be pushed or pulled by the piston
fn find_affected_blocks(session: &GeyserSession, piston: &PistonState) -> HashMap<BlockPos, i32> {
    let is_pushing = piston.action == PistonAction::Pushing;
    let in_front = piston.block_in_front();
    let movement = piston.get_movement();
    let mut blocks = HashMap::new();
    // The piston and its head don't move themselves
    let mut checked = HashSet::from([piston.position]);
    let mut to_check = VecDeque::new();
    if is_pushing {
        // There may still be a head
        remove_piston_head(session, piston);
        to_check.push_back(in_front);
    } else {
        checked.insert(in_front);
        to_check.push_back((
            in_front.0 - movement.0,
            in_front.1 - movement.1,
            in_front.2 - movement.2,
        ));
    }

    while let Some(position) = to_check.pop_front() {
        if blocks.len() > 12 {
            break;
        }
        if !checked.insert(position) {
            continue;
        }
        let state = session.block_at(position).java_id();
        if state == 0 {
            continue;
        }
        if !can_piston_move_block(state, is_pushing) {
            if can_piston_destroy_block(state) {
                continue;
            }
            // It can't be moved or destroyed, so it blocks all others
            return HashMap::new();
        }
        blocks.insert(position, state);
        if is_block_sticky(state) {
            // Honey and slime blocks take the blocks next to them with them
            for direction in Direction::VALUES {
                let offset = direction.unit_vector();
                let offset = (offset.x, offset.y, offset.z);
                let adjacent = add(position, offset);
                if offset == movement
                    || adjacent == piston.position
                    || (!is_pushing && adjacent == in_front)
                {
                    continue;
                }
                let adjacent_state = session.block_at(adjacent).java_id();
                if adjacent_state == 0
                    || !is_block_attached(state, adjacent_state)
                    || !can_piston_move_block(adjacent_state, false)
                {
                    continue;
                }
                if is_block_sticky(adjacent_state) {
                    // The blocks next to this one have to be checked too
                    to_check.push_back(adjacent);
                } else {
                    blocks.insert(adjacent, adjacent_state);
                    checked.insert(adjacent);
                    to_check.push_back(add(adjacent, movement));
                }
            }
        }
        to_check.push_back(add(position, movement));
    }
    if blocks.len() > 12 { HashMap::new() } else { blocks }
}

/// Shows the moving blocks at the positions where they will end
fn create_moving_blocks(session: &GeyserSession, piston: &PistonState) {
    let Some(mappings) = session.block_mappings() else { return };
    let mut player_box = session.active_bounding_box();
    if piston.direction == Direction::Up {
        // Extend the box down, to catch collisions when the player is falling down
        player_box.extend(0.0, -256.0, 0.0);
        player_box.set_size_x(player_box.size_x() + 0.5);
        player_box.set_size_z(player_box.size_z() + 0.5);
    }

    for (&start, &state) in &piston.attached_blocks {
        let state = BlockState::from_java_id(state);
        let end = add(start, piston.get_movement());
        if is_in_block(&player_box, start) || is_in_block(&player_box, end) {
            let mut cache = session.piston_cache().write();
            cache.set_player_collided(true);
            if is_slime_block(state) {
                cache.set_player_slime_collision(true);
            }
            // Don't place moving blocks that collide with the player because of
            // https://bugs.mojang.com/browse/MCPE-96035
            continue;
        }
        let moving_block = mappings.bedrock_moving_block().runtime_id as u32;
        session.send_packet(&UpdateBlockPacket::with_flag_all(end.0, end.1, end.2, moving_block));
        update_block_entity(session, &moving_block_tag(&mappings, end, state, piston), end);
    }
}

fn is_in_block(player_box: &BoundingBox, (x, y, z): BlockPos) -> bool {
    BoundingBox::for_block(x, y, z).intersects(player_box)
}

/// Places the blocks where they are now, except for those that collide with the player. They would
/// fall off the block, and the server updates these blocks later.
fn place_final_blocks(session: &GeyserSession, piston: &PistonState) {
    let player_box = session.active_bounding_box();
    let movement = piston.get_movement();
    for start in piston.attached_blocks.keys() {
        let end = add(*start, movement);
        if !is_in_block(&player_box, end) {
            // The state may have changed since the piston started
            update_block(session, session.block_at(end).java_id(), end);
        }
    }
    if piston.action == PistonAction::Pushing {
        let head = add(piston.piston_head_pos(), movement);
        if !is_in_block(&player_box, head) {
            update_block(session, piston.piston_head().java_id(), head);
        }
    }
}

/// Ported from: `PistonBlockEntity.buildPistonTag`
fn moving_piston_tag(piston: &PistonState) -> Value {
    let state = piston.get_bedrock_state() as i8;
    let (progress, last_progress) = (piston.progress, piston.last_progress);
    let mut tag = piston_tag(piston.position, progress, last_progress, state, piston.sticky);
    let blocks = piston.flattened_attached_blocks();
    tag.insert("AttachedBlocks".into(), Value::IntArray(blocks));
    Value::Compound(tag)
}

/// Ported from: `PistonBlockEntity.buildMovingBlockTag`
fn moving_block_tag(
    mappings: &BlockMappings,
    position: BlockPos,
    state: BlockState,
    piston: &PistonState,
) -> Value {
    let block = block_state_nbt(mappings.get_bedrock_block(state.java_id()));
    let expanding = piston.action == PistonAction::Pushing;
    let mut tag = constant_tag("MovingBlock", position);
    tag.insert("expanding".into(), Value::Byte(expanding.into()));
    tag.insert("movingBlock".into(), Value::Compound(block));
    tag.insert("isMovable".into(), Value::Byte(1));
    tag.insert("pistonPosX".into(), Value::Int(piston.position.0));
    tag.insert("pistonPosY".into(), Value::Int(piston.position.1));
    tag.insert("pistonPosZ".into(), Value::Int(piston.position.2));
    if state.block().is_some_and(|block| block.class() == BlockClass::PistonBlock) {
        if let Some(entity) = bedrock_only_tag(mappings, state, position) {
            tag.insert("movingEntity".into(), Value::Compound(entity));
        }
    }
    Value::Compound(tag)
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
    async fn push(block: &str, prepare: impl FnOnce(&GeyserSession)) -> std::sync::Arc<GeyserSession> {
        let session = standing_player().await;
        place(&session, (6, 64, 8), "minecraft:piston");
        place(&session, (7, 64, 8), block);
        prepare(&session);
        piston_event(&session, 0);
        session
    }

    fn piston_event(session: &GeyserSession, raw_type: u8) {
        let event = ClientboundBlockEventPacket {
            position: BlockPos { x: 6, y: 64, z: 8 },
            raw_type,
            raw_value: EAST,
            block_id: JavaBlock::by_identifier("minecraft:piston").unwrap().registry_id(),
        };
        JavaBlockEventTranslator.translate(session, event);
    }

    /// The block in the row of the piston
    fn block(session: &GeyserSession, x: i32) -> &'static str {
        session.block_at((x, 64, 8)).block().unwrap().id()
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
        let position = finish(&*push("minecraft:stone", wall).await);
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
        let position = finish(&*push("minecraft:honey_block", on_honey).await);
        // The head of the piston is higher than honey and pushes too, up to 0.51 blocks per tick
        assert!((position.x - 8.52).abs() < 0.001, "{position:?}");
        assert!((position.y - 64.9375).abs() < 0.01, "{position:?}");
    }

    #[tokio::test]
    async fn honey_blocks_also_take_the_player_on_something_that_lies_on_them() {
        for (height, moved) in [(1.4, 1.0), (1.6, 0.0)] {
            let above_honey = |session: &GeyserSession| {
                session.player_entity().set_position(session, Vec3f::new(7.5, 64.0 + height, 8.5));
            };
            let position = finish(&*push("minecraft:honey_block", above_honey).await);
            assert!((position.x - 7.5 - moved).abs() < 0.02, "{height}: {position:?}");
        }
    }

    #[tokio::test]
    async fn a_retracting_piston_loses_its_head_and_pulls_the_block() {
        let session = push("minecraft:stone", |_| {}).await;
        finish(&session);
        // The state of the server, which has moved the blocks by now
        place(&session, (6, 64, 8), "minecraft:sticky_piston");
        place(&session, (8, 64, 8), "minecraft:stone");
        session.piston_cache().write().clear();
        assert_eq!(block(&session, 7), "piston_head");

        piston_event(&session, 1);
        assert_eq!((block(&session, 7), block(&session, 8)), ("air", "air"));
        let piston = session.piston_cache().read().get_piston(&(6, 64, 8)).cloned().unwrap();
        assert!(piston.sticky);
        assert_eq!(piston.flattened_attached_blocks(), [8, 64, 8]);
        assert_eq!((piston.progress, piston.get_movement()), (1.0, (-1, 0, 0)));

        // The same event again must not start it again
        tick_pistons(&session);
        piston_event(&session, 1);
        let progress = session.piston_cache().read().get_piston(&(6, 64, 8)).unwrap().progress;
        assert_eq!(progress, 0.5);
    }

    #[tokio::test]
    async fn a_cancelled_push_only_removes_the_head() {
        let session = push("minecraft:stone", |_| {}).await;
        finish(&session);
        piston_event(&session, 2);
        assert_eq!(block(&session, 7), "air");
        let cache = session.piston_cache().read();
        let piston = cache.get_piston(&(6, 64, 8)).unwrap();
        assert_eq!(piston.action, PistonAction::CancelledMidPush);
        assert!(piston.attached_blocks.is_empty());
        assert!(cache.get_moving_block_piston(&(7, 64, 8)).is_none());
    }

    #[test]
    fn a_moving_block_knows_its_piston() {
        use crate::level::block::java_block::state;
        use crate::registry::{BedrockBlock, BedrockBlockStateValue};

        let log = state("oak_log", &[("axis", "x")]);
        let bedrock_log = BedrockBlock {
            runtime_id: 0,
            identifier: "minecraft:oak_log".into(),
            states: [("pillar_axis".into(), BedrockBlockStateValue::String("x".into()))].into(),
        };
        let mappings = BlockMappings {
            java_to_bedrock: vec![0; log.java_id() as usize + 1],
            bedrock_blocks: vec![bedrock_log],
            ..Default::default()
        };
        let mut piston = PistonState::new((4, 65, -2), Direction::East, false, false);
        piston.action = PistonAction::Pushing;

        let moving = |state| match moving_block_tag(&mappings, (5, 65, -2), state, &piston) {
            Value::Compound(tag) => tag,
            _ => unreachable!(),
        };
        let tag = moving(log);
        let states = [("pillar_axis".to_string(), Value::String("x".into()))];
        let expected = [
            ("name".to_string(), Value::String("minecraft:oak_log".into())),
            ("states".to_string(), Value::Compound(states.into())),
        ];
        assert_eq!(tag["movingBlock"], Value::Compound(expected.into()));
        assert_eq!(tag["pistonPosX"], Value::Int(4));
        assert_eq!(tag["expanding"], Value::Byte(1));
        assert!(!tag.contains_key("movingEntity"));
        assert!(moving(state("piston", &[])).contains_key("movingEntity"));
    }

    #[test]
    fn a_moving_piston_has_the_blocks_it_moves() {
        let mut piston = PistonState::new((4, 65, -2), Direction::East, true, false);
        piston.attached_blocks.insert((5, 65, -2), 1);
        let Value::Compound(tag) = moving_piston_tag(&piston) else { unreachable!() };
        assert_eq!(tag["AttachedBlocks"], Value::IntArray(vec![5, 65, -2]));
        assert_eq!(tag["Sticky"], Value::Byte(1));
        assert_eq!(tag["isMovable"], Value::Byte(0));
    }
}
