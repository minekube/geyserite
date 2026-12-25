//! Where the player and vehicles are allowed to go
//!
//! Ported from: org/geysermc/geyser/level/physics/CollisionManager.java

use std::sync::atomic::{AtomicBool, Ordering};

use bedrock_protocol_rs::packet::{MoveMode, MovePlayerPacket};
use parking_lot::Mutex;

use super::{Axis, BlockPositionIterator, BoundingBox, CollisionResult};
use crate::entity::player::PLAYER_OFFSET;
use crate::entity::vehicle::ClientVehicle;
use crate::entity::{EntityFlag, SessionPlayerEntity, Vec3f};
use crate::level::block::BlockState;
use crate::session::GeyserSession;
use crate::translator::collision::BlockCollision;
use crate::util::block_utils::BlockUtils;
use crate::util::math::decimal_f32_as_f64;
use crate::util::TriState;

/// Additional space where blocks are checked, because NoCheatPlus doesn't let players be right up
/// against a block
pub const COLLISION_TOLERANCE: f64 = 0.00001;

/// How high the player can step up without a jump
const PLAYER_STEP_UP: f64 = 0.6;

/// The square of how far the client can be off before we send it back to where it should be
const INCORRECT_MOVEMENT_THRESHOLD: f64 = 0.08;

/// How far below the top of a block a teleport still ends on the block
const POSITION_ADJUSTMENT_MARGIN: f64 = 0.05;

/// No real movement covers this many blocks on one axis in a tick
const MAX_MOVEMENT_PER_TICK: f64 = 64.0;

type Vec3d = (f64, f64, f64);

/// The collision of lava for a strider, who walks on it
pub(crate) fn fluid_collision() -> BlockCollision {
    BlockCollision::new(vec![BoundingBox::new(0.5, 0.25, 0.5, 1.0, 0.5, 1.0)])
}

/// The box of the player, and what it touches
pub struct CollisionManager {
    player_bounding_box: Mutex<BoundingBox>,
    scale: Mutex<f64>,
    /// Whether the player is inside scaffolding
    touching_scaffolding: AtomicBool,
    /// Whether the player is on top of scaffolding
    on_scaffolding: AtomicBool,
}

impl CollisionManager {
    pub fn new() -> Self {
        Self {
            player_bounding_box: Mutex::new(BoundingBox::new(0.0, 0.0, 0.0, 0.6, 1.8, 0.6)),
            scale: Mutex::new(1.0),
            touching_scaffolding: AtomicBool::new(false),
            on_scaffolding: AtomicBool::new(false),
        }
    }

    pub fn player_bounding_box(&self) -> BoundingBox {
        *self.player_bounding_box.lock()
    }

    pub fn set_player_bounding_box(&self, bounding_box: BoundingBox) {
        *self.player_bounding_box.lock() = bounding_box;
    }

    pub fn set_scale(&self, scale: f32) {
        *self.scale.lock() = scale as f64;
    }

    pub fn is_touching_scaffolding(&self) -> bool {
        self.touching_scaffolding.load(Ordering::Acquire)
    }

    pub fn set_touching_scaffolding(&self, touching: bool) {
        self.touching_scaffolding.store(touching, Ordering::Release);
    }

    pub fn is_on_scaffolding(&self) -> bool {
        self.on_scaffolding.load(Ordering::Acquire)
    }

    pub fn set_on_scaffolding(&self, on: bool) {
        self.on_scaffolding.store(on, Ordering::Release);
    }

    /// Moves the box to where the player is now
    pub fn move_player_bounding_box(&self, player: &SessionPlayerEntity, position: Vec3f) {
        self.resize_player_bounding_box(player);
        move_to(
            &mut self.player_bounding_box.lock(),
            (position.x as f64, position.y as f64, position.z as f64),
        );
    }

    /// Gives the box the size of the player. The feet stay where they are.
    pub fn resize_player_bounding_box(&self, player: &SessionPlayerEntity) {
        let height = player.base().bounding_box_height() as f64;
        let width = player.base().bounding_box_width() as f64;
        let scale = *self.scale.lock();
        let mut player_box = self.player_bounding_box.lock();
        let feet_y = player_box.min_y();
        player_box.set_middle_y(feet_y + height / 2.0);
        player_box.set_size_y(height);
        player_box.set_size_x(width);
        player_box.set_size_z(width);
        player_box.scale(scale, scale, scale);
    }

    /// Turns the position the client sent into the one for the Java server. Sends the client back
    /// if it went through a piston.
    ///
    /// Returns `None` if the Java server should not know about this movement.
    pub fn adjust_bedrock_position(
        &self,
        session: &GeyserSession,
        bedrock_position: Vec3f,
        on_ground: bool,
        teleported: bool,
    ) -> Option<CollisionResult> {
        // Bedrock clients tend to fall off of honey blocks, so the piston moves them
        if session.piston_cache().read().player_attached_to_honey() {
            return None;
        }

        // A cast to a double is not exact, players would get stuck when they walk next to a wall
        let position = (
            decimal_f32_as_f64(bedrock_position.x),
            decimal_f32_as_f64(bedrock_position.y) - decimal_f32_as_f64(PLAYER_OFFSET),
            decimal_f32_as_f64(bedrock_position.z),
        );
        let mut player_box = self.player_bounding_box();

        // The vehicle collides, not the player
        if session.simulated_vehicle_box().is_some() {
            move_to(&mut player_box, position);
            self.set_player_bounding_box(player_box);
            let (x, y, z) = player_box.bottom_center();
            return Some(CollisionResult::new(x, y, z, TriState::NotSet));
        }

        let movement = subtract(position, player_box.bottom_center());
        let adjusted = self.correct_player_movement(session, movement, false, teleported);
        let motion = session.piston_cache().read().player_motion();
        player_box.translate(adjusted.0, adjusted.1, adjusted.2);
        player_box.translate(motion.0 as f64, motion.1 as f64, motion.2 as f64);
        self.set_player_bounding_box(player_box);
        self.correct_player_position(session);

        let (collided, is_slime) = {
            let pistons = session.piston_cache().read();
            (pistons.player_collided(), pistons.player_slime_collision())
        };
        // The server can't complain about our movement if we never send it
        if collided {
            return None;
        }

        let new_on_ground = (adjusted.1 != movement.1 && movement.1 < 0.0) || on_ground;
        let (dx, dy, dz) = subtract(movement, adjusted);
        let is_off = dx * dx + dy * dy + dz * dz > INCORRECT_MOVEMENT_THRESHOLD;
        // The client would dismount if it's in a vehicle
        if (on_ground != new_on_ground || is_off)
            && !session.player_entity().is_in_vehicle()
            && motion == (0.0, 0.0, 0.0)
            && !is_slime
        {
            self.recalculate_position(session);
            return None;
        }

        let (x, mut y, z) = self.player_bounding_box().bottom_center();
        if !new_on_ground {
            // Rounding errors can make Java think that the player is in a block
            y = format!("{y:.5}").parse().unwrap_or(y);
        }
        Some(CollisionResult::new(x, y, z, on_ground.into()))
    }

    /// Sends the client back to where we think it is
    pub fn recalculate_position(&self, session: &GeyserSession) {
        let player = session.player_entity();
        session.send_packet(&MovePlayerPacket {
            runtime_entity_id: player.geyser_id(),
            position: player.bedrock_position(session).into(),
            rotation: player.base().bedrock_rotation().into(),
            mode: MoveMode::Normal,
            ..Default::default()
        });
    }

    /// Silently makes up for floating point errors and for blocks which differ on Bedrock, see
    /// [`BlockCollision::correct_position`]
    pub fn correct_player_position(&self, session: &GeyserSession) {
        // The collision of scaffolding sets these
        self.set_touching_scaffolding(false);
        self.set_on_scaffolding(false);

        let mut player_box = self.player_bounding_box();
        let mut iter = Self::collidable_blocks_iterator(session, &player_box);
        for java_state in session.get_blocks_at(&mut iter) {
            let (x, y, z) = (iter.x(), iter.y(), iter.z());
            iter.next();
            // Their offset in the block is random on both editions
            if is_collision_ignored(java_state) {
                continue;
            }
            if let Some(collision) = BlockUtils::get_collision(java_state) {
                collision.correct_position(session, x, y, z, &mut player_box);
            }
        }
        self.set_player_bounding_box(player_box);
        self.update_scaffolding_flags(session, true);
    }

    pub fn correct_player_movement(
        &self,
        session: &GeyserSession,
        movement: Vec3d,
        check_world: bool,
        teleported: bool,
    ) -> Vec3d {
        // The client already made sure that it doesn't walk through blocks, but it doesn't know
        // where the blocks of a piston are
        if teleported || (!check_world && !session.piston_cache().read().has_active_pistons()) {
            return movement;
        }
        Self::correct_movement(
            session,
            movement,
            &self.player_bounding_box(),
            session.player_entity().base().is_on_ground(),
            PLAYER_STEP_UP,
            check_world,
            false,
        )
    }

    /// Stops a movement of the vehicle we simulate, or of the player, at blocks
    pub fn correct_active_movement(&self, session: &GeyserSession, movement: Vec3d) -> Vec3d {
        let Some(vehicle) = session.simulated_vehicle() else {
            return self.correct_player_movement(session, movement, true, false);
        };
        let Some((step_height, walks_on_lava)) = session.with_mounted_vehicle(|vehicle| {
            (vehicle.component().step_height as f64, vehicle.can_walk_on_lava())
        }) else {
            return movement;
        };
        Self::correct_movement(
            session,
            movement,
            &session.active_bounding_box(),
            vehicle.base().is_on_ground(),
            step_height,
            true,
            walks_on_lava,
        )
    }

    /// Stops a movement at blocks, but steps up where possible
    ///
    /// Ported from: `CollisionManager.correctMovement`
    pub fn correct_movement(
        session: &GeyserSession,
        movement: Vec3d,
        bounding_box: &BoundingBox,
        on_ground: bool,
        step_up: f64,
        check_world: bool,
        walk_on_lava: bool,
    ) -> Vec3d {
        let correct = |movement, bounding_box: &BoundingBox| {
            Self::correct_movement_for_collisions(
                session, movement, bounding_box, check_world, walk_on_lava,
            )
        };
        let horizontal_length = |(x, _, z): Vec3d| x * x + z * z;

        let adjusted = if movement == (0.0, 0.0, 0.0) {
            movement
        } else {
            correct(movement, bounding_box)
        };
        let on_ground = on_ground || (adjusted.1 != movement.1 && movement.1 < 0.0);
        if !on_ground || (adjusted.0 == movement.0 && adjusted.2 == movement.2) {
            return adjusted;
        }

        let mut stepped = correct((movement.0, step_up, movement.2), bounding_box);
        let mut stretched = *bounding_box;
        stretched.extend(movement.0, 0.0, movement.2);
        let (_, max_step_up, _) = correct((0.0, step_up, 0.0), &stretched);
        if max_step_up < step_up {
            // There is a block above
            let mut stepped_box = *bounding_box;
            stepped_box.translate(0.0, max_step_up, 0.0);
            let below = correct((movement.0, 0.0, movement.2), &stepped_box);
            if horizontal_length(below) > horizontal_length(stepped) {
                stepped = (below.0, below.1 + max_step_up, below.2);
            }
        }
        if horizontal_length(stepped) <= horizontal_length(adjusted) {
            return adjusted;
        }

        // What is left of the vertical movement
        let mut stepped_box = *bounding_box;
        stepped_box.translate(stepped.0, stepped.1, stepped.2);
        let (_, vertical, _) = correct((0.0, movement.1 - stepped.1, 0.0), &stepped_box);
        (stepped.0, stepped.1 + vertical, stepped.2)
    }

    /// Stops a movement at blocks and at the blocks a piston moves
    ///
    /// Ported from: `CollisionManager.correctMovementForCollisions`
    pub fn correct_movement_for_collisions(
        session: &GeyserSession,
        (mut x, mut y, mut z): Vec3d,
        bounding_box: &BoundingBox,
        check_world: bool,
        walk_on_lava: bool,
    ) -> Vec3d {
        // We would look at every block on the way
        let is_plausible = |movement: f64| movement.abs() <= MAX_MOVEMENT_PER_TICK;
        if !is_plausible(x) || !is_plausible(y) || !is_plausible(z) {
            return (0.0, 0.0, 0.0);
        }

        let mut moving = *bounding_box;
        let mut path = moving;
        path.extend(x, y, z);
        let mut iter = Self::collidable_blocks_iterator(session, &path);

        let mut collide = |axis: Axis, offset: &mut f64| {
            if offset.abs() <= COLLISION_TOLERANCE {
                return;
            }
            *offset = Self::compute_collision_offset(
                session, &moving, axis, *offset, &mut iter, check_world, walk_on_lava,
            );
            match axis {
                Axis::X => moving.translate(*offset, 0.0, 0.0),
                Axis::Y => moving.translate(0.0, *offset, 0.0),
                Axis::Z => moving.translate(0.0, 0.0, *offset),
            }
        };
        collide(Axis::Y, &mut y);
        if z.abs() > x.abs() {
            collide(Axis::Z, &mut z);
            collide(Axis::X, &mut x);
        } else {
            collide(Axis::X, &mut x);
            collide(Axis::Z, &mut z);
        }
        (x, y, z)
    }

    fn compute_collision_offset(
        session: &GeyserSession,
        moving: &BoundingBox,
        axis: Axis,
        mut offset: f64,
        iter: &mut BlockPositionIterator,
        check_world: bool,
        walk_on_lava: bool,
    ) -> f64 {
        iter.reset();
        while iter.has_next() {
            let (x, y, z) = (iter.x(), iter.y(), iter.z());
            iter.next();
            if check_world {
                let java_state = session.get_block_at(x, y, z);
                let collision = if walk_on_lava {
                    Self::get_collision_lava_walking(java_state, y, moving)
                } else {
                    BlockUtils::get_collision(java_state)
                };
                if let Some(collision) = collision.filter(|it| !it.is_scaffolding()) {
                    offset = collision.compute_collision_offset(
                        x as f64, y as f64, z as f64, moving, axis, offset,
                    );
                }
            }
            let pistons = session.piston_cache().read();
            offset = pistons.compute_collision_offset((x, y, z), moving, axis, offset);
            if offset.abs() < COLLISION_TOLERANCE {
                return 0.0;
            }
        }
        offset
    }

    /// Whether the player is in a source block of water
    pub fn is_player_in_water(session: &GeyserSession) -> bool {
        let state = session.player_entity().block_at_feet(session);
        is_water(state) && state.number("level") == Some(0)
    }

    pub fn is_player_touching_water(session: &GeyserSession) -> bool {
        is_water(session.player_entity().block_at_feet(session))
    }

    pub fn is_water_in_eyes(session: &GeyserSession) -> bool {
        const NUM_FLUID_LEVELS: f64 = 9.0;

        let (x, feet_y, z) = session.collision_manager().player_bounding_box().bottom_center();
        // Subtract the height of one water layer
        let y = feet_y + session.eye_height() as f64 - 1.0 / NUM_FLUID_LEVELS;
        let java_state = session.get_block_at(
            x.floor() as i32,
            y.floor() as i32,
            z.floor() as i32,
        );
        let water_height = crate::level::block::get_water_height(java_state);
        water_height != -1.0 && y < y.floor() + water_height
    }

    /// Java players know themselves whether they are in scaffolding, Bedrock needs flags for it
    pub fn update_scaffolding_flags(&self, session: &GeyserSession, update_metadata: bool) {
        let player = session.player_entity();
        let (touching, on) = (self.is_touching_scaffolding(), self.is_on_scaffolding());
        player.set_inside_scaffolding(touching);
        let base = player.base();
        base.set_flag(EntityFlag::OverDescendableBlock, on);
        base.set_flag(EntityFlag::InAscendableBlock, touching);
        base.set_flag(EntityFlag::OverScaffolding, (touching || on) && session.sneaking());
        base.set_flag(EntityFlag::InScaffolding, touching);
        if update_metadata {
            player.update_bedrock_metadata(session);
        }
    }

    /// Moves a teleport up if Bedrock's block is higher there. The player would fall through it
    /// otherwise, and the server would teleport them again and again.
    pub fn adjust_position_for_bedrock(session: &GeyserSession, position: Vec3f) -> Vec3f {
        let mut player_box = session.collision_manager().player_bounding_box();
        move_to(&mut player_box, (position.x as f64, position.y as f64, position.z as f64));

        let mut push_up = 0.0_f64;
        let mut iter = Self::collidable_blocks_iterator(session, &player_box);
        while iter.has_next() {
            let (x, y, z) = (iter.x(), iter.y(), iter.z());
            iter.next();
            let Some(collision) = BlockUtils::get_collision(session.get_block_at(x, y, z)) else {
                continue;
            };
            let higher_by = collision.push_up_for_teleport();
            if higher_by <= 0.0 {
                continue;
            }
            for block in collision.bounding_boxes() {
                let is_above = (block.middle_x() + x as f64 - player_box.middle_x()).abs() * 2.0
                    < block.size_x() + player_box.size_x()
                    && (block.middle_z() + z as f64 - player_box.middle_z()).abs() * 2.0
                        < block.size_z() + player_box.size_z();
                let (top, feet) = (y as f64 + block.max_y(), player_box.min_y());
                if is_above && feet >= top - POSITION_ADJUSTMENT_MARGIN && feet < top + higher_by {
                    push_up = push_up.max(top + higher_by - feet);
                }
            }
        }
        if push_up > 0.0 {
            Vec3f::new(position.x, (position.y as f64 + push_up) as f32, position.z)
        } else {
            position
        }
    }

    /// Builds an iterator over every block position that could collide with `bb`.
    ///
    /// Ported from: `CollisionManager.collidableBlocksIterator(BoundingBox)`
    pub fn collidable_blocks_iterator(
        session: &GeyserSession,
        bb: &BoundingBox,
    ) -> BlockPositionIterator {
        let pos_x = bb.middle_x();
        let pos_y = bb.middle_y() - (bb.size_y() / 2.0);
        let pos_z = bb.middle_z();

        // Expand volume by 1 in each direction to include moving (piston-pushed) blocks.
        let has_pistons = session.piston_cache().read().has_active_pistons();
        let piston_expand = if has_pistons { 1.0 } else { 0.0 };

        // Loop through all blocks that could collide
        let min_collision_x =
            (pos_x - ((bb.size_x() / 2.0) + COLLISION_TOLERANCE + piston_expand)).floor() as i32;
        let max_collision_x =
            (pos_x + (bb.size_x() / 2.0) + COLLISION_TOLERANCE + piston_expand).floor() as i32;

        // Y extends 0.5 blocks down because of fence hitboxes
        let min_collision_y =
            (pos_y - 0.5 - COLLISION_TOLERANCE - piston_expand / 2.0).floor() as i32;
        let max_collision_y = (pos_y + bb.size_y() + piston_expand).floor() as i32;

        let min_collision_z =
            (pos_z - ((bb.size_z() / 2.0) + COLLISION_TOLERANCE + piston_expand)).floor() as i32;
        let max_collision_z =
            (pos_z + (bb.size_z() / 2.0) + COLLISION_TOLERANCE + piston_expand).floor() as i32;

        BlockPositionIterator::from_min_max(
            min_collision_x,
            min_collision_y,
            min_collision_z,
            max_collision_x,
            max_collision_y,
            max_collision_z,
        )
    }

    /// Returns the block collision appropriate for entities that can walk on lava (Strider).
    ///
    /// Ported from: `CollisionManager.getCollisionLavaWalking(int, int, BoundingBox)`
    pub fn get_collision_lava_walking(
        block_id: i32,
        block_y: i32,
        bounding_box: &BoundingBox,
    ) -> Option<BlockCollision> {
        if crate::level::block::block_state_values::get_lava_level(block_id) == Some(0)
            && fluid_collision().is_below(block_y, bounding_box)
        {
            return Some(fluid_collision());
        }
        BlockUtils::get_collision(block_id)
    }

}

fn move_to(bounding_box: &mut BoundingBox, (x, y, z): Vec3d) {
    bounding_box.set_middle_x(x);
    bounding_box.set_middle_y(y + bounding_box.size_y() / 2.0);
    bounding_box.set_middle_z(z);
}

fn subtract(a: Vec3d, b: Vec3d) -> Vec3d {
    (a.0 - b.0, a.1 - b.1, a.2 - b.2)
}

/// Ported from: `BlockMappings.collisionIgnoredBlocks`
fn is_collision_ignored(java_state: i32) -> bool {
    BlockState::from_java_id(java_state)
        .block()
        .is_some_and(|block| matches!(block.id(), "bamboo" | "pointed_dripstone"))
}

fn is_water(state: BlockState) -> bool {
    state.block().is_some_and(|block| block.id() == "water")
}

impl Default for CollisionManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::block::java_block::JavaBlock;
    use crate::translator::protocol::bedrock::player_auth_input::tests::{place, standing_player};

    /// A box as big as a player, with its feet at the position
    fn player_at(x: f64, y: f64, z: f64) -> BoundingBox {
        BoundingBox::new(x, y + 0.9, z, 0.6, 1.8, 0.6)
    }

    /// Where someone on the ground gets who can step up as high as a player
    fn walk(session: &GeyserSession, bounding_box: BoundingBox, movement: Vec3d) -> Vec3d {
        CollisionManager::correct_movement(
            session, movement, &bounding_box, true, PLAYER_STEP_UP, true, false,
        )
    }

    fn assert_near(actual: Vec3d, expected: Vec3d) {
        let (x, y, z) = subtract(actual, expected);
        assert!(x.abs().max(y.abs()).max(z.abs()) < 1e-4, "{actual:?} is not {expected:?}");
    }

    #[tokio::test]
    async fn blocks_stop_movements() {
        let session = standing_player().await;
        assert_near(walk(&session, player_at(8.5, 64.5, 8.5), (0.0, -2.0, 0.0)), (0.0, -0.5, 0.0));

        place(&session, (10, 64, 8), "minecraft:stone");
        let start = player_at(8.5, 64.0, 8.5);
        assert_near(walk(&session, start, (3.0, 0.0, 0.25)), (1.2, 0.0, 0.25));
        assert_near(walk(&session, start, (-3.0, 0.0, 0.0)), (-3.0, 0.0, 0.0));
    }

    #[tokio::test]
    async fn a_movement_nobody_can_make_goes_nowhere() {
        let session = standing_player().await;
        let start = player_at(8.5, 80.0, 8.5);
        let fly = |movement| {
            CollisionManager::correct_movement_for_collisions(&session, movement, &start, true, false)
        };
        assert_eq!(fly((64.0, 0.0, 0.0)), (64.0, 0.0, 0.0));
        for movement in [64.5, -64.5, 3.0e8, f64::NAN, f64::INFINITY] {
            for axis in [(movement, 0.0, 0.1), (0.1, movement, 0.0), (0.0, 0.1, movement)] {
                assert_eq!(fly(axis), (0.0, 0.0, 0.0), "{axis:?}");
            }
        }
    }

    #[tokio::test]
    async fn low_blocks_are_stepped_on() {
        let session = standing_player().await;
        // 0.375 blocks high
        place(&session, (9, 64, 8), "minecraft:daylight_detector");
        let start = player_at(8.5, 64.0, 8.5);
        assert_near(walk(&session, start, (0.5, -0.08, 0.0)), (0.5, 0.375, 0.0));

        // There is no space for the head anymore
        place(&session, (9, 66, 8), "minecraft:stone");
        assert_near(walk(&session, start, (0.5, -0.08, 0.0)), (0.2, 0.0, 0.0));
    }

    #[tokio::test]
    async fn teleports_onto_a_chest_end_on_the_higher_one_of_bedrock() {
        let session = standing_player().await;
        let on_chest = Vec3f::new(8.5, 64.875, 8.5);
        let adjusted = || CollisionManager::adjust_position_for_bedrock(&session, on_chest);
        assert_eq!(adjusted(), on_chest);
        place(&session, (8, 64, 8), "minecraft:chest");
        assert!((adjusted().y - 64.95).abs() < 1e-4, "{:?}", adjusted());
        assert_eq!((adjusted().x, adjusted().z), (8.5, 8.5));
    }

    #[tokio::test]
    async fn striders_walk_on_lava_they_are_not_in() {
        let _session = standing_player().await;
        let lava = JavaBlock::by_identifier("minecraft:lava").unwrap();
        let source = lava.states().next().unwrap().java_id();
        let collision =
            |y| CollisionManager::get_collision_lava_walking(source, 64, &player_at(8.5, y, 8.5));
        assert_eq!(collision(64.5).unwrap().bounding_boxes()[0].max_y(), 0.5);
        assert!(collision(64.2).is_none());
    }
}
