//! World border cache
//!
//! Ported from: org/geysermc/geyser/session/cache/WorldBorder.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/WorldBorder.java
//!
//! Stores and manages the world border state for a session, and (since upstream commit
//! b84ab9cb4, "Proper world border collision and minor visual fixes (#6385)", part of the
//! 26.2 diamond merge) spawns/moves/despawns invisible `COLLIDABLE`-flagged armor-stand
//! placeholder entities near the player when close to the border, so the Bedrock client's own
//! physics engine collides with them naturally.
//!
//! Refactored in cb3e60fa3 to use lerp progress/duration instead of old/new diameter + speed.
//! Fixed in 264c4f1a4 to call update() when setting static size.
//! Fixed in c1fb7f789 to properly reset moving world border variables.
//!
//! ## History: server-side push-back was replaced by client-side collision (b84ab9cb4)
//!
//! Prior to b84ab9cb4, Java kept players inside the border with a two-argument
//! `isPassingIntoBorderBoundaries(Vector3f, boolean adjustPosition)` overload: when
//! `adjustPosition` was true, it teleported the player straight back inside the border after
//! detecting a crossing - a server-side, after-the-fact position correction ("push-back").
//! b84ab9cb4 **deleted that overload outright** and replaced its only call site
//! (`BedrockMovePlayer.translate()`, gating whether a movement packet gets forwarded to the
//! Java server) with an unconditional forward plus a new
//! `spawnOrMoveBorderCollision(Vector3f)` call - the player's Bedrock-side physics now collides
//! with a real (client-visible, server-untracked) entity instead of being snapped back by the
//! server. **That push-back mechanism no longer exists in current Java at all** - an earlier
//! "KNOWN GAP" note here (describing it as still-needed, from this repo's PR #45-era
//! investigation) predates b84ab9cb4 and is stale; do not port it.
//!
//! What *is* ported here, matching current Java exactly:
//! - [`WorldBorder::spawn_or_move_border_collision`] - `WorldBorder.spawnOrMoveBorderCollision()`.
//!   Called unconditionally from the Bedrock `PlayerAuthInput` dispatch path
//!   (`crate::translator::protocol::bedrock::move_player`) on every packet once the player has spawned.
//! - [`WorldBorder::clear_collision`] - `WorldBorder.clearCollision()`. Called from the
//!   respawn/dimension-change entity cleanup path
//!   (`crate::translator::protocol::java::respawn`, the live equivalent of
//!   `EntityCache.removeAllEntities()` via `DimensionUtils.switchDimension()`) to drop the
//!   placeholder entities' references before the client implicitly clears all entities on
//!   dimension change.
//! - `moveBorderCollision`/`buildCollisionEntity` -> [`WorldBorder::move_border_collision`] /
//!   [`WorldBorder::build_collision_entity`] (private helpers of the above).

use std::sync::Arc;

use parking_lot::RwLock;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};

use bedrock_protocol_rs::packet::{
    AddEntityPacket, EntityProperties, LevelEventPacket, RemoveEntityPacket,
};
use bedrock_protocol_rs::types::{entity_data_id, EntityDataValue, LevelEvent, Vector3f};
use geyserite_api::CameraData;

use crate::entity::{send_dirty_entity_data, Entity, EntityFlag, Vec3f};
use crate::level::physics::{BoundingBox, COLLISION_TOLERANCE};
use crate::session::cache::entity_cache::CachedEntity;
use crate::session::GeyserSession;

/// Default world border size (practically infinite)
const DEFAULT_WORLD_BORDER_SIZE: f64 = 5.9999968e7;

/// Range (in blocks, on each axis independently) within which a border-collision placeholder
/// entity is kept spawned near the player.
///
/// Ported from: `WorldBorder.WORLD_BORDER_COLLISION_RANGE` (upstream commit b84ab9cb4).
const WORLD_BORDER_COLLISION_RANGE: f64 = 30.0;

/// Vertical offset (in blocks, downward) applied to a collision placeholder entity's position
/// relative to the player, so the player can't clip through it while falling (the entity's
/// bounding box extends upward from its feet).
///
/// Ported from: `WorldBorder.BORDER_COLLISION_Y_DISTANCE` (upstream commit b84ab9cb4).
const BORDER_COLLISION_Y_DISTANCE: f32 = 10.0;

/// From this distance on the wall is always shown, even without warning blocks
const CLOSE_TO_BORDER: f64 = 5.0;

const WARNING_FOG: &str = "minecraft:fog_crimson_forest";

/// Bedrock identifier used for the invisible collision placeholder entities. Armor stand is
/// just a placeholder - any entity type would work here, matching Java's comment.
const COLLISION_ENTITY_IDENTIFIER: &str = "minecraft:armor_stand";

/// Java's `Math.ulp(float)`: the positive distance between `x` and the next-larger-magnitude
/// representable `f32`. Only valid for finite, non-negative `x` (which is all this module ever
/// passes it, via `.abs()`) - matches the IEEE-754 "next representable value" bit-increment
/// trick for that domain.
fn ulp_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() + 1) - x
}

/// World border cache
///
/// Stores the current world border state and computes boundaries.
///
/// Uses lerp progress tracking for smooth resize animation.
/// `size` is the current diameter, `from`/`to` are the start/end diameters
/// during a resize, and `lerp_progress`/`lerp_duration` track animation progress
/// in ticks.
///
/// Note: worldCoordinateScale was removed in upstream f90c6642e
/// 25w36a (1.21.9 / 1.21.111) changed world borders to be dimension based
/// so the coordinate scale division is no longer needed.
pub struct WorldBorder {
    /// Center X coordinate
    center_x: RwLock<f64>,
    /// Center Z coordinate
    center_z: RwLock<f64>,
    /// Progress through the current movement (in ticks)
    lerp_progress: RwLock<i64>,
    /// Duration of the current movement (in ticks)
    lerp_duration: RwLock<i64>,
    /// Current diameter in blocks
    size: RwLock<f64>,
    /// Target diameter
    to: RwLock<f64>,
    /// Starting diameter of the current resize
    from: RwLock<f64>,
    /// Warning delay in seconds before shrinking border hits player
    warning_delay: AtomicI32,
    /// Warning distance in blocks from border edge
    warning_blocks: AtomicI32,
    /// Absolute maximum size the border can reach
    absolute_max_size: AtomicI32,
    /// Whether the border is currently resizing
    resizing: AtomicBool,

    // Computed boundaries
    min_x: RwLock<f64>,
    min_z: RwLock<f64>,
    max_x: RwLock<f64>,
    max_z: RwLock<f64>,
    warning_min_x: RwLock<f64>,
    warning_min_z: RwLock<f64>,
    warning_max_x: RwLock<f64>,
    warning_max_z: RwLock<f64>,

    /// Counts the ticks until the wall is drawn again
    wall_tick: AtomicU32,
    /// Whether the player sees the red fog of the warning area
    fog_shown: AtomicBool,

    /// Invisible, `COLLIDABLE`-flagged placeholder entity simulating the border wall on the X
    /// axis (west/east), spawned near the player when close enough to that edge.
    ///
    /// Ported from: `WorldBorder.xCollisionEntity` (upstream commit b84ab9cb4). Never
    /// registered in `EntityCache`'s maps, matching Java's `Entity.spawnEntity()` /
    /// `despawnEntity()` (called directly here, not via `EntityCache.spawnEntity()`) - these
    /// placeholders are purely session-local Bedrock-side objects the Java server never knows
    /// about.
    x_collision_entity: RwLock<Option<Arc<CachedEntity>>>,
    /// Invisible, `COLLIDABLE`-flagged placeholder entity simulating the border wall on the Z
    /// axis (north/south), spawned near the player when close enough to that edge.
    ///
    /// Ported from: `WorldBorder.zCollisionEntity` (upstream commit b84ab9cb4). See
    /// [`Self::x_collision_entity`] for the registration-bypass note.
    z_collision_entity: RwLock<Option<Arc<CachedEntity>>>,
}

impl WorldBorder {
    /// Create a new world border with default values
    pub fn new() -> Self {
        let border = Self {
            center_x: RwLock::new(0.0),
            center_z: RwLock::new(0.0),
            lerp_progress: RwLock::new(0),
            lerp_duration: RwLock::new(0),
            size: RwLock::new(DEFAULT_WORLD_BORDER_SIZE),
            to: RwLock::new(DEFAULT_WORLD_BORDER_SIZE),
            from: RwLock::new(DEFAULT_WORLD_BORDER_SIZE),
            warning_delay: AtomicI32::new(15),
            warning_blocks: AtomicI32::new(5),
            absolute_max_size: AtomicI32::new(29999984),
            resizing: AtomicBool::new(false),
            min_x: RwLock::new(0.0),
            min_z: RwLock::new(0.0),
            max_x: RwLock::new(0.0),
            max_z: RwLock::new(0.0),
            warning_min_x: RwLock::new(0.0),
            warning_min_z: RwLock::new(0.0),
            warning_max_x: RwLock::new(0.0),
            warning_max_z: RwLock::new(0.0),
            wall_tick: AtomicU32::new(0),
            fog_shown: AtomicBool::new(false),
            x_collision_entity: RwLock::new(None),
            z_collision_entity: RwLock::new(None),
        };
        border.update_boundaries();
        border
    }

    /// Set the center coordinates
    pub fn set_center(&self, x: f64, z: f64) {
        *self.center_x.write() = x;
        *self.center_z.write() = z;
        self.update_boundaries();
    }

    /// Get the center coordinates
    pub fn center(&self) -> (f64, f64) {
        (*self.center_x.read(), *self.center_z.read())
    }

    /// Set the warning delay in seconds
    pub fn set_warning_delay(&self, delay: i32) {
        self.warning_delay.store(delay, Ordering::Release);
    }

    /// Get the warning delay
    pub fn warning_delay(&self) -> i32 {
        self.warning_delay.load(Ordering::Acquire)
    }

    /// Set the warning distance in blocks
    pub fn set_warning_blocks(&self, blocks: i32) {
        self.warning_blocks.store(blocks, Ordering::Release);
        self.update_boundaries();
    }

    /// Get the warning distance
    pub fn warning_blocks(&self) -> i32 {
        self.warning_blocks.load(Ordering::Acquire)
    }

    /// Set the absolute max size
    pub fn set_absolute_max_size(&self, size: i32) {
        self.absolute_max_size.store(size, Ordering::Release);
        self.update_boundaries();
    }

    /// Get the absolute max size
    pub fn absolute_max_size(&self) -> i32 {
        self.absolute_max_size.load(Ordering::Acquire)
    }

    /// Check if the border is resizing
    pub fn is_resizing(&self) -> bool {
        self.resizing.load(Ordering::Acquire)
    }

    /// Update the computed boundaries based on current state
    ///
    /// Note: coordinate scaling was removed in upstream f90c6642e
    /// 25w36a (1.21.9 / 1.21.111) changed world borders to be dimension based
    pub fn update_boundaries(&self) {
        let radius = *self.size.read() / 2.0;

        if self.is_resizing() {
            // Color tracking would go here if needed (shrinking=red, growing=green)
            // Currently we don't send border color to Bedrock
        }

        let absolute_max = self.absolute_max_size.load(Ordering::Acquire) as f64;
        let absolute_min = -absolute_max;

        // World borders are now dimension-based, no coordinate scaling needed
        let center_x = *self.center_x.read();
        let center_z = *self.center_z.read();

        // Clamp boundaries to absolute limits
        *self.min_x.write() = (center_x - radius).clamp(absolute_min, absolute_max);
        *self.min_z.write() = (center_z - radius).clamp(absolute_min, absolute_max);
        *self.max_x.write() = (center_x + radius).clamp(absolute_min, absolute_max);
        *self.max_z.write() = (center_z + radius).clamp(absolute_min, absolute_max);

        // Update warning boundaries
        let warning = self.warning_blocks.load(Ordering::Acquire) as f64;
        *self.warning_min_x.write() = *self.min_x.read() + warning;
        *self.warning_min_z.write() = *self.min_z.read() + warning;
        *self.warning_max_x.write() = *self.max_x.read() - warning;
        *self.warning_max_z.write() = *self.max_z.read() - warning;
    }

    /// Check if a position is inside the border boundaries
    pub fn is_inside_boundaries(&self, x: f32, z: f32) -> bool {
        let x = x as f64;
        let z = z as f64;
        x > *self.min_x.read()
            && x < *self.max_x.read()
            && z > *self.min_z.read()
            && z < *self.max_z.read()
    }

    /// Whether the session's player is inside the border boundaries.
    ///
    /// Ported from: `WorldBorder.isInsideBorderBoundaries()`.
    pub fn is_inside_border_boundaries(&self, session: &GeyserSession) -> bool {
        let position = session.player_entity().position();
        self.is_inside_boundaries(position.x, position.z)
    }

    /// Whether a vehicle would leave the border, whose own collision doesn't stop vehicles. It may
    /// come in again.
    ///
    /// Ported from: `WorldBorder.isPassingIntoBorderBoundaries`
    pub fn is_passing_into_boundaries(&self, player: Vec3f, position: Vec3f) -> bool {
        let (min_x, min_z, max_x, max_z) = self.boundaries();
        let (x, _, z) = position.block();
        (x == min_x as i32 && player.x > position.x)
            || (x == max_x as i32 && player.x < position.x)
            || (z == min_z as i32 && player.z > position.z)
            || (z == max_z as i32 && player.z < position.z)
    }

    /// Stops a movement at the border. A box that is already outside can move freely.
    ///
    /// Ported from: `WorldBorder.correctMovement`
    pub fn correct_movement(
        &self,
        bounding_box: &BoundingBox,
        (x, y, z): (f64, f64, f64),
    ) -> (f64, f64, f64) {
        let (min_x, min_z, max_x, max_z) = self.boundaries();
        let limit_axis = |movement: f64, box_min: f64, box_max: f64, min: f64, max: f64| {
            let room = if movement < 0.0 { box_min - min.floor() } else { max.ceil() - box_max };
            if room < 0.0 {
                None
            } else if room < COLLISION_TOLERANCE {
                Some(0.0)
            } else {
                Some(movement.clamp(-room, room))
            }
        };
        let limited_x = limit_axis(x, bounding_box.min_x(), bounding_box.max_x(), min_x, max_x);
        let limited_z = limit_axis(z, bounding_box.min_z(), bounding_box.max_z(), min_z, max_z);
        match (limited_x, limited_z) {
            (Some(x), Some(z)) => (x, y, z),
            _ => (x, y, z),
        }
    }

    /// Check if a position is within the warning boundaries
    pub fn is_within_warning(&self, x: f32, z: f32) -> bool {
        let x = x as f64;
        let z = z as f64;
        x > *self.warning_min_x.read()
            && x < *self.warning_max_x.read()
            && z > *self.warning_min_z.read()
            && z < *self.warning_max_z.read()
    }

    /// Whether the player is so close to the border that the wall is shown
    fn is_close_to_border(&self, x: f32, z: f32) -> bool {
        let (min_x, min_z, max_x, max_z) = self.boundaries();
        let (x, z) = (x as f64, z as f64);
        !(x > min_x + CLOSE_TO_BORDER
            && x < max_x - CLOSE_TO_BORDER
            && z > min_z + CLOSE_TO_BORDER
            && z < max_z - CLOSE_TO_BORDER)
    }

    /// Draws the wall and sets the mood near the border, every tick
    pub fn show(&self, session: &GeyserSession) {
        let player = session.player_entity().position();
        let warn = !self.is_within_warning(player.x, player.z);
        if warn || self.is_close_to_border(player.x, player.z) {
            self.draw_wall(session);
        }
        if self.fog_shown.swap(warn, Ordering::Relaxed) != warn {
            if warn {
                session.send_fog(&[WARNING_FOG]);
            } else {
                session.remove_fog(&[WARNING_FOG]);
            }
        }
    }

    /// Shows the border as a wall of particles around the player. Bedrock has no
    /// border of its own. Once a second is enough.
    fn draw_wall(&self, session: &GeyserSession) {
        if self.wall_tick.fetch_add(1, Ordering::Relaxed) != 20 {
            return;
        }
        self.wall_tick.store(0, Ordering::Relaxed);

        let player = session.player_entity().position();
        let (x, z) = (player.x as f64, player.z as f64);
        let (min_x, min_z, max_x, max_z) = self.boundaries();
        if x > self.warning_max_x.read().min(max_x - CLOSE_TO_BORDER) {
            self.draw_wall_x(session, (max_x + 0.5) as f32, player);
        }
        if x < self.warning_min_x.read().max(min_x + CLOSE_TO_BORDER) {
            self.draw_wall_x(session, (min_x - 0.5) as f32, player);
        }
        if z > self.warning_max_z.read().min(max_z - CLOSE_TO_BORDER) {
            self.draw_wall_z(session, (max_z + 0.5) as f32, player);
        }
        if z < self.warning_min_z.read().max(min_z + CLOSE_TO_BORDER) {
            self.draw_wall_z(session, (min_z - 0.5) as f32, player);
        }
    }

    fn draw_wall_x(&self, session: &GeyserSession, x: f32, player: Vec3f) {
        let (min, max) = (*self.min_z.read(), *self.max_z.read());
        draw_wall(player.y, player.z, min, max, |y, z| Vector3f::new(x, y, z), session);
    }

    fn draw_wall_z(&self, session: &GeyserSession, z: f32, player: Vec3f) {
        let (min, max) = (*self.min_x.read(), *self.max_x.read());
        draw_wall(player.y, player.x, min, max, |y, x| Vector3f::new(x, y, z), session);
    }

    /// Get the current boundaries (min_x, min_z, max_x, max_z)
    pub fn boundaries(&self) -> (f64, f64, f64, f64) {
        (
            *self.min_x.read(),
            *self.min_z.read(),
            *self.max_x.read(),
            *self.max_z.read(),
        )
    }

    /// Tick the world border animation
    ///
    /// Ported from: WorldBorder.tick() (cb3e60fa3, c1fb7f789)
    /// Increments lerp progress each tick and recalculates size.
    pub fn tick(&self) {
        if !self.is_resizing() {
            return;
        }

        let mut progress = self.lerp_progress.write();
        *progress += 1;
        *self.size.write() = self.calculate_size_inner(*progress);

        let duration = *self.lerp_duration.read();
        if *progress >= duration {
            drop(progress);
            let size = *self.to.read();
            self.stop_resize(size);
        } else {
            self.resizing.store(true, Ordering::Release);
        }
        self.update_boundaries();
    }

    /// Create a static (non-moving) world border
    ///
    /// Stops any active resize and sets the border to the given size.
    /// Ported from: WorldBorder.createStatic() (c1fb7f789)
    pub fn create_static(&self, size: f64) {
        self.stop_resize(size);
        *self.size.write() = size;
        self.update_boundaries();
    }

    /// Create a moving (lerping) world border
    ///
    /// Starts a resize animation from `from` to `to` over `lerp_duration` ticks.
    /// Ported from: WorldBorder.createMoving() (c1fb7f789)
    pub fn create_moving(&self, from: f64, to: f64, lerp_duration: i64) {
        *self.size.write() = from;
        *self.from.write() = from;
        *self.to.write() = to;
        *self.lerp_duration.write() = lerp_duration;
        *self.lerp_progress.write() = 0;
        self.resizing.store(true, Ordering::Release);
        self.update_boundaries();
    }

    /// Stop the current resize and reset all lerp variables
    ///
    /// Ported from: WorldBorder.stopResize() (c1fb7f789)
    fn stop_resize(&self, new_size: f64) {
        self.resizing.store(false, Ordering::Release);
        *self.lerp_progress.write() = 0;
        *self.lerp_duration.write() = 0;
        *self.from.write() = new_size;
        *self.to.write() = new_size;
    }

    /// Calculate the current size based on lerp progress
    ///
    /// Ported from: WorldBorder.calculateSize() (cb3e60fa3)
    fn calculate_size_inner(&self, progress: i64) -> f64 {
        let duration = *self.lerp_duration.read();
        if duration == 0 {
            return *self.to.read();
        }
        let d0 = (duration - progress) as f64 / duration as f64;
        let to = *self.to.read();
        if d0 < 1.0 {
            to + d0 * (*self.from.read() - to)
        } else {
            to
        }
    }

    /// Alias for update_boundaries (matches Java API)
    pub fn update(&self) {
        self.update_boundaries();
    }

    // ==================== Border collision placeholder entities ====================
    //
    // Ported from: `WorldBorder`'s collision-entity section (upstream commit b84ab9cb4,
    // "Proper world border collision and minor visual fixes (#6385)"). See the module doc
    // comment for the full picture (what replaced the old push-back approach, and what remains
    // a separate unported gap).

    /// The closest distance from `(x, z)` to any of the four border edges.
    ///
    /// Ported from: `WorldBorder.getDistanceToBorder(double, double)`.
    fn get_distance_to_border(&self, x: f64, z: f64) -> f64 {
        let from_north = z - *self.min_z.read();
        let from_south = *self.max_z.read() - z;
        let from_west = x - *self.min_x.read();
        let from_east = *self.max_x.read() - x;
        let min = from_west.min(from_east);
        let min = min.min(from_north);
        min.min(from_south)
    }

    /// Whether `(x, z)` is within the border's bounds, expanded outward by `margin` on every
    /// side.
    ///
    /// Ported from: `WorldBorder.isWithinBounds(double, double, double)`.
    fn is_within_bounds(&self, x: f64, z: f64, margin: f64) -> bool {
        x >= *self.min_x.read() - margin
            && x < *self.max_x.read() + margin
            && z >= *self.min_z.read() - margin
            && z < *self.max_z.read() + margin
    }

    /// Whether a position with the given max bounding-box dimension (`bb_max`) is inside or
    /// close to the border, but not beyond it - used to decide whether the player should be
    /// able to collide with the border. Pure/session-independent core of
    /// [`Self::is_inside_border_zone`], split out for unit testing.
    ///
    /// Ported from: `WorldBorder.isInsideBorderZone()`.
    fn is_inside_border_zone_at(&self, x: f64, z: f64, bb_max: f64) -> bool {
        self.get_distance_to_border(x, z) < bb_max * 2.0 && self.is_within_bounds(x, z, bb_max)
    }

    /// Whether the player is inside or close to the border, but not beyond it - used to
    /// determine whether the player should be able to collide with the border.
    ///
    /// Ported from: `WorldBorder.isInsideBorderZone()`.
    pub fn is_inside_border_zone(&self, session: &GeyserSession) -> bool {
        let player_base = session.player_entity().base();
        let bb_max = player_base
            .bounding_box_width()
            .max(player_base.bounding_box_height())
            .max(1.0) as f64;
        let position = player_base.position();
        self.is_inside_border_zone_at(position.x as f64, position.z as f64, bb_max)
    }

    /// Whether an X-axis collision placeholder should be spawned for a player at X coordinate
    /// `x` - true whenever the player is *not* comfortably inside both border edges by more
    /// than [`WORLD_BORDER_COLLISION_RANGE`]. Pure decision logic extracted from
    /// [`Self::spawn_or_move_border_collision`] for unit testing.
    fn can_spawn_x_collision(&self, x: f64) -> bool {
        !(x > *self.min_x.read() + WORLD_BORDER_COLLISION_RANGE
            && x < *self.max_x.read() - WORLD_BORDER_COLLISION_RANGE)
    }

    /// Z-axis counterpart of [`Self::can_spawn_x_collision`].
    fn can_spawn_z_collision(&self, z: f64) -> bool {
        !(z > *self.min_z.read() + WORLD_BORDER_COLLISION_RANGE
            && z < *self.max_z.read() - WORLD_BORDER_COLLISION_RANGE)
    }

    /// Drops this session's border-collision placeholder entity references without sending a
    /// despawn packet.
    ///
    /// Matches Java exactly: `WorldBorder.clearCollision()` only nulls the two entity
    /// references - it does *not* send `RemoveEntityPacket`s for them. That's safe because
    /// these placeholders are never registered in `EntityCache`'s maps (see
    /// [`Self::x_collision_entity`]'s doc), so the generic "remove every cached entity" loop
    /// that runs alongside this call on the Java side (`EntityCache.removeAllEntities()`, ported
    /// as `GeyserSession::remove_all_entities`) would
    /// never have found them anyway - the Bedrock client implicitly clears *all* entities on
    /// `ChangeDimensionPacket`/respawn, so the stale placeholders vanish client-side regardless.
    ///
    /// Ported from: `WorldBorder.clearCollision()`. Called from
    /// `crate::translator::protocol::java::respawn` on dimension change, matching Java's
    /// `EntityCache.removeAllEntities()` (invoked by `DimensionUtils.switchDimension()`).
    pub fn clear_collision(&self) {
        *self.x_collision_entity.write() = None;
        *self.z_collision_entity.write() = None;
    }

    /// Spawns, despawns, and moves the invisible collision placeholder entities to track the
    /// player's position near the border, so the Bedrock client's own physics collides with
    /// them when the player gets close to an edge.
    ///
    /// `player_position` is the player's *feet*-level position (matches Java's call site:
    /// `packet.getPosition().down(VanillaEntities.PLAYER_ENTITY_OFFSET)`).
    ///
    /// Ported from: `WorldBorder.spawnOrMoveBorderCollision(Vector3f)`. Called unconditionally
    /// from `crate::network::handler::NetworkHandler::handle_player_auth_input` on every
    /// `PlayerAuthInput` packet once the player has spawned, matching Java's
    /// `BedrockMovePlayer.translate()` call site.
    pub fn spawn_or_move_border_collision(&self, session: &GeyserSession, player_position: Vec3f) {
        let can_spawn_x = self.can_spawn_x_collision(player_position.x as f64);
        let can_spawn_z = self.can_spawn_z_collision(player_position.z as f64);

        {
            let mut x_slot = self.x_collision_entity.write();
            if x_slot.is_none() {
                if can_spawn_x {
                    *x_slot = Some(self.build_collision_entity(session));
                }
            } else if !can_spawn_x {
                if let Some(entity) = x_slot.take() {
                    despawn_collision_entity(session, &entity);
                }
            }
        }
        {
            let mut z_slot = self.z_collision_entity.write();
            if z_slot.is_none() {
                if can_spawn_z {
                    *z_slot = Some(self.build_collision_entity(session));
                }
            } else if !can_spawn_z {
                if let Some(entity) = z_slot.take() {
                    despawn_collision_entity(session, &entity);
                }
            }
        }

        let has_x = self.x_collision_entity.read().is_some();
        let has_z = self.z_collision_entity.read().is_some();
        if !has_x && !has_z {
            // Nothing to collide with here.
            return;
        }

        // The player can't collide with the border if they're already beyond it or if it's
        // resizing.
        let inside_border_zone = self.is_inside_border_zone(session);
        if !inside_border_zone || self.is_resizing() {
            self.remove_collision_x(session);
            self.remove_collision_z(session);
            return;
        }

        if let Some(entity) = self.x_collision_entity.read().as_ref() {
            if !entity.base().get_flag(EntityFlag::Collidable) {
                entity.base().set_flag(EntityFlag::Collidable, true);
                entity.base().set_bounding_box_height(25.0);
                entity.base().set_bounding_box_width(10.0);
                send_dirty_entity_data(session, entity.as_ref());
            }
        }
        if let Some(entity) = self.z_collision_entity.read().as_ref() {
            if !entity.base().get_flag(EntityFlag::Collidable) {
                entity.base().set_flag(EntityFlag::Collidable, true);
                entity.base().set_bounding_box_height(25.0);
                entity.base().set_bounding_box_width(10.0);
                send_dirty_entity_data(session, entity.as_ref());
            }
        }

        self.move_border_collision(session, player_position);
    }

    /// Removes the X collision placeholder's hitbox (sets it uncollidable and zeroes its
    /// width/height) when it's no longer needed, rather than leaving a stale full-size hitbox
    /// behind.
    ///
    /// Ported from: `WorldBorder.removeCollisionX()` (upstream commit 2c8380a2b, "Fix: remove
    /// world border collision hitbox when not needed").
    fn remove_collision_x(&self, session: &GeyserSession) {
        if let Some(entity) = self.x_collision_entity.read().as_ref() {
            if entity.base().get_flag(EntityFlag::Collidable) {
                entity.base().set_flag(EntityFlag::Collidable, false);
                entity.base().set_bounding_box_width(0.0);
                entity.base().set_bounding_box_height(0.0);
                send_dirty_entity_data(session, entity.as_ref());
            }
        }
    }

    /// Z-axis counterpart of [`Self::remove_collision_x`].
    ///
    /// Ported from: `WorldBorder.removeCollisionZ()`.
    fn remove_collision_z(&self, session: &GeyserSession) {
        if let Some(entity) = self.z_collision_entity.read().as_ref() {
            if entity.base().get_flag(EntityFlag::Collidable) {
                entity.base().set_flag(EntityFlag::Collidable, false);
                entity.base().set_bounding_box_width(0.0);
                entity.base().set_bounding_box_height(0.0);
                send_dirty_entity_data(session, entity.as_ref());
            }
        }
    }

    /// Moves the border collision placeholder entities to track the player's position.
    ///
    /// Ported from: `WorldBorder.moveBorderCollision(Vector3f)`.
    fn move_border_collision(&self, session: &GeyserSession, player_position: Vec3f) {
        // We need to account for ULP, also since the bounding box is centered around the
        // entity, it needs to be moved backwards by half the width to be correct. Min Y
        // collision also started at the entity feet, which is why we want to move it downwards,
        // so that the player won't clip through the collision when falling.
        let x_distance = 5.0 - ulp_f32(player_position.x.abs());
        let z_distance = 5.0 - ulp_f32(player_position.z.abs());

        let min_x = *self.min_x.read();
        let max_x = *self.max_x.read();
        let min_z = *self.min_z.read();
        let max_z = *self.max_z.read();
        let warning_min_x = *self.warning_min_x.read();
        let warning_max_x = *self.warning_max_x.read();
        let warning_min_z = *self.warning_min_z.read();
        let warning_max_z = *self.warning_max_z.read();

        if self.x_collision_entity.read().is_some() {
            let mut position: Option<Vec3f> = None;
            let px = player_position.x as f64;
            if px < warning_min_x.max(min_x + WORLD_BORDER_COLLISION_RANGE) {
                position = Some(Vec3f::new(
                    min_x.floor() as f32 - x_distance,
                    player_position.y - BORDER_COLLISION_Y_DISTANCE,
                    player_position.z,
                ));
            }
            if px > warning_max_x.min(max_x - WORLD_BORDER_COLLISION_RANGE) {
                position = Some(Vec3f::new(
                    max_x.floor() as f32 + x_distance,
                    player_position.y - BORDER_COLLISION_Y_DISTANCE,
                    player_position.z,
                ));
            }

            if let Some(position) = position {
                let mut x_slot = self.x_collision_entity.write();
                // Safety: still Some - only this method (called with the WorldBorder held by
                // the single session it belongs to) and spawn_or_move_border_collision (which
                // never runs concurrently with itself per-session) touch this field.
                let current = x_slot.as_ref().expect("checked above").clone();
                let entity_pos = current.base().position();
                let dist = distance(position, entity_pos);
                let entity = if dist > 500.0 {
                    // If the distance is far enough, then we need to respawn the entity.
                    // Matches Java exactly: the old entity is replaced without an explicit
                    // despawn - it relies on the same implicit client-side cleanup documented
                    // on `clear_collision`, not a bug we should "fix" here.
                    let fresh = self.build_collision_entity(session);
                    *x_slot = Some(fresh.clone());
                    fresh
                } else {
                    current
                };
                drop(x_slot);
                entity.teleport(session, position.to_vek(), 0.0, 0.0, false);
            } else {
                self.remove_collision_x(session);
            }
        }

        if self.z_collision_entity.read().is_some() {
            let mut position: Option<Vec3f> = None;
            let pz = player_position.z as f64;
            if pz > warning_max_z.min(max_z - WORLD_BORDER_COLLISION_RANGE) {
                position = Some(Vec3f::new(
                    player_position.x,
                    player_position.y - BORDER_COLLISION_Y_DISTANCE,
                    max_z.floor() as f32 + z_distance,
                ));
            }
            if pz < warning_min_z.max(min_z + WORLD_BORDER_COLLISION_RANGE) {
                position = Some(Vec3f::new(
                    player_position.x,
                    player_position.y - BORDER_COLLISION_Y_DISTANCE,
                    min_z.floor() as f32 - z_distance,
                ));
            }

            if let Some(position) = position {
                let mut z_slot = self.z_collision_entity.write();
                let current = z_slot.as_ref().expect("checked above").clone();
                let entity_pos = current.base().position();
                let dist = distance(position, entity_pos);
                let entity = if dist > 500.0 {
                    let fresh = self.build_collision_entity(session);
                    *z_slot = Some(fresh.clone());
                    fresh
                } else {
                    current
                };
                drop(z_slot);
                entity.teleport(session, position.to_vek(), 0.0, 0.0, false);
            } else {
                self.remove_collision_z(session);
            }
        }
    }

    /// Builds and spawns a fresh border collision placeholder entity, sending its
    /// `AddEntityPacket` directly (bypassing `EntityCache` - see [`Self::x_collision_entity`]'s
    /// doc for why).
    ///
    /// Ported from: `WorldBorder.buildCollisionEntity()`.
    fn build_collision_entity(&self, session: &GeyserSession) -> Arc<CachedEntity> {
        let geyser_id = session.entity_cache().read().next_entity_id();

        // Changes on the next move
        let player_position = session.player_entity().base().position();
        let initial_position = Vec3f::new(
            player_position.x,
            player_position.y - BORDER_COLLISION_Y_DISTANCE,
            player_position.z,
        );

        let entity = Arc::new(CachedEntity::with_position(
            geyser_id,
            COLLISION_ENTITY_IDENTIFIER,
            initial_position,
        ));
        entity.base().set_flag(EntityFlag::Collidable, true);
        entity.base().set_flag(EntityFlag::Invisible, true);
        // These values should be safe? (Java's own comment - HEIGHT/WIDTH make the placeholder
        // a large-enough wall to reliably catch the player's movement.)
        entity.base().set_bounding_box_height(25.0);
        entity.base().set_bounding_box_width(10.0);

        let mut metadata = entity.base().build_entity_data();
        metadata.entries.insert(
            entity_data_id::HITBOX,
            // An empty compound without a name, in the format for the network
            EntityDataValue::Nbt(vec![10, 0, 0]),
        );

        let packet = AddEntityPacket {
            unique_entity_id: geyser_id as i64,
            runtime_entity_id: geyser_id,
            identifier: COLLISION_ENTITY_IDENTIFIER.to_string(),
            position: (initial_position.x, initial_position.y, initial_position.z),
            motion: (0.0, 0.0, 0.0),
            rotation: (0.0, 0.0),
            head_rotation: 0.0,
            body_rotation: 0.0,
            attributes: Vec::new(),
            metadata,
            properties: EntityProperties::default(),
            entity_links: Vec::new(),
            passenger_of_block_arguments: None,
        };

        entity.base().set_valid(true);
        session.send_packet(&packet);

        entity
    }
}

/// Five blocks high and six blocks wide, but not further than the border itself
fn draw_wall(
    y: f32,
    along: f32,
    min: f64,
    max: f64,
    position: impl Fn(f32, f32) -> Vector3f,
    session: &GeyserSession,
) {
    let y = (y - 1.0) as i32;
    let along = along as i32;
    for y in y..y + 5 {
        for along in (along - 3..along + 3).filter(|at| (min..=max).contains(&(*at as f64))) {
            session.send_packet(&LevelEventPacket {
                event_type: LevelEvent::ParticleDenyBlock.id(),
                position: position(y as f32, along as f32),
                data: 0,
            });
        }
    }
}

/// Straight-line distance between two positions (`Vector3f.distance()` in Java).
fn distance(a: Vec3f, b: Vec3f) -> f32 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt()
}

/// Despawns a border collision placeholder entity, sending its `RemoveEntityPacket` directly
/// (bypassing `EntityCache` - it was never registered there either, see
/// [`WorldBorder::x_collision_entity`]'s doc).
///
/// Ported from: `Entity.despawnEntity()`, as called by `WorldBorder.spawnOrMoveBorderCollision`.
fn despawn_collision_entity(session: &GeyserSession, entity: &CachedEntity) {
    if !entity.is_valid() {
        return;
    }
    session.send_packet(&RemoveEntityPacket::new(entity.geyser_id() as i64));
    entity.base().set_valid(false);
}

impl Default for WorldBorder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod collision_tests {
    //! Unit tests for the border-collision placeholder entity mechanism (upstream b84ab9cb4).
    //!
    //! The distance-threshold/zone decisions (`can_spawn_x_collision`/`can_spawn_z_collision`,
    //! `get_distance_to_border`, `is_within_bounds`, `is_inside_border_zone_at`) are pure
    //! functions of border state, so they're tested directly here. `clear_collision` is tested
    //! by populating the entity slots with a session-independent `CachedEntity` (no
    //! `AddEntityPacket` needed to construct one) and checking they're dropped.
    //!
    //! `spawn_or_move_border_collision`/`move_border_collision`/`build_collision_entity`
    //! themselves need a real `GeyserSession` (to allocate a geyser id, read the player entity,
    //! and send packets) and aren't unit-tested here, matching this codebase's established
    //! convention (see e.g. `waypoint_cache.rs`'s test module) of unit-testing the
    //! session-independent decision logic and leaving session-dependent packet flows to
    //! integration/e2e coverage (`e2e/auto-client/converge.sh`).

    use super::*;

    #[tokio::test]
    async fn a_wall_the_player_can_touch_is_spawned() {
        use bedrock_protocol_rs::packet::VersionedPacket;
        use bedrock_protocol_rs::types::VarIntRead;

        let session = GeyserSession::for_test().await;
        let border = centered_border(24.0);
        border.spawn_or_move_border_collision(&session, Vec3f::new(10.0, 64.0, 0.0));

        let mut packet = session.sent_packets.lock().remove(0);
        assert_eq!(packet.read_unsigned_var_int().unwrap(), 13);
        let version = crate::network::DEFAULT_BEDROCK_PROTOCOL;
        let packet = AddEntityPacket::deserialize(&mut packet, version).unwrap();
        assert!(packet.metadata.has_flag(bedrock_protocol_rs::types::EntityFlag::Collidable));
        let hitbox = packet.metadata.get(entity_data_id::HITBOX);
        assert_eq!(hitbox, Some(&EntityDataValue::Nbt(vec![10, 0, 0])));
    }

    /// A 200x200 border centered at the origin: min/max = -100/100 on both axes.
    fn centered_border(size: f64) -> WorldBorder {
        let border = WorldBorder::new();
        border.set_center(0.0, 0.0);
        border.create_static(size);
        border
    }

    #[tokio::test]
    async fn near_the_border_there_is_a_wall_and_fog() {
        use bedrock_protocol_rs::packet::PlayerFogPacket;
        let session = GeyserSession::for_test().await;
        let border = session.world_border();
        border.create_static(20.0);
        let show_for_a_second = |x: f32| {
            session.player_entity().base().set_position(Vec3f::new(x, 64.0, 9.0));
            (0..21).for_each(|_| border.show(&session));
            let wall = session.take_sent::<LevelEventPacket>();
            (wall, session.take_sent::<PlayerFogPacket>())
        };

        // Five blocks high in both directions, but not further than the border
        let (wall, fog) = show_for_a_second(4.0);
        assert!(wall.iter().all(|it| it.event_type == 2008 && it.position.z == 10.5));
        assert_eq!(wall.len(), 5 * 6);
        assert_eq!(wall[0].position, Vector3f::new(1.0, 63.0, 10.5));
        assert_eq!(fog.len(), 1);
        assert_eq!(fog[0].fog_stack, [WARNING_FOG]);
        let (wall, fog) = show_for_a_second(9.0);
        assert_eq!(wall.iter().filter(|it| it.position.x == 10.5).count(), 5 * 5);
        assert!(fog.is_empty());

        border.create_static(1000.0);
        let (wall, fog) = show_for_a_second(4.0);
        assert!(wall.is_empty());
        assert!(fog[0].fog_stack.is_empty());
    }

    #[test]
    fn a_moving_border_arrives_and_stops() {
        let border = WorldBorder::new();
        border.create_moving(20.0, 16.0, 4);
        let sizes = std::array::from_fn::<_, 5, _>(|_| {
            border.tick();
            border.boundaries().2 * 2.0
        });
        assert_eq!(sizes, [19.0, 18.0, 17.0, 16.0, 16.0]);
        assert!(!border.is_resizing());
    }

    #[test]
    fn test_get_distance_to_border() {
        let border = centered_border(200.0);
        // Closest edge is east (max_x = 100), 10 blocks away.
        assert_eq!(border.get_distance_to_border(90.0, 0.0), 10.0);
        // Dead center: closest edge is 100 away on every side.
        assert_eq!(border.get_distance_to_border(0.0, 0.0), 100.0);
        // Past the border: negative distance.
        assert_eq!(border.get_distance_to_border(101.0, 0.0), -1.0);
    }

    #[test]
    fn test_is_within_bounds() {
        let border = centered_border(200.0);
        assert!(border.is_within_bounds(0.0, 0.0, 0.0));
        // Exactly on the margin-expanded edge is out (upper bound is exclusive, matches Java's `<`).
        assert!(!border.is_within_bounds(105.0, 0.0, 0.0));
        assert!(border.is_within_bounds(105.0, 0.0, 10.0));
        assert!(!border.is_within_bounds(110.0, 0.0, 10.0));
        // Lower bound is inclusive, matches Java's `>=`.
        assert!(border.is_within_bounds(-110.0, 0.0, 10.0));
        assert!(!border.is_within_bounds(-111.0, 0.0, 10.0));
    }

    #[test]
    fn test_can_spawn_x_collision_threshold() {
        let border = centered_border(200.0); // min_x=-100, max_x=100
                                              // Deep inside (well past WORLD_BORDER_COLLISION_RANGE=30 from either edge): no need.
        assert!(!border.can_spawn_x_collision(0.0));
        // Within 30 blocks of the east edge (100): needed.
        assert!(border.can_spawn_x_collision(80.0));
        // Within 30 blocks of the west edge (-100): needed.
        assert!(border.can_spawn_x_collision(-80.0));
        // Exactly at the threshold (min_x + range = -70): Java's condition is strict `>`, so
        // being exactly at the boundary still counts as "needs a collision entity".
        assert!(border.can_spawn_x_collision(-70.0));
        // Just inside the comfortable zone.
        assert!(!border.can_spawn_x_collision(-69.5));
    }

    #[test]
    fn test_can_spawn_z_collision_threshold() {
        let border = centered_border(200.0);
        assert!(!border.can_spawn_z_collision(0.0));
        assert!(border.can_spawn_z_collision(85.0));
        assert!(border.can_spawn_z_collision(-85.0));
    }

    #[test]
    fn test_is_inside_border_zone_at() {
        let border = centered_border(200.0);
        // Dead center, tiny bounding box: too far from any edge to be "in the zone".
        assert!(!border.is_inside_border_zone_at(0.0, 0.0, 1.0));
        // Close to the east edge, still inside: in the zone.
        assert!(border.is_inside_border_zone_at(99.5, 0.0, 1.0));
        // Exactly on the margin-expanded edge (max_x + margin = 101, upper bound exclusive):
        // outside `is_within_bounds`, so not in the zone even though distance-wise it'd
        // otherwise qualify.
        assert!(!border.is_inside_border_zone_at(101.0, 0.0, 1.0));
    }

    #[test]
    fn test_clear_collision_drops_both_placeholder_entities() {
        let border = WorldBorder::new();
        *border.x_collision_entity.write() =
            Some(Arc::new(CachedEntity::new(100, COLLISION_ENTITY_IDENTIFIER)));
        *border.z_collision_entity.write() =
            Some(Arc::new(CachedEntity::new(101, COLLISION_ENTITY_IDENTIFIER)));
        assert!(border.x_collision_entity.read().is_some());
        assert!(border.z_collision_entity.read().is_some());

        border.clear_collision();

        assert!(border.x_collision_entity.read().is_none());
        assert!(border.z_collision_entity.read().is_none());
    }

    #[test]
    fn test_ulp_f32_matches_ieee754_definition() {
        // ulp(1.0) is exactly 2^-23 for f32 - a format-guaranteed constant (Rust's own
        // `f32::EPSILON`), not something specific to any one implementation of `Math.ulp`.
        assert_eq!(ulp_f32(1.0), f32::EPSILON);
        // ulp(0.0) is the smallest positive subnormal (`Float.MIN_VALUE` in Java).
        assert_eq!(ulp_f32(0.0), f32::from_bits(1));
    }

    #[test]
    fn test_distance() {
        assert_eq!(distance(Vec3f::new(0.0, 0.0, 0.0), Vec3f::new(3.0, 4.0, 0.0)), 5.0);
        assert_eq!(distance(Vec3f::new(1.0, 1.0, 1.0), Vec3f::new(1.0, 1.0, 1.0)), 0.0);
    }

    fn border_of_ten() -> WorldBorder {
        let border = WorldBorder::new();
        border.create_static(10.0);
        border
    }

    #[test]
    fn a_vehicle_stops_at_the_border() {
        let border = border_of_ten();
        let vehicle = BoundingBox::new(4.0, 0.5, 0.0, 1.0, 1.0, 1.0);
        assert_eq!(border.correct_movement(&vehicle, (2.0, -1.0, 0.25)), (0.5, -1.0, 0.25));
        assert_eq!(border.correct_movement(&vehicle, (-2.0, 0.0, 0.0)), (-2.0, 0.0, 0.0));

        let outside = BoundingBox::new(8.0, 0.5, 0.0, 1.0, 1.0, 1.0);
        assert_eq!(border.correct_movement(&outside, (2.0, 0.0, 0.0)), (2.0, 0.0, 0.0));
    }

    #[test]
    fn a_vehicle_passes_the_border_only_inwards() {
        let border = border_of_ten();
        let at = |x| Vec3f::new(x, 0.0, 0.0);
        assert!(border.is_passing_into_boundaries(at(4.9), at(5.1)));
        assert!(!border.is_passing_into_boundaries(at(5.3), at(5.1)));
        assert!(!border.is_passing_into_boundaries(at(1.0), at(1.2)));
    }
}
