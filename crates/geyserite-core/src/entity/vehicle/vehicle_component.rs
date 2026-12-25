//! Shared mounted-vehicle physics and the live session controller.
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/VehicleComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/VehicleComponent.java

use bedrock_protocol_rs::packet::{MoveEntityDeltaFlag, MoveEntityDeltaPacket};

use crate::level::block::types::BlockState;
use crate::inventory::GeyserItemStack;
use crate::entity::class::living::HappyGhastEntity;
use crate::entity::class::Cx;
use crate::entity::{send_dirty_entity_data, Entity, EntityFlag, JavaEntityType, Vec3f};
use crate::level::block::{get_lava_height, get_slipperiness, get_water_height};
use crate::level::physics::{BlockPositionIterator, BoundingBox, CollisionManager};
use crate::registry::{BedrockBlockStateValue, BlockRegistries};
use crate::session::GeyserSession;
use crate::util::block_utils::BlockUtils;

use super::{
    BoatVehicleComponent, BoostableVehicleComponent, CamelVehicleComponent, ClientVehicle,
    HappyGhastVehicleComponent, HorseVehicleComponent, NautilusVehicleComponent, VehicleKind,
};

const BASE_SLIPPERINESS_CUBED: f32 = 0.6 * 0.6 * 0.6;
const MIN_VELOCITY: f32 = 0.003;

/// Effects which change vehicle motion. They are stored by the Java mob-effect
/// translators and applied before the next local physics tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VehicleEffect { Levitation, SlowFalling, Weaving, JumpBoost }

/// Java attributes consumed by `VehicleComponent` and its specializations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VehicleAttribute {
    MovementSpeed,
    FlyingSpeed,
    JumpStrength,
    StepHeight,
    Gravity,
    Scale,
    WaterMovementEfficiency,
    MovementEfficiency,
    /// How far away the camera of the rider is
    CameraDistance,
}

/// Something the server changes about a vehicle
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VehicleTrait {
    Attribute(VehicleAttribute, f64),
    /// With the amplifier, or without if it ended
    Effect(VehicleEffect, Option<i32>),
    /// When a camel last sat down or stood up in the time of the world. Negative if it sits.
    LastPoseTick(i64),
}

impl VehicleTrait {
    pub fn is_same_kind(self, other: Self) -> bool {
        match (self, other) {
            (Self::Attribute(a, _), Self::Attribute(b, _)) => a == b,
            (Self::Effect(a, _), Self::Effect(b, _)) => a == b,
            (Self::LastPoseTick(_), Self::LastPoseTick(_)) => true,
            _ => false,
        }
    }
}

/// State shared by all Java `VehicleComponent<T>` specializations.
#[derive(Debug, Clone)]
pub struct VehicleComponent {
    pub bounding_box: BoundingBox,
    pub in_water: bool,
    pub step_height: f32,
    pub move_speed: f32,
    pub gravity: f64,
    pub water_movement_efficiency: f64,
    pub movement_efficiency: f64,
    pub scale: f64,
    pub effect_levitation: i32,
    pub effect_slow_falling: bool,
    pub effect_weaving: bool,
}

impl VehicleComponent {
    pub fn new(position: Vec3f, width: f32, height: f32, step_height: f32) -> Self {
        Self {
            bounding_box: BoundingBox::new(
                position.x as f64,
                position.y as f64 + height as f64 / 2.0,
                position.z as f64,
                width as f64,
                height as f64,
                width as f64,
            ),
            in_water: false,
            step_height,
            move_speed: 0.7,
            gravity: 0.08,
            water_movement_efficiency: 0.0,
            movement_efficiency: 0.0,
            scale: 1.0,
            effect_levitation: 0,
            effect_slow_falling: false,
            effect_weaving: false,
        }
    }

    pub fn move_absolute(&mut self, position: Vec3f) {
        self.bounding_box.set_middle_x(position.x as f64);
        self.bounding_box.set_middle_y(position.y as f64 + self.bounding_box.size_y() / 2.0);
        self.bounding_box.set_middle_z(position.z as f64);
    }

    pub fn set_effect(&mut self, effect: VehicleEffect, amplifier: i32) {
        match effect {
            VehicleEffect::Levitation => self.effect_levitation = amplifier + 1,
            VehicleEffect::SlowFalling => self.effect_slow_falling = true,
            VehicleEffect::Weaving => self.effect_weaving = true,
            VehicleEffect::JumpBoost => {}
        }
    }

    pub fn remove_effect(&mut self, effect: VehicleEffect) {
        match effect {
            VehicleEffect::Levitation => self.effect_levitation = 0,
            VehicleEffect::SlowFalling => self.effect_slow_falling = false,
            VehicleEffect::Weaving => self.effect_weaving = false,
            VehicleEffect::JumpBoost => {}
        }
    }

    pub fn normalize(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
        let length = (x * x + y * y + z * z).sqrt();
        if length < 1.0e-5 { (0.0, 0.0, 0.0) } else { (x / length, y / length, z / length) }
    }

    pub fn input_vector(input: (f32, f32, f32), speed: f32, yaw: f32) -> Vec3f {
        let length_squared = input.0 * input.0 + input.1 * input.1 + input.2 * input.2;
        if length_squared < 1.0e-7 { return Vec3f::zero(); }
        let scale = if length_squared > 1.0 { length_squared.sqrt() } else { 1.0 };
        let (x, y, z) = (input.0 / scale * speed, input.1 / scale * speed, input.2 / scale * speed);
        let radians = yaw.to_radians();
        let (sin, cos) = radians.sin_cos();
        Vec3f::new(x * cos - z * sin, y, z * cos + x * sin)
    }

    fn gravity(&self, has_gravity: bool, motion_y: f32) -> f64 {
        if !has_gravity { 0.0 } else if motion_y <= 0.0 && self.effect_slow_falling { self.gravity.min(0.01) } else { self.gravity }
    }

    /// Java `updateFluidMovement` / `getFluidHeightAndApplyMovement`, using
    /// the entire shrunken vehicle AABB rather than a single centre block.
    /// The returned heights preserve Java's water-over-lava priority.
    fn update_fluid_movement<F>(&self, motion: &mut Vec3f, mut block_at: F) -> (f64, f64)
    where
        F: FnMut(i32, i32, i32) -> i32,
    {
        let mut box_ = self.bounding_box;
        box_.expand(-0.001);
        let min_y = box_.min_y();
        let min_x = box_.min_x().floor() as i32;
        let max_x = box_.max_x().floor() as i32;
        let min_block_y = box_.min_y().floor() as i32;
        let max_block_y = box_.max_y().floor() as i32;
        let min_z = box_.min_z().floor() as i32;
        let max_z = box_.max_z().floor() as i32;

        let apply = |water: bool, speed: f64, motion: &mut Vec3f, block_at: &mut F| {
            let mut total = (0.0, 0.0, 0.0);
            let mut highest = 0.0_f64;
            let mut blocks = 0_u32;
            for x in min_x..=max_x { for y in min_block_y..=max_block_y { for z in min_z..=max_z {
                let state = block_at(x, y, z);
                let height = if water { get_water_height(state) } else { get_lava_height(state) };
                if height < 0.0 { continue; }
                let submerged = y as f64 + height - min_y;
                if submerged < 0.0 { continue; }
                let logical = height.min(8.0 / 9.0);
                let mut velocity = (0.0, 0.0, 0.0);
                let mut flow_blocked = height != 1.0;
                for (dx, dz) in [(0, -1), (0, 1), (-1, 0), (1, 0)] {
                    let adjacent = block_at(x + dx, y, z + dz);
                    let adjacent_height = if water { get_water_height(adjacent) } else { get_lava_height(adjacent) };
                    let mut diff = 0.0;
                    if adjacent_height >= 0.0 {
                        diff = logical - adjacent_height.min(8.0 / 9.0);
                    } else if BlockUtils::get_collision(adjacent).is_none() {
                        let below = block_at(x + dx, y - 1, z + dz);
                        let below_height = if water { get_water_height(below) } else { get_lava_height(below) };
                        if below_height >= 0.0 { diff = logical - (below_height.min(8.0 / 9.0) - 8.0 / 9.0); }
                    } else if !flow_blocked {
                        // Java does not let ice stop a falling-fluid current. Every
                        // other collidable face is represented by a solid collision in
                        // the decoded collision registry.
                        flow_blocked = Self::is_flow_blocked(water, adjacent);
                    }
                    velocity.0 += dx as f64 * diff;
                    velocity.2 += dz as f64 * diff;
                }
                if height == 1.0 && !flow_blocked {
                    for (dx, dz) in [(0, -1), (0, 1), (-1, 0), (1, 0)] {
                        let adjacent = block_at(x + dx, y + 1, z + dz);
                        if Self::is_flow_blocked(water, adjacent) {
                            flow_blocked = true;
                            break;
                        }
                    }
                }
                if height == 1.0 && flow_blocked {
                    let (vx, _, vz) = VehicleComponent::normalize(velocity.0, velocity.1, velocity.2);
                    velocity = (vx, -6.0, vz);
                }
                velocity = VehicleComponent::normalize(velocity.0, velocity.1, velocity.2);
                highest = highest.max(submerged);
                if highest < 0.4 { velocity.0 *= highest; velocity.1 *= highest; velocity.2 *= highest; }
                total.0 += velocity.0; total.1 += velocity.1; total.2 += velocity.2;
                blocks += 1;
            }}}
            if blocks != 0 && total != (0.0, 0.0, 0.0) {
                let (nx, ny, nz) = VehicleComponent::normalize(total.0 / blocks as f64, total.1 / blocks as f64, total.2 / blocks as f64);
                let mut impulse = (nx * speed, ny * speed, nz * speed);
                if (impulse.0 * impulse.0 + impulse.1 * impulse.1 + impulse.2 * impulse.2).sqrt() < 0.0045
                    && motion.x.abs() < MIN_VELOCITY && motion.z.abs() < MIN_VELOCITY {
                    let normalized = VehicleComponent::normalize(impulse.0, impulse.1, impulse.2);
                    impulse = (normalized.0 * 0.0045, normalized.1 * 0.0045, normalized.2 * 0.0045);
                }
                motion.x += impulse.0 as f32; motion.y += impulse.1 as f32; motion.z += impulse.2 as f32;
            }
            highest
        };
        let water = apply(true, 0.014, motion, &mut block_at);
        let lava = apply(false, 0.007 / 3.0, motion, &mut block_at);
        (water, lava)
    }

    /// Java `isFlowBlocked`: ice and the same fluid deliberately do not block
    /// a falling current; all other collidable mapped states do.
    fn is_flow_blocked(water: bool, state: i32) -> bool {
        let Some(identifier) = BlockState::from_java_id(state).identifier() else {
            return false;
        };
        if identifier == "minecraft:ice" {
            return false;
        }
        let same_fluid = if water {
            get_water_height(state) >= 0.0
        } else {
            get_lava_height(state) >= 0.0
        };
        !same_fluid && BlockUtils::get_collision(state).is_some()
    }

    /// Java `checkForFluid`, used by the Happy Ghast's flying override. Unlike
    /// `updateFluidMovement`, this deliberately does not push the vehicle.
    fn check_for_fluid<F>(&self, mut block_at: F) -> (bool, bool)
    where
        F: FnMut(i32, i32, i32) -> i32,
    {
        let mut box_ = self.bounding_box;
        box_.expand(-0.001);
        let mut lava = false;
        for x in box_.min_x().floor() as i32..=box_.max_x().floor() as i32 {
            for y in box_.min_y().floor() as i32..=box_.max_y().floor() as i32 {
                for z in box_.min_z().floor() as i32..=box_.max_z().floor() as i32 {
                    let state = block_at(x, y, z);
                    if get_water_height(state) >= 0.0 {
                        return (true, lava);
                    }
                    lava |= get_lava_height(state) >= 0.0;
                }
            }
        }
        (false, lava)
    }
}

/// The blocks around the vehicle, which are needed many times in a tick
///
/// Ported from: `VehicleComponent.VehicleContext`
#[derive(Debug, Clone, Default)]
struct VehicleContext {
    loaded: Option<LoadedBlocks>,
}

#[derive(Debug, Clone)]
struct LoadedBlocks {
    center: (f64, f64, f64),
    positions: BlockPositionIterator,
    states: Vec<i32>,
}

impl VehicleContext {
    /// Has to be called at the start of a tick, and again when the vehicle has moved
    fn load_surrounding_blocks(&mut self, session: &GeyserSession, bounding_box: &BoundingBox) {
        let center = bounding_box.bottom_center();
        if let Some(loaded) = &self.loaded {
            let (x, y, z) = loaded.center;
            let distance_squared =
                (x - center.0).powi(2) + (y - center.1).powi(2) + (z - center.2).powi(2);
            if distance_squared <= 1.0 {
                return;
            }
        }
        let mut around = *bounding_box;
        around.expand(2.0001);
        let mut positions = BlockPositionIterator::from_min_max(
            around.min_x().floor() as i32,
            around.min_y().floor() as i32,
            around.min_z().floor() as i32,
            around.max_x().floor() as i32,
            around.max_y().floor() as i32,
            around.max_z().floor() as i32,
        );
        let states = session.get_blocks_at(&mut positions);
        self.loaded = Some(LoadedBlocks { center, positions, states });
    }

    fn block_id(&self, session: &GeyserSession, x: i32, y: i32, z: i32) -> i32 {
        let loaded = self.loaded.as_ref().and_then(|loaded| {
            let index = usize::try_from(loaded.positions.get_index(x, y, z)).ok()?;
            loaded.states.get(index).copied()
        });
        loaded.unwrap_or_else(|| {
            tracing::debug!("[client-vehicle] Block cache miss");
            session.get_block_at(x, y, z)
        })
    }

    fn is_colliding(&self, session: &GeyserSession, bounding_box: &BoundingBox) -> bool {
        let mut iter = CollisionManager::collidable_blocks_iterator(session, bounding_box);
        while iter.has_next() {
            let (x, y, z) = (iter.x(), iter.y(), iter.z());
            iter.next();
            if BlockUtils::get_collision(self.block_id(session, x, y, z))
                .is_some_and(|collision| collision.check_intersection_i(x, y, z, bounding_box))
            {
                return true;
            }
        }
        false
    }
}

/// The state formerly stored by concrete Java `BoatEntity`, `PigEntity`,
/// `AbstractHorseEntity`, `CamelEntity`, `AbstractNautilusEntity`, and
/// `HappyGhastEntity` classes. Exactly one instance exists while the session
/// player rides a supported vehicle.
#[derive(Debug, Clone)]
pub struct VehicleController {
    kind: VehicleKind,
    vehicle_geyser_id: u64,
    component: VehicleComponent,
    context: VehicleContext,
    pub(crate) input: (f32, f32),
    jump_strength: f32,
    /// How much of its speed it keeps in water
    water_drag: f32,
    boat: BoatVehicleComponent,
    boostable: BoostableVehicleComponent,
    camel: CamelVehicleComponent,
    horse: HorseVehicleComponent,
    nautilus: NautilusVehicleComponent,
    happy_ghast: HappyGhastVehicleComponent,
}

impl VehicleController {
    pub fn new(kind: VehicleKind, vehicle_geyser_id: u64, position: Vec3f, width: f32, height: f32) -> Self {
        let step_height = match kind { VehicleKind::Horse | VehicleKind::Camel => 1.5, _ => 0.0 };
        let mut component = VehicleComponent::new(position, width, height, step_height);
        if kind == VehicleKind::Boat { component.gravity = 0.04; }
        match kind {
            VehicleKind::HappyGhast => component.move_speed = 0.05,
            VehicleKind::Nautilus => component.move_speed = 1.0,
            _ => {}
        }
        Self {
            kind, vehicle_geyser_id, component, context: VehicleContext::default(), input: (0.0, 0.0), jump_strength: 0.0, water_drag: 0.8,
            boat: BoatVehicleComponent::default(),
            boostable: BoostableVehicleComponent::default(), camel: CamelVehicleComponent::default(),
            horse: HorseVehicleComponent::default(), nautilus: NautilusVehicleComponent::default(),
            happy_ghast: HappyGhastVehicleComponent::default(),
        }
    }

    pub fn for_entity(kind: VehicleKind, vehicle: &dyn Entity) -> Self {
        let base = vehicle.base();
        let (width, height) = (base.bounding_box_width(), base.bounding_box_height());
        let mut controller = Self::new(kind, vehicle.geyser_id(), base.position(), width, height);
        match vehicle.java_entity_type() {
            JavaEntityType::ZombieNautilus => controller.component.move_speed = 1.1,
            JavaEntityType::SkeletonHorse => controller.water_drag = 0.96,
            _ => {}
        }
        for change in base.vehicle_traits() {
            controller.apply(change);
        }
        controller
    }

    pub fn apply(&mut self, change: VehicleTrait) {
        match change {
            VehicleTrait::Attribute(attribute, value) => self.set_attribute(attribute, value),
            VehicleTrait::Effect(effect, Some(amplifier)) => self.set_effect(effect, amplifier),
            VehicleTrait::Effect(effect, None) => self.remove_effect(effect),
            VehicleTrait::LastPoseTick(tick) => self.camel.last_pose_tick = tick,
        }
    }

    pub fn kind(&self) -> VehicleKind { self.kind }
    pub fn vehicle_geyser_id(&self) -> u64 { self.vehicle_geyser_id }
    pub fn component(&self) -> &VehicleComponent { &self.component }
    pub fn component_mut(&mut self) -> &mut VehicleComponent { &mut self.component }
    pub fn set_input(&mut self, (x, y): (f32, f32)) {
        self.input = (x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0));
    }

    /// The player let go of the jump key, which was charged from 0 to 100
    pub fn jump(&mut self, strength: i32) {
        self.jump_strength = strength.clamp(0, 100) as f32;
        self.horse.allow_stand_sliding = true;
    }

    pub fn start_boost(&mut self, length: i32) { self.boostable.start_boost(length); }

    /// The server told that a dash started
    pub fn start_dash(&mut self, ticks: u64) {
        match self.kind {
            VehicleKind::Camel => self.camel.start_dash_cooldown(ticks),
            VehicleKind::Nautilus => self.nautilus.set_dash_cooldown(NautilusVehicleComponent::DASH_COOLDOWN),
            _ => {}
        }
    }

    /// How far away the camera of the rider is, if it isn't as far as usual
    pub fn camera_distance(&self) -> Option<f32> {
        (self.kind == VehicleKind::HappyGhast).then_some(self.happy_ghast.camera_distance)
    }

    pub fn set_attribute(&mut self, attribute: VehicleAttribute, value: f64) {
        match attribute {
            VehicleAttribute::MovementSpeed => self.component.move_speed = value as f32,
            VehicleAttribute::FlyingSpeed => self.happy_ghast.flying_speed = value as f32,
            VehicleAttribute::JumpStrength => match self.kind {
                VehicleKind::Horse => self.horse.horse_jump_strength = value as f32,
                VehicleKind::Camel => self.camel.horse_jump_strength = value as f32,
                _ => {}
            },
            VehicleAttribute::StepHeight => self.component.step_height = (value as f32).clamp(1.0, 10.0),
            VehicleAttribute::Gravity => self.component.gravity = value.clamp(-1.0, 1.0),
            VehicleAttribute::Scale => self.component.scale = value,
            VehicleAttribute::WaterMovementEfficiency => self.component.water_movement_efficiency = value,
            VehicleAttribute::MovementEfficiency => self.component.movement_efficiency = value,
            VehicleAttribute::CameraDistance => self.happy_ghast.camera_distance = value as f32,
        }
    }

    pub fn set_effect(&mut self, effect: VehicleEffect, amplifier: i32) {
        match (self.kind, effect) {
            (VehicleKind::Horse, VehicleEffect::JumpBoost) => self.horse.effect_jump_boost = amplifier + 1,
            (VehicleKind::Camel, VehicleEffect::JumpBoost) => self.camel.effect_jump_boost = amplifier + 1,
            _ => self.component.set_effect(effect, amplifier),
        }
    }

    pub fn remove_effect(&mut self, effect: VehicleEffect) {
        match (self.kind, effect) {
            (VehicleKind::Horse, VehicleEffect::JumpBoost) => self.horse.effect_jump_boost = 0,
            (VehicleKind::Camel, VehicleEffect::JumpBoost) => self.camel.effect_jump_boost = 0,
            _ => self.component.remove_effect(effect),
        }
    }

    /// Mirrors `VehicleComponent.tickVehicle()` using the live generic entity.
    /// Entity state is read at the beginning of the tick and written only after
    /// collision correction, so Java server corrections can safely replace it.
    pub fn tick(&mut self, session: &GeyserSession) {
        let Some(entity) = session.entity_cache().read().get_entity_by_geyser_id(self.vehicle_geyser_id) else { return; };
        let base = entity.base();
        self.update_dash(session, base);
        send_dirty_entity_data(session, entity.as_ref());
        if !should_simulate(session, entity.as_ref()) {
            return;
        }
        let position = base.position();
        self.component.move_absolute(position);
        let mut motion = base.motion();
        let mut yaw = base.yaw();
        let mut pitch = base.pitch();
        // The blocks may have changed since the last tick
        self.context = VehicleContext::default();
        self.context.load_surrounding_blocks(session, &self.component.bounding_box);

        if self.kind == VehicleKind::Boat {
            self.tick_boat(session, base, &mut motion, &mut yaw, &mut pitch);
        } else {
            self.tick_living(session, base, &mut motion, &mut yaw, &mut pitch);
        }
    }

    /// Bedrock shows the dash meter and its cooldown because of flags, Java players don't see them
    fn update_dash(&mut self, session: &GeyserSession, base: &crate::entity::EntityBase) {
        match self.kind {
            VehicleKind::Horse if !base.get_flag(EntityFlag::Standing) => {
                self.horse.allow_stand_sliding = false;
            }
            VehicleKind::Camel => {
                if self.camel.dash_tick != 0 {
                    let has_cooldown = session.ticks() <= self.camel.dash_tick;
                    base.set_flag(EntityFlag::HasDashCooldown, has_cooldown);
                    if !has_cooldown {
                        self.camel.dash_tick = 0;
                    }
                }
                let can_dash = base.get_flag(EntityFlag::Saddled)
                    && !self.camel.is_stationary(session.world_cache().game_ticks());
                base.set_flag(EntityFlag::CanDash, can_dash);
            }
            VehicleKind::Nautilus => {
                base.set_flag(EntityFlag::HasDashCooldown, self.nautilus.dash_cooldown > 0);
            }
            _ => {}
        }
    }

    fn tick_boat(&mut self, session: &GeyserSession, base: &crate::entity::EntityBase, motion: &mut Vec3f, yaw: &mut f32, pitch: &mut f32) {
        self.boat.update_status(&self.component.bounding_box, |x, y, z| {
            self.context.block_id(session, x, y, z)
        });
        let transitioned_into_water = self.boat.enter_water_from_air(
            &mut self.component.bounding_box,
            motion,
            |x, y, z| self.context.block_id(session, x, y, z),
            |target_box| self.context.is_colliding(session, target_box),
        );
        // Java's transition branch sets the hull position and vertical velocity
        // directly; it does not also apply the usual float drag/gravity switch.
        if !transitioned_into_water {
            *motion = self.boat.float_boat(&self.component.bounding_box, *motion);
        }
        let (new_yaw, mx, mz, steering_left, steering_right) = self.boat.control(*yaw, self.input);
        *yaw = new_yaw;
        *motion = motion.add(Vec3f::new(mx, 0.0, mz));
        session.set_steering_left(steering_left);
        session.set_steering_right(steering_right);
        self.move_with_collision(session, base, motion, *yaw, *pitch, true);
    }

    fn tick_living(&mut self, session: &GeyserSession, base: &crate::entity::EntityBase, motion: &mut Vec3f, yaw: &mut f32, pitch: &mut f32) {
        let player = session.player_entity();
        let ridden_yaw = player.base().yaw();
        let ridden_pitch = player.base().pitch() * 0.5;
        match self.kind {
            VehicleKind::HappyGhast => *yaw = HappyGhastVehicleComponent::yaw_after_input(*yaw, ridden_yaw),
            VehicleKind::Nautilus => *yaw += super::happy_ghast_vehicle_component::wrap_degrees(ridden_yaw - *yaw) * 0.5,
            VehicleKind::Camel if self.camel.is_stationary(session.world_cache().game_ticks()) => {},
            _ => { *yaw = ridden_yaw; *pitch = ridden_pitch; }
        }

        let (x, y) = (self.input.0 * 0.98, self.input.1 * 0.98);
        let ridden_input = match self.kind {
            VehicleKind::Horse | VehicleKind::Camel => {
                (x * 0.5, 0.0, y * if y < 0.0 { 0.25 } else { 1.0 })
            }
            VehicleKind::Pig | VehicleKind::Strider => (0.0, 0.0, 1.0),
            VehicleKind::Nautilus => flying_input((x, y), player.base().pitch()),
            VehicleKind::HappyGhast => {
                let (x, mut up, z) = flying_input((x, y), player.base().pitch());
                if session.input_cache().was_jumping() {
                    up += 0.5;
                }
                let speed = 3.9 * self.happy_ghast.flying_speed;
                (x * speed, up * speed, z * speed)
            }
            VehicleKind::Boat => unreachable!(),
        };
        let mut speed = self.vehicle_speed(session, base);
        if matches!(self.kind, VehicleKind::Pig | VehicleKind::Strider) { self.boostable.tick_boost(); }
        if self.kind == VehicleKind::HappyGhast { speed = self.happy_ghast.flying_speed * 5.0 / 3.0; }
        let mut input_velocity = VehicleComponent::input_vector(ridden_input, speed, *yaw);
        let stands_still = self.kind == VehicleKind::Horse
            && base.is_on_ground()
            && self.jump_strength == 0.0
            && base.get_flag(EntityFlag::Standing)
            && !self.horse.allow_stand_sliding;
        let ridden_input = if stands_still { (0.0, 0.0, 0.0) } else { ridden_input };
        let ordinary_input = input_velocity;

        if self.kind == VehicleKind::Horse && self.jump_strength > 0.0 && base.is_on_ground() {
            input_velocity.y = self.horse.jump_velocity(1.0);
            if ridden_input.2 > 0.0 {
                let radians = yaw.to_radians();
                input_velocity.x += -0.4 * radians.sin() * HorseVehicleComponent::jump_scale(self.jump_strength);
                input_velocity.z += 0.4 * radians.cos() * HorseVehicleComponent::jump_scale(self.jump_strength);
            }
        }
        if self.kind == VehicleKind::Camel && !self.camel.is_stationary(session.world_cache().game_ticks()) && self.jump_strength > 0.0 && base.is_on_ground() {
            let strength = CamelVehicleComponent::jump_scale(self.jump_strength);
            let radians = (-player.base().yaw()).to_radians();
            input_velocity.x += radians.sin() * 22.2222 * strength * self.component.move_speed;
            input_velocity.z += radians.cos() * 22.2222 * strength * self.component.move_speed;
            input_velocity.y += 1.4285 * strength * (self.camel.horse_jump_strength + self.camel.effect_jump_boost as f32 * 0.1);
        }
        if self.kind == VehicleKind::Nautilus && self.jump_strength > 0.0 {
            let (sin_pitch, cos_pitch) = player.base().pitch().to_radians().sin_cos();
            let yaw_radians = player.base().yaw().to_radians();
            let multiplier = self.velocity_multiplier(session, base.is_on_ground());
            let efficiency = multiplier + self.component.movement_efficiency as f32 * (1.0 - multiplier);
            let strength = NautilusVehicleComponent::jump_scale(self.jump_strength)
                * if self.component.in_water { 1.2 } else { 0.5 }
                * self.component.move_speed
                * efficiency;
            input_velocity.x += -yaw_radians.sin() * cos_pitch * strength;
            input_velocity.y += -sin_pitch * strength;
            input_velocity.z += yaw_radians.cos() * cos_pitch * strength;
            self.nautilus.set_dash_cooldown(NautilusVehicleComponent::DASH_COOLDOWN);
        }
        let ignores_input = stands_still
            || (self.kind == VehicleKind::Camel && self.camel.is_stationary(session.world_cache().game_ticks()));
        if !ignores_input {
            self.jump_strength = 0.0;
        }

        if self.kind == VehicleKind::HappyGhast {
            let fluid = self.component.check_for_fluid(|x, y, z| {
                self.context.block_id(session, x, y, z)
            });
            self.travel(session, base, motion, *yaw, *pitch, input_velocity);
            let drag = if fluid.0 { 0.8 } else if fluid.1 { 0.5 } else { 0.91 };
            *motion = Vec3f::new(motion.x * drag, motion.y * drag, motion.z * drag);
            base.set_motion(*motion);
            return;
        }
        // Currents don't move a nautilus
        let mut current = *motion;
        let fluid = self.component.update_fluid_movement(&mut current, |x, y, z| {
            self.context.block_id(session, x, y, z)
        });
        if self.kind != VehicleKind::Nautilus {
            *motion = current;
        }
        self.component.in_water = fluid.0 > 0.0;
        let jump_input = input_velocity.sub(ordinary_input);
        // Java applies the Strider lava buoyancy before choosing water/lava/land
        // travel. Water wins if both fluid volumes overlap the AABB.
        if self.kind == VehicleKind::Strider && fluid.1 > 0.0 {
            let center = self.component.bounding_box.bottom_center();
            let above = self.block_at(session, (center.0, center.1 + 1.0, center.2));
            // `FLUID_COLLISION.isBelow(y, box)` is a half-high cube. Inline
            // its exact vertical condition here to avoid treating a Strider
            // standing on the lava surface as submerged.
            let fluid_surface_overlaps_hull = center.1.floor() + 0.5 > self.component.bounding_box.min_y();
            if fluid_surface_overlaps_hull || get_lava_height(above) >= 0.0 {
                *motion = Vec3f::new(motion.x * 0.5, motion.y * 0.5 + 0.05, motion.z * 0.5);
            } else {
                base.set_on_ground(true);
            }
        }
        if fluid.0 > 0.0 && self.kind == VehicleKind::Nautilus {
            let speed = self.vehicle_speed(session, base);
            let input = VehicleComponent::input_vector(ridden_input, speed, *yaw).add(jump_input);
            self.travel(session, base, motion, *yaw, *pitch, input);
            *motion = Vec3f::new(motion.x * 0.9, motion.y * 0.9, motion.z * 0.9);
        } else if fluid.0 > 0.0 {
            let falling = motion.y <= 0.0;
            let original_y = self.component.bounding_box.bottom_center().1;
            let swim_input = VehicleComponent::input_vector(ridden_input, 0.02, *yaw).add(jump_input);
            let horizontal = self.travel(session, base, motion, *yaw, *pitch, swim_input);
            if horizontal && self.is_climbing(session) {
                motion.y = 0.2;
            }
            let drag = if base.get_flag(EntityFlag::Sprinting) { 0.9 } else { self.water_drag };
            *motion = Vec3f::new(motion.x * drag, motion.y * 0.8, motion.z * drag);
            self.apply_fluid_gravity(base, motion, falling);
            if horizontal && self.should_apply_fluid_jump_boost(session, *motion, original_y) {
                motion.y = 0.3;
            }
            if self.eye_height(base).is_some_and(|height| fluid.0 > if height < 0.4 { 0.0 } else { 0.4 }) {
                motion.y += 0.04;
            }
        } else if fluid.1 > 0.0 && !(self.kind == VehicleKind::Strider && self.center_is_lava(session)) {
            let falling = motion.y <= 0.0;
            let original_y = self.component.bounding_box.bottom_center().1;
            let swim_input = VehicleComponent::input_vector(ridden_input, 0.02, *yaw).add(jump_input);
            let horizontal = self.travel(session, base, motion, *yaw, *pitch, swim_input);
            if fluid.1 <= if self.component.bounding_box.size_y() * 0.85 < 0.4 { 0.0 } else { 0.4 } {
                *motion = Vec3f::new(motion.x * 0.5, motion.y * 0.8, motion.z * 0.5);
                self.apply_fluid_gravity(base, motion, falling);
            } else {
                *motion = Vec3f::new(motion.x * 0.5, motion.y * 0.5, motion.z * 0.5);
            }
            motion.y -= self.component.gravity(base.get_flag(EntityFlag::HasGravity), motion.y) as f32 / 4.0;
            if horizontal && self.should_apply_fluid_jump_boost(session, *motion, original_y) {
                motion.y = 0.3;
            }
        } else {
            let velocity_block = self.velocity_block(session, base.is_on_ground());
            let slipperiness = get_slipperiness(velocity_block);
            let speed = if base.is_on_ground() && slipperiness > 0.0 {
                self.vehicle_speed(session, base) * BASE_SLIPPERINESS_CUBED / slipperiness.powi(3)
            } else {
                self.vehicle_speed(session, base) * 0.1
            };
            let input = VehicleComponent::input_vector(ridden_input, speed, *yaw).add(jump_input);
            let horizontal = self.travel(session, base, motion, *yaw, *pitch, input);
            if self.is_climbing(session) {
                motion.x = motion.x.clamp(-0.15, 0.15);
                motion.z = motion.z.clamp(-0.15, 0.15);
                motion.y = if horizontal { 0.2 } else { motion.y.max(-0.15) };
            }
            if self.component.effect_levitation > 0 {
                motion.y += (0.05 * self.component.effect_levitation as f32 - motion.y) * 0.2;
            } else {
                motion.y -= self.component.gravity(base.get_flag(EntityFlag::HasGravity), motion.y) as f32;
            }
            let drag = if base.is_on_ground() { 0.91 * slipperiness } else { 0.91 };
            *motion = Vec3f::new(motion.x * drag, motion.y * 0.98, motion.z * drag);
        }
        self.nautilus.tick();
        // `travel` sends the movement packet before fluid drag/gravity and
        // collision effects; retain the final Java velocity for the next tick.
        base.set_motion(*motion);
    }

    /// The eye height of the vehicles that float in water while somebody rides them
    fn eye_height(&self, base: &crate::entity::EntityBase) -> Option<f64> {
        let is_baby = base.get_flag(EntityFlag::Baby);
        let height = match self.kind {
            VehicleKind::Horse if is_baby => 0.76,
            VehicleKind::Horse => 1.52,
            VehicleKind::Camel if base.get_flag(EntityFlag::Standing) => if is_baby { 1.02375 } else { 2.275 },
            VehicleKind::Camel => if is_baby { 0.38025 } else { 0.845 },
            _ => return None,
        };
        Some(height * self.component.scale)
    }

    fn vehicle_speed(&self, session: &GeyserSession, base: &crate::entity::EntityBase) -> f32 {
        let move_speed = self.component.move_speed;
        match self.kind {
            VehicleKind::Boat | VehicleKind::HappyGhast => 0.0,
            VehicleKind::Horse => move_speed,
            VehicleKind::Camel => {
                let sprints = !base.get_flag(EntityFlag::HasDashCooldown)
                    && session.player_entity().base().get_flag(EntityFlag::Sprinting);
                move_speed + if sprints { 0.1 } else { 0.0 }
            }
            VehicleKind::Nautilus if self.component.in_water => 0.0325 * move_speed,
            VehicleKind::Nautilus => 0.02 * move_speed,
            VehicleKind::Pig => move_speed * 0.225 * self.boostable.boost_multiplier(),
            VehicleKind::Strider => {
                // They shiver when it's too cold for them
                let is_cold = base.get_flag(EntityFlag::Shaking);
                move_speed * if is_cold { 0.35 } else { 0.55 } * self.boostable.boost_multiplier()
            }
        }
    }

    fn block_at(&self, session: &GeyserSession, position: (f64, f64, f64)) -> i32 {
        self.context.block_id(
            session,
            position.0.floor() as i32,
            position.1.floor() as i32,
            position.2.floor() as i32,
        )
    }

    fn identifier(state: i32) -> Option<&'static str> {
        BlockState::from_java_id(state).identifier()
    }

    fn center_is_lava(&self, session: &GeyserSession) -> bool {
        get_lava_height(self.block_at(session, self.component.bounding_box.bottom_center())) >= 0.0
    }

    /// Java `getBlockMovementMultiplier`, retaining the backwards xyz scan:
    /// the last Java block encountered wins when the hull overlaps effects.
    fn block_movement_multiplier(&self, session: &GeyserSession) -> Option<Vec3f> {
        let mut box_ = self.component.bounding_box;
        box_.expand(-1.0e-7);
        for x in (box_.min_x().floor() as i32..=box_.max_x().floor() as i32).rev() {
            for y in (box_.min_y().floor() as i32..=box_.max_y().floor() as i32).rev() {
                for z in (box_.min_z().floor() as i32..=box_.max_z().floor() as i32).rev() {
                    let state = self.context.block_id(session, x, y, z);
                    match Self::identifier(state).as_deref() {
                        Some("minecraft:cobweb") if self.component.effect_weaving => {
                            return Some(Vec3f::new(0.5, 0.25, 0.5));
                        }
                        Some("minecraft:cobweb") => return Some(Vec3f::new(0.25, 0.05, 0.25)),
                        Some("minecraft:powder_snow") => return Some(Vec3f::new(0.9, 1.5, 0.9)),
                        Some("minecraft:sweet_berry_bush") => return Some(Vec3f::new(0.8, 0.75, 0.8)),
                        _ => {}
                    }
                }
            }
        }
        None
    }

    fn is_climbing(&self, session: &GeyserSession) -> bool {
        if !self.can_climb() {
            return false;
        }
        let center = self.component.bounding_box.bottom_center();
        let state = self.block_at(session, center);
        match Self::identifier(state).as_deref() {
            Some("minecraft:ladder" | "minecraft:vine" | "minecraft:scaffolding"
                | "minecraft:weeping_vines" | "minecraft:weeping_vines_plant"
                | "minecraft:twisting_vines" | "minecraft:twisting_vines_plant"
                | "minecraft:cave_vines" | "minecraft:cave_vines_plant") => true,
            Some(identifier) if identifier.ends_with("_trapdoor") => {
                let open = BlockRegistries::get_default_mappings()
                    .and_then(|mappings| mappings.get_bedrock_block(state).state("open_bit").cloned())
                    .is_some_and(|value| matches!(value, BedrockBlockStateValue::Byte(1) | BedrockBlockStateValue::Int(1)));
                let below = self.block_at(session, (center.0, center.1 - 1.0, center.2));
                open && Self::identifier(below).as_deref() == Some("minecraft:ladder")
            }
            _ => false,
        }
    }

    fn support_block(&self, session: &GeyserSession, on_ground: bool, distance: f64) -> i32 {
        let (x, y, z) = self.component.bounding_box.bottom_center();
        if !on_ground {
            return self.block_at(session, (x, y - distance, z));
        }
        // `getSupportingBlockPos` chooses the nearest colliding block under the
        // extended AABB. The collision iterator's order does not carry that
        // distance, so retain the closest horizontal block explicitly.
        let mut support = None;
        let mut closest = f64::MAX;
        let mut floor_box = self.component.bounding_box;
        floor_box.extend(0.0, -1.0e-6, 0.0);
        for bx in floor_box.min_x().floor() as i32..=floor_box.max_x().floor() as i32 {
            for bz in floor_box.min_z().floor() as i32..=floor_box.max_z().floor() as i32 {
                let by = floor_box.min_y().floor() as i32;
                let state = self.context.block_id(session, bx, by, bz);
                if BlockUtils::get_collision(state)
                    .is_some_and(|collision| collision.check_intersection_i(bx, by, bz, &floor_box))
                {
                    let d = (x - (bx as f64 + 0.5)).powi(2) + (y - (by as f64 + 0.5)).powi(2) + (z - (bz as f64 + 0.5)).powi(2);
                    if d <= closest {
                        closest = d;
                        support = Some((bx, by, bz));
                    }
                }
            }
        }
        let (sx, _, sz) = support.unwrap_or((x.floor() as i32, y.floor() as i32, z.floor() as i32));
        self.block_at(session, (sx as f64, y - distance, sz as f64))
    }

    fn velocity_block(&self, session: &GeyserSession, on_ground: bool) -> i32 {
        self.support_block(session, on_ground, 0.500001)
    }

    fn velocity_multiplier(&self, session: &GeyserSession, on_ground: bool) -> f32 {
        let center = self.block_at(session, self.component.bounding_box.bottom_center());
        match Self::identifier(center).as_deref() {
            Some("minecraft:water" | "minecraft:bubble_column") => return 1.0,
            Some("minecraft:soul_sand" | "minecraft:honey_block") => return 0.4,
            _ => {}
        }
        match Self::identifier(self.velocity_block(session, on_ground)).as_deref() {
            Some("minecraft:soul_sand" | "minecraft:honey_block") => 0.4,
            _ => 1.0,
        }
    }

    fn apply_collision_effects(&self, session: &GeyserSession, motion: &mut Vec3f, on_ground: bool) {
        let mut box_ = self.component.bounding_box;
        box_.expand(-1.0e-7);
        for x in box_.min_x().floor() as i32..=box_.max_x().floor() as i32 {
            for y in box_.min_y().floor() as i32..=box_.max_y().floor() as i32 {
                for z in box_.min_z().floor() as i32..=box_.max_z().floor() as i32 {
                    let state = self.context.block_id(session, x, y, z);
                    match Self::identifier(state).as_deref() {
                        Some("minecraft:honey_block") if !on_ground && motion.y < -0.08 => {
                            let scale = if motion.y < -0.13 { -0.05 / motion.y } else { 1.0 };
                            *motion = Vec3f::new(motion.x * scale, -0.05, motion.z * scale);
                        }
                        Some("minecraft:bubble_column") => {
                            let drag = BlockRegistries::get_default_mappings()
                                .and_then(|mappings| mappings.get_bedrock_block(state).state("drag_down").cloned())
                                .is_some_and(|value| matches!(value, BedrockBlockStateValue::Byte(1) | BedrockBlockStateValue::Int(1)));
                            motion.y = if drag { (motion.y - 0.03).max(-0.3) } else { (motion.y + 0.06).min(0.7) };
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    fn apply_fluid_gravity(&self, base: &crate::entity::EntityBase, motion: &mut Vec3f, falling: bool) {
        let gravity = self.component.gravity(base.get_flag(EntityFlag::HasGravity), motion.y);
        if gravity == 0.0 || base.get_flag(EntityFlag::Sprinting) {
            return;
        }
        let new_y = motion.y - gravity as f32 / 16.0;
        motion.y = if falling && (motion.y - 0.005).abs() >= MIN_VELOCITY && new_y.abs() < MIN_VELOCITY {
            -MIN_VELOCITY
        } else { new_y };
    }

    fn should_apply_fluid_jump_boost(&self, session: &GeyserSession, motion: Vec3f, original_y: f64) -> bool {
        let mut box_ = self.component.bounding_box;
        let center_y = box_.bottom_center().1;
        box_.translate(motion.x as f64, motion.y as f64 + 0.6 - center_y + original_y, motion.z as f64);
        box_.expand(-1.0e-7);
        !self.context.is_colliding(session, &box_)
    }

    /// Java `travel`: movement multiplier, collision, bounce, block effects
    /// and velocity multiplier are one ordered operation, not independent
    /// post-processing steps.
    fn travel(&mut self, session: &GeyserSession, base: &crate::entity::EntityBase, motion: &mut Vec3f, yaw: f32, pitch: f32, input: Vec3f) -> bool {
        let stationary = self.kind == VehicleKind::Camel && self.camel.is_stationary(session.world_cache().game_ticks());
        if stationary && base.is_on_ground() {
            *motion = Vec3f::new(0.0, motion.y, 0.0);
        }
        let without_noise = |it: f32| if it.abs() < MIN_VELOCITY { 0.0 } else { it };
        *motion = Vec3f::new(without_noise(motion.x), without_noise(motion.y), without_noise(motion.z))
            .add(input);
        let multiplier = self.block_movement_multiplier(session);
        if let Some(value) = multiplier {
            *motion = Vec3f::new(motion.x * value.x, motion.y * value.y, motion.z * value.z);
        }
        let horizontal = self.move_with_collision(session, base, motion, yaw, pitch, false);
        if multiplier.is_some() {
            *motion = Vec3f::zero();
        }
        self.apply_collision_effects(session, motion, base.is_on_ground());
        let drag = self.velocity_multiplier(session, base.is_on_ground());
        motion.x *= drag;
        motion.z *= drag;
        horizontal
    }

    fn move_with_collision(&mut self, session: &GeyserSession, base: &crate::entity::EntityBase, motion: &mut Vec3f, yaw: f32, pitch: f32, boat: bool) -> bool {
        let wanted = (motion.x as f64, motion.y as f64, motion.z as f64);
        let corrected = CollisionManager::correct_movement(
            session,
            session.world_border().correct_movement(&self.component.bounding_box, wanted),
            &self.component.bounding_box,
            base.is_on_ground(),
            self.component.step_height as f64,
            true,
            self.can_walk_on_lava(),
        );
        let horizontal_collision = corrected.0 != wanted.0 || corrected.2 != wanted.2;
        let on_ground = corrected.1 != wanted.1 && motion.y < 0.0;
        self.component.bounding_box.translate(corrected.0, corrected.1, corrected.2);
        self.context.load_surrounding_blocks(session, &self.component.bounding_box);
        let (x, y, z) = self.component.bounding_box.bottom_center();
        let next = Vec3f::new(x as f32, y as f32, z as f32);
        let landing = self.support_block(session, on_ground, 0.2);
        let mut bounced = false;
        match Self::identifier(landing).as_deref() {
            Some("minecraft:slime_block") if on_ground => {
                motion.y = -motion.y;
                bounced = true;
                if motion.y.abs() < 0.1 {
                    let drag = 0.4 + motion.y.abs() * 0.2;
                    motion.x *= drag;
                    motion.z *= drag;
                }
            }
            Some(identifier) if on_ground && identifier.ends_with("_bed") => {
                motion.y = -motion.y * 0.66;
                bounced = true;
            }
            _ => {}
        }
        if corrected.0 != wanted.0 { motion.x = 0.0; }
        if corrected.2 != wanted.2 { motion.z = 0.0; }
        if corrected.1 != wanted.1 && !bounced { motion.y = 0.0; }
        // Java's `moveVehicle`: mutate first, then send only changed delta fields.
        let old = base.position();
        base.set_position(next);
        base.set_rotation(yaw, pitch, yaw);
        base.set_on_ground(on_ground);
        base.set_motion(*motion);
        let mut packet = MoveEntityDeltaPacket::new(self.vehicle_geyser_id);
        if old.x != next.x { packet.set_flag(MoveEntityDeltaFlag::HasX, true); packet.x = next.x; }
        if old.y != next.y { packet.set_flag(MoveEntityDeltaFlag::HasY, true); packet.y = next.y; }
        if old.z != next.z { packet.set_flag(MoveEntityDeltaFlag::HasZ, true); packet.z = next.z; }
        packet.set_flag(MoveEntityDeltaFlag::HasYaw, true); packet.yaw = yaw;
        packet.set_flag(MoveEntityDeltaFlag::HasPitch, true); packet.pitch = pitch;
        packet.set_flag(MoveEntityDeltaFlag::HasHeadYaw, true); packet.head_yaw = yaw;
        if on_ground { packet.set_flag(MoveEntityDeltaFlag::OnGround, true); }
        session.send_packet(&packet);
        // Boat packets use Java yaw-90; all other VehicleComponents use yaw.
        session.send_vehicle_move(next.x as f64, next.y as f64, next.z as f64, if boat { yaw - 90.0 } else { yaw }, pitch, on_ground);
        horizontal_collision
    }
}

impl ClientVehicle for VehicleController {
    fn vehicle_kind(&self) -> VehicleKind { self.kind }
}

/// Whether we move a vehicle, because the client does not do that itself
///
/// Ported from: `ClientVehicle.shouldSimulateMovement`
pub fn should_simulate(session: &GeyserSession, vehicle: &dyn Entity) -> bool {
    let Some(kind) = VehicleKind::from_java_type(vehicle.java_entity_type()) else {
        return false;
    };
    let base = vehicle.base();
    let player = session.player_entity();
    // The others are only passengers
    if base.passengers().first() != Some(&player.geyser_id()) {
        return false;
    }
    let is_saddled = base.get_flag(EntityFlag::Saddled);
    let holds = |item: &str| {
        let inventory = session.player_inventory().read();
        let is_item = |stack: &GeyserItemStack| {
            let mapping = session.item_mappings().get_mapping(stack.java_id());
            mapping.is_some_and(|mapping| mapping.java_identifier == item)
        };
        is_item(inventory.item_in_hand()) || is_item(inventory.offhand())
    };
    match kind {
        VehicleKind::Boat => !session.in_client_predicted_vehicle(),
        VehicleKind::Horse => is_saddled && !session.in_client_predicted_vehicle(),
        VehicleKind::Camel | VehicleKind::Nautilus => is_saddled,
        VehicleKind::Pig => is_saddled && holds("minecraft:carrot_on_a_stick"),
        VehicleKind::Strider => is_saddled && holds("minecraft:warped_fungus_on_a_stick"),
        VehicleKind::HappyGhast => {
            let cx = Cx::new(session, vehicle);
            cx.class().find::<HappyGhastEntity>().is_some_and(|ghast| ghast.can_be_steered(cx))
        }
    }
}

/// Swimming and flying vehicles go where the player looks
fn flying_input((x, forward): (f32, f32), pitch: f32) -> (f32, f32, f32) {
    if forward == 0.0 {
        return (x, 0.0, 0.0);
    }
    let (sin, cos) = pitch.to_radians().sin_cos();
    let speed = if forward < 0.0 { -0.5 } else { 1.0 };
    (x, -sin * speed, cos * speed)
}

/// Maps protocol effects without exposing protocol details to callers.
pub fn effect_from_java(effect: geyserite_protocol_java::data::Effect) -> Option<VehicleEffect> {
    use geyserite_protocol_java::data::Effect;
    match effect {
        Effect::Levitation => Some(VehicleEffect::Levitation),
        Effect::SlowFalling => Some(VehicleEffect::SlowFalling),
        Effect::Weaving => Some(VehicleEffect::Weaving),
        Effect::JumpBoost => Some(VehicleEffect::JumpBoost),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_normalize_has_its_exact_tiny_vector_boundary() {
        assert_eq!(VehicleComponent::normalize(0.000009, 0.0, 0.0), (0.0, 0.0, 0.0));
        assert_eq!(VehicleComponent::normalize(0.00001, 0.0, 0.0), (1.0, 0.0, 0.0));
    }

    #[test]
    fn ridden_input_rotates_with_vehicle_yaw() {
        let v = VehicleComponent::input_vector((0.0, 0.0, 1.0), 0.1, 90.0);
        assert!((v.x + 0.1).abs() < 1e-6);
        assert!(v.z.abs() < 1e-6);
    }

    #[test]
    fn controller_uses_java_kind_specific_step_heights() {
        let horse = VehicleController::new(VehicleKind::Horse, 1, Vec3f::zero(), 1.0, 2.0);
        let boat = VehicleController::new(VehicleKind::Boat, 2, Vec3f::zero(), 1.0, 1.0);
        assert_eq!(horse.component.step_height, 1.5);
        assert_eq!(boat.component.gravity, 0.04);
    }

    #[test]
    fn vehicle_attributes_update_physics_not_only_bedrock_presentation() {
        let mut camel = VehicleController::new(VehicleKind::Camel, 1, Vec3f::zero(), 1.7, 2.375);
        camel.set_attribute(VehicleAttribute::JumpStrength, 0.91);
        camel.set_attribute(VehicleAttribute::Gravity, 3.0);
        camel.set_attribute(VehicleAttribute::StepHeight, 0.25);
        assert!((camel.camel.horse_jump_strength - 0.91).abs() < f32::EPSILON);
        assert_eq!(camel.component.gravity, 1.0);
        assert_eq!(camel.component.step_height, 1.0);
    }

    /// A real state, as the tests of a crate share their registries
    fn state(identifier: &str) -> i32 {
        crate::registry::Registries::load();
        crate::inventory::holder::block::block_state_id(identifier)
    }

    #[test]
    fn fluid_movement_uses_full_hull_and_java_horizontal_flow() {
        let source = state("minecraft:water[level=0]");
        let shallow = state("minecraft:water[level=7]");
        let component = VehicleComponent::new(Vec3f::new(0.5, 0.0, 0.5), 1.0, 1.0, 0.0);
        let mut motion = Vec3f::zero();
        let (water, lava) = component.update_fluid_movement(&mut motion, |x, y, z| {
            if y == 0 && z == 0 && x == 0 { source }
            else if y == 0 && z == 0 && x == 1 { shallow }
            else { 0 }
        });
        assert!(water > 0.0 && lava == 0.0);
        assert!(motion.x > 0.0, "flow descends eastward: {motion:?}");
    }

    #[test]
    fn weaving_changes_cobweb_multiplier_state() {
        let mut component = VehicleComponent::new(Vec3f::zero(), 1.0, 1.0, 0.0);
        component.set_effect(VehicleEffect::Weaving, 0);
        assert!(component.effect_weaving);
        component.remove_effect(VehicleEffect::Weaving);
        assert!(!component.effect_weaving);
    }

    #[test]
    fn fluid_input_uses_java_swim_speed() {
        let movement = VehicleComponent::input_vector((0.0, 0.0, 1.0), 0.02, 0.0);
        assert!(movement.x.abs() < f32::EPSILON);
        assert!(movement.y.abs() < f32::EPSILON);
        assert!((movement.z - 0.02).abs() < f32::EPSILON);
    }

    #[test]
    fn happy_ghast_fluid_check_does_not_apply_current() {
        let source = state("minecraft:water[level=0]");
        let component = VehicleComponent::new(Vec3f::new(0.5, 0.0, 0.5), 1.0, 1.0, 0.0);
        assert_eq!(
            component.check_for_fluid(|x, y, z| {
                (x == 0 && y == 0 && z == 0).then_some(source).unwrap_or(0)
            }),
            (true, false)
        );
    }
}
