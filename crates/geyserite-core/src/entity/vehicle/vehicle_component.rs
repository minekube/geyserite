//! Shared mounted-vehicle physics and the live session controller.
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/VehicleComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/VehicleComponent.java

use bedrock_protocol_rs::packet::{MoveEntityDeltaFlag, MoveEntityDeltaPacket};

use crate::entity::class::living::{HappyGhastEntity, StriderEntity};
use crate::entity::class::{Cx, Rotation};
use crate::entity::spectate::calculate_view_vector;
use crate::entity::{send_dirty_entity_data, Entity, EntityFlag, JavaEntityType, Vec3f};
use crate::inventory::GeyserItemStack;
use crate::level::block::{
    get_fluid, get_lava_height, get_slipperiness, get_water_height, BlockClass, BlockState, Fluid,
};
use crate::level::physics::{fluid_collision, BlockPositionIterator, BoundingBox, CollisionManager};
use crate::session::cache::tags::BlockTag;
use crate::session::GeyserSession;
use crate::translator::collision::BlockCollision;
use crate::util::block_utils::BlockUtils;
use crate::util::math::wrap_degrees_f32;

use super::{
    BoatVehicleComponent, BoostableVehicleComponent, CamelVehicleComponent, ClientVehicle,
    HappyGhastVehicleComponent, HorseVehicleComponent, NautilusVehicleComponent, VehicleKind,
};

const BASE_SLIPPERINESS_CUBED: f32 = 0.6 * 0.6 * 0.6;
const MIN_VELOCITY: f32 = 0.003;
const MAX_LOGICAL_FLUID_HEIGHT: f64 = 8.0 / 9.0;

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

    fn is_colliding(
        &self,
        session: &GeyserSession,
        bounding_box: &BoundingBox,
        collision: impl Fn(i32) -> Option<BlockCollision>,
    ) -> bool {
        let mut iter = CollisionManager::collidable_blocks_iterator(session, bounding_box);
        while iter.has_next() {
            let (x, y, z) = (iter.x(), iter.y(), iter.z());
            iter.next();
            if collision(self.block_id(session, x, y, z))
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
        let step_height = match kind {
            VehicleKind::Horse | VehicleKind::Camel => 1.5,
            VehicleKind::Pig | VehicleKind::Strider => 1.0,
            VehicleKind::Boat | VehicleKind::Nautilus | VehicleKind::HappyGhast => 0.0,
        };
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
    pub fn tick_boost(&mut self) { self.boostable.tick_boost(); }

    /// The feet stay where they are
    pub fn resize(&mut self, width: f32, height: f32) {
        let bounding_box = &mut self.component.bounding_box;
        bounding_box.translate(0.0, (height as f64 - bounding_box.size_y()) / 2.0, 0.0);
        bounding_box.set_size_y(height as f64);
        bounding_box.set_size_x(width as f64);
        bounding_box.set_size_z(width as f64);
    }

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

    /// Called every tick while the player sits on the vehicle
    ///
    /// Ported from: `VehicleComponent.tickVehicle`
    pub fn tick(&mut self, session: &GeyserSession) {
        let entity = session.entity_cache().read().get_entity_by_geyser_id(self.vehicle_geyser_id);
        let Some(entity) = entity.filter(|entity| entity.is_valid()) else { return };
        let cx = Cx::new(session, entity.as_ref());
        self.update_dash(cx);
        send_dirty_entity_data(session, cx.entity);
        if should_simulate(session, cx.entity) {
            // The blocks may have changed since the last tick
            self.context = VehicleContext::default();
            self.context.load_surrounding_blocks(session, &self.component.bounding_box);
            match self.kind {
                VehicleKind::Boat => self.tick_boat(cx),
                VehicleKind::HappyGhast => self.fly(cx),
                _ => self.tick_living(cx),
            }
        }
        self.nautilus.tick();
    }

    /// Bedrock shows the dash meter and its cooldown because of flags, Java players don't see them
    fn update_dash(&mut self, cx: Cx) {
        match self.kind {
            VehicleKind::Horse if !cx.flag(EntityFlag::Standing) => {
                self.horse.allow_stand_sliding = false;
            }
            VehicleKind::Camel => {
                if self.camel.dash_tick != 0 {
                    let has_cooldown = cx.session.ticks() <= self.camel.dash_tick;
                    cx.set_flag(EntityFlag::HasDashCooldown, has_cooldown);
                    if !has_cooldown {
                        self.camel.dash_tick = 0;
                    }
                }
                let can_dash = cx.flag(EntityFlag::Saddled) && !self.is_stationary(cx);
                cx.set_flag(EntityFlag::CanDash, can_dash);
            }
            VehicleKind::Nautilus => {
                cx.set_flag(EntityFlag::HasDashCooldown, self.nautilus.dash_cooldown > 0);
            }
            _ => {}
        }
    }

    /// Whether it is a camel that sits, or that is still standing up
    fn is_stationary(&self, cx: Cx) -> bool {
        self.kind == VehicleKind::Camel
            && self.camel.is_stationary(cx.session.world_cache().game_ticks())
    }

    /// Ported from: `BoatVehicleComponent.tickVehicle`
    fn tick_boat(&mut self, cx: Cx) {
        let base = cx.base();
        let context = &self.context;
        let block_at = |x, y, z| context.block_id(cx.session, x, y, z);
        let mut motion = base.motion();
        self.boat.update_status(&self.component.bounding_box, block_at);
        let fell_into_water = self.boat.enter_water_from_air(
            &mut self.component.bounding_box,
            &mut motion,
            block_at,
            |target| context.is_colliding(cx.session, target, BlockUtils::get_collision),
        );
        if !fell_into_water {
            let gravity = self.component.gravity(cx.flag(EntityFlag::HasGravity), motion.y);
            let buoyancy = self.component.gravity;
            motion = self.boat.float_boat(&self.component.bounding_box, motion, gravity, buoyancy);
        }

        let last_rotation = cx.rotation();
        let control = self.boat.control(last_rotation.yaw, self.input);
        base.set_rotation(control.yaw, last_rotation.pitch, control.yaw);
        cx.session.set_steering_left(control.steers_left);
        cx.session.set_steering_right(control.steers_right);
        self.move_with_collision(cx, motion.add(control.motion), last_rotation);
        // Java does it twice for boats
        self.apply_block_effects(cx);
        self.apply_block_effects(cx);
    }

    /// Ported from: `HappyGhastVehicleComponent.tickVehicle`
    fn fly(&mut self, cx: Cx) {
        let mut drag = 0.91;
        for position in touched_blocks(&self.component.bounding_box, 0.001) {
            let state = self.block(cx, position);
            if is(state, "water") {
                drag = 0.8;
                break;
            }
            if is(state, "lava") {
                drag = 0.5;
            }
        }
        self.travel(cx, self.happy_ghast.flying_speed * 5.0 / 3.0);
        cx.base().set_motion(cx.base().motion().mul(drag));
    }

    fn tick_living(&mut self, cx: Cx) {
        let (water, lava) = self.update_fluid_movement(cx);
        self.component.in_water = water > 0.0;
        if water > 0.0 {
            self.move_in_water(cx, water);
        } else if lava > 0.0 && !(self.can_walk_on_lava() && is(self.center_block(cx), "lava")) {
            self.move_in_lava(cx, lava);
        } else {
            self.move_on_land(cx);
        }
    }

    /// Lets the current push the vehicle. Returns how deep it is in water and in lava.
    fn update_fluid_movement(&self, cx: Cx) -> (f64, f64) {
        let base = cx.base();
        // Lava flows faster in the nether
        let is_ultrawarm = cx.session.dimension_type().is_some_and(|dimension| dimension.ultrawarm);
        let water = self.push_by_fluid(cx, Fluid::Water, 0.014);
        let lava = self.push_by_fluid(cx, Fluid::Lava, if is_ultrawarm { 0.007 } else { 0.007 / 3.0 });
        if lava > 0.0 && self.can_walk_on_lava() {
            let (x, y, z) = self.center();
            let is_on_surface = fluid_collision().is_below(y, &self.component.bounding_box);
            if is_on_surface && !is(self.block(cx, (x, y + 1, z)), "lava") {
                base.set_on_ground(true);
            } else {
                base.set_motion(base.motion().mul(0.5).up(0.05));
            }
        }
        (water, lava)
    }

    /// Ported from: `VehicleComponent.getFluidHeightAndApplyMovement`
    fn push_by_fluid(&self, cx: Cx, fluid: Fluid, speed: f64) -> f64 {
        let min_y = shrunk(&self.component.bounding_box, 0.001).min_y();
        let mut total = (0.0, 0.0, 0.0);
        let mut deepest = 0.0_f64;
        for (x, y, z) in touched_blocks(&self.component.bounding_box, 0.001) {
            let state = self.block(cx, (x, y, z)).java_id();
            if get_fluid(state) != fluid {
                continue;
            }
            let height = fluid_height(fluid, state);
            let depth = y as f64 + height - min_y;
            if depth < 0.0 {
                continue;
            }

            // Only a falling fluid drags down, and only next to a block
            let is_falling = height == 1.0;
            let mut is_blocked = false;
            let mut flow = (0.0, 0.0, 0.0);
            for (dx, dz) in HORIZONTAL {
                let next = self.block(cx, (x + dx, y, z + dz)).java_id();
                let slope = match get_fluid(next) {
                    it if it == fluid => logical_height(fluid, state) - logical_height(fluid, next),
                    Fluid::Empty if BlockUtils::get_collision(next).is_none() => {
                        // It flows down there
                        let below = self.block(cx, (x + dx, y - 1, z + dz)).java_id();
                        if get_fluid(below) == fluid {
                            let below = logical_height(fluid, below) - MAX_LOGICAL_FLUID_HEIGHT;
                            logical_height(fluid, state) - below
                        } else {
                            0.0
                        }
                    }
                    Fluid::Empty => {
                        is_blocked |= is_falling && blocks_flow(fluid, next);
                        0.0
                    }
                    _ => 0.0,
                };
                flow.0 += dx as f64 * slope;
                flow.2 += dz as f64 * slope;
            }
            is_blocked |= is_falling
                && HORIZONTAL.iter().any(|(dx, dz)| {
                    blocks_flow(fluid, self.block(cx, (x + dx, y + 1, z + dz)).java_id())
                });
            if is_blocked {
                flow = VehicleComponent::normalize(flow.0, flow.1, flow.2);
                flow.1 -= 6.0;
            }
            flow = VehicleComponent::normalize(flow.0, flow.1, flow.2);
            deepest = deepest.max(depth);
            let strength = if deepest < 0.4 { deepest } else { 1.0 };
            total.0 += flow.0 * strength;
            total.1 += flow.1 * strength;
            total.2 += flow.2 * strength;
        }

        // Currents don't move a nautilus
        if total != (0.0, 0.0, 0.0) && self.kind != VehicleKind::Nautilus {
            let motion = cx.base().motion();
            let is_still = motion.x.abs() < MIN_VELOCITY && motion.z.abs() < MIN_VELOCITY;
            let speed = if is_still { speed.max(0.0045) } else { speed };
            let (x, y, z) = VehicleComponent::normalize(total.0, total.1, total.2);
            let push = Vec3f::new((x * speed) as f32, (y * speed) as f32, (z * speed) as f32);
            cx.base().set_motion(motion.add(push));
        }
        deepest
    }

    fn move_in_water(&mut self, cx: Cx, depth: f64) {
        let base = cx.base();
        if self.kind == VehicleKind::Nautilus {
            self.travel(cx, self.vehicle_speed(cx));
            base.set_motion(base.motion().mul(0.9));
            return;
        }
        let gravity = self.gravity(cx);
        let drag = if cx.flag(EntityFlag::Sprinting) { 0.9 } else { self.water_drag };
        let original_y = self.component.bounding_box.min_y();
        let is_falling = base.motion().y <= 0.0;

        let collides = self.travel(cx, 0.02);
        let mut motion = base.motion();
        if collides && self.is_climbing(cx) {
            motion.y = 0.2;
        }
        motion = scale(motion, (drag, 0.8, drag));
        motion.y = self.fluid_gravity(cx, motion.y, gravity, is_falling);
        if collides && self.can_jump_out_of_fluid(cx, motion, original_y) {
            motion.y = 0.3;
        }
        if self.eye_height(cx).is_some_and(|eyes| depth > if eyes < 0.4 { 0.0 } else { 0.4 }) {
            motion.y += 0.04;
        }
        base.set_motion(motion);
    }

    fn move_in_lava(&mut self, cx: Cx, depth: f64) {
        let base = cx.base();
        let gravity = self.gravity(cx);
        let original_y = self.component.bounding_box.min_y();
        let is_falling = base.motion().y <= 0.0;

        let collides = self.travel(cx, 0.02);
        let mut motion = base.motion();
        let swim_depth = if self.component.bounding_box.size_y() * 0.85 < 0.4 { 0.0 } else { 0.4 };
        if depth <= swim_depth {
            motion = scale(motion, (0.5, 0.8, 0.5));
            motion.y = self.fluid_gravity(cx, motion.y, gravity, is_falling);
        } else {
            motion = motion.mul(0.5);
        }
        motion.y -= (gravity / 4.0) as f32;
        if collides && self.can_jump_out_of_fluid(cx, motion, original_y) {
            motion.y = 0.3;
        }
        base.set_motion(motion);
    }

    fn move_on_land(&mut self, cx: Cx) {
        let base = cx.base();
        let gravity = self.gravity(cx);
        let slipperiness = get_slipperiness(self.velocity_block(cx).java_id());
        let (drag, speed) = if base.is_on_ground() {
            (0.91 * slipperiness, BASE_SLIPPERINESS_CUBED / slipperiness.powi(3))
        } else {
            (0.91, 0.1)
        };

        let collides = self.travel(cx, self.vehicle_speed(cx) * speed);
        let mut motion = base.motion();
        if self.is_climbing(cx) {
            motion.x = motion.x.clamp(-0.15, 0.15);
            motion.z = motion.z.clamp(-0.15, 0.15);
            motion.y = if collides { 0.2 } else { motion.y.max(-0.15) };
        }
        if self.component.effect_levitation > 0 {
            motion.y += (0.05 * self.component.effect_levitation as f32 - motion.y) * 0.2;
        } else {
            motion.y -= gravity as f32;
        }
        base.set_motion(scale(motion, (drag, 0.98, drag)));
    }

    /// Moves the vehicle by what is left of its motion and by what the player wants. Returns
    /// whether it bumped into something at its side.
    ///
    /// Ported from: `VehicleComponent.travel`
    fn travel(&mut self, cx: Cx, speed: f32) -> bool {
        let base = cx.base();
        let mut motion = base.motion();
        if base.is_on_ground() && self.is_stationary(cx) {
            motion = scale(motion, (0.0, 1.0, 0.0));
        }
        let without_noise = |it: f32| if it.abs() < MIN_VELOCITY { 0.0 } else { it };
        motion = Vec3f::new(without_noise(motion.x), without_noise(motion.y), without_noise(motion.z));

        let last_rotation = cx.rotation();
        self.update_rotation(cx);
        if cx.is_alive() {
            motion = motion.add(self.input_velocity(cx, speed));
        }
        let collides = self.move_with_collision(cx, motion, last_rotation);
        self.apply_block_effects(cx);
        let multiplier = self.velocity_multiplier(cx);
        base.set_motion(scale(base.motion(), (multiplier, 1.0, multiplier)));
        collides
    }

    /// The vehicle looks where the player does
    fn update_rotation(&self, cx: Cx) {
        let base = cx.base();
        let player = cx.session.player_entity().base();
        let turned = |part: f32| base.yaw() + wrap_degrees_f32(player.yaw() - base.yaw()) * part;
        let (yaw, pitch) = match self.kind {
            VehicleKind::HappyGhast => (turned(0.08), base.pitch()),
            VehicleKind::Nautilus => (turned(0.5), base.pitch()),
            _ if self.is_stationary(cx) => (base.yaw(), base.pitch()),
            _ => (player.yaw(), player.pitch() * 0.5),
        };
        base.set_rotation(yaw, pitch, yaw);
    }

    /// Ported from: `ClientVehicle.getRiddenInput`
    fn ridden_input(&self, cx: Cx) -> (f32, f32, f32) {
        let (x, forward) = (self.input.0 * 0.98, self.input.1 * 0.98);
        let pitch = cx.session.player_entity().base().pitch();
        match self.kind {
            VehicleKind::Boat => (0.0, 0.0, 0.0),
            VehicleKind::Horse | VehicleKind::Camel => {
                (x * 0.5, 0.0, forward * if forward < 0.0 { 0.25 } else { 1.0 })
            }
            VehicleKind::Pig | VehicleKind::Strider => (0.0, 0.0, 1.0),
            VehicleKind::Nautilus => flying_input((x, forward), pitch),
            VehicleKind::HappyGhast => {
                let (x, up, forward) = flying_input((x, forward), pitch);
                let up = if cx.session.input_cache().was_jumping() { up + 0.5 } else { up };
                let speed = 3.9 * self.happy_ghast.flying_speed;
                (x * speed, up * speed, forward * speed)
            }
        }
    }

    /// How much faster the player makes the vehicle in this tick, also with jumps
    ///
    /// Ported from: `VehicleComponent.getInputVector`
    fn input_velocity(&mut self, cx: Cx, speed: f32) -> Vec3f {
        let base = cx.base();
        let player = cx.session.player_entity().base();
        let is_on_ground = base.is_on_ground();
        let is_rearing = self.kind == VehicleKind::Horse
            && is_on_ground
            && self.jump_strength == 0.0
            && cx.flag(EntityFlag::Standing)
            && !self.horse.allow_stand_sliding;
        if is_rearing || self.is_stationary(cx) {
            return Vec3f::zero();
        }

        let input = self.ridden_input(cx);
        let mut velocity = VehicleComponent::input_vector(input, speed, base.yaw());
        let charge = std::mem::take(&mut self.jump_strength);
        if charge <= 0.0 {
            return velocity;
        }
        let strength = jump_scale(charge);
        match self.kind {
            VehicleKind::Horse if is_on_ground => {
                velocity.y = self.horse.jump_velocity(self.jump_multiplier(cx));
                if input.2 > 0.0 {
                    let leap = view_vector(0.0, base.yaw()).mul(0.4 * strength);
                    velocity = velocity.add(leap);
                }
            }
            VehicleKind::Camel if is_on_ground => {
                let dash = 22.2222 * strength * self.component.move_speed * self.velocity_multiplier(cx);
                let jump = 1.4285 * strength * self.camel.jump_velocity(self.jump_multiplier(cx));
                let forward = view_vector(0.0, player.yaw());
                velocity = velocity.add(forward.mul(dash)).up(jump);
            }
            VehicleKind::Nautilus => {
                let multiplier = self.velocity_multiplier(cx);
                let efficiency = self.component.movement_efficiency as f32;
                let dash = if self.component.in_water { 1.2 } else { 0.5 }
                    * strength
                    * self.component.move_speed
                    * (multiplier + efficiency * (1.0 - multiplier));
                let view = view_vector(player.pitch(), player.yaw());
                velocity = velocity.add(view.mul(dash));
                self.nautilus.set_dash_cooldown(NautilusVehicleComponent::DASH_COOLDOWN);
                cx.set_flag(EntityFlag::HasDashCooldown, true);
                send_dirty_entity_data(cx.session, cx.entity);
            }
            _ => {}
        }
        velocity
    }

    /// Moves the vehicle until it bumps into something, and tells both sides about it. Returns
    /// whether something was at its side.
    fn move_with_collision(&mut self, cx: Cx, mut motion: Vec3f, last_rotation: Rotation) -> bool {
        let base = cx.base();
        let multiplier = self.block_movement_multiplier(cx);
        if let Some(multiplier) = multiplier {
            motion = scale(motion, multiplier);
        }
        let wanted = (motion.x as f64, motion.y as f64, motion.z as f64);
        let bounding_box = &mut self.component.bounding_box;
        let moved = CollisionManager::correct_movement(
            cx.session,
            cx.session.world_border().correct_movement(bounding_box, wanted),
            bounding_box,
            base.is_on_ground(),
            self.component.step_height as f64,
            true,
            self.kind == VehicleKind::Strider,
        );
        bounding_box.translate(moved.0, moved.1, moved.2);
        self.context.load_surrounding_blocks(cx.session, bounding_box);
        base.set_on_ground(moved.1 != wanted.1 && motion.y < 0.0);

        let mut bounces = false;
        if base.is_on_ground() {
            let landed_on = self.block_under_support(cx, 0.2);
            if is(landed_on, "slime_block") {
                bounces = true;
                let slowdown = match motion.y.abs() {
                    speed if speed < 0.1 => 0.4 + speed * 0.2,
                    _ => 1.0,
                };
                motion = scale(motion, (slowdown, -1.0, slowdown));
            } else if landed_on.block().is_some_and(|block| block.class() == BlockClass::BedBlock) {
                bounces = true;
                motion.y *= -0.66;
            }
        }

        let keeps = |is_free: bool| if is_free { 1.0 } else { 0.0 };
        motion = if multiplier.is_some() {
            Vec3f::zero()
        } else {
            scale(motion, (
                keeps(moved.0 == wanted.0),
                keeps(moved.1 == wanted.1 || bounces),
                keeps(moved.2 == wanted.2),
            ))
        };
        self.send_movement(cx, last_rotation);
        base.set_motion(motion);
        moved.0 != wanted.0 || moved.2 != wanted.2
    }

    /// Ported from: `VehicleComponent.moveVehicle`
    fn send_movement(&self, cx: Cx, last_rotation: Rotation) {
        let base = cx.base();
        let (x, y, z) = self.component.bounding_box.bottom_center();
        let old = cx.entity.bedrock_position();
        base.set_position(Vec3f::new(x as f32, y as f32, z as f32));
        let new = cx.entity.bedrock_position();
        let rotation = cx.rotation();

        let mut packet = MoveEntityDeltaPacket {
            runtime_entity_id: self.vehicle_geyser_id,
            x: new.x,
            y: new.y,
            z: new.z,
            pitch: rotation.pitch,
            yaw: rotation.yaw,
            head_yaw: rotation.head_yaw,
            ..Default::default()
        };
        let changes = [
            (MoveEntityDeltaFlag::OnGround, base.is_on_ground()),
            (MoveEntityDeltaFlag::HasX, old.x != new.x),
            (MoveEntityDeltaFlag::HasY, old.y != new.y),
            (MoveEntityDeltaFlag::HasZ, old.z != new.z),
            (MoveEntityDeltaFlag::HasPitch, last_rotation.pitch != rotation.pitch),
            (MoveEntityDeltaFlag::HasYaw, last_rotation.yaw != rotation.yaw),
            (MoveEntityDeltaFlag::HasHeadYaw, last_rotation.head_yaw != rotation.head_yaw),
        ];
        for (flag, has_changed) in changes {
            packet.set_flag(flag, has_changed);
        }
        if changes.iter().any(|(_, has_changed)| *has_changed) {
            cx.session.send_packet(&packet);
        }

        // Boats look to the side on Bedrock
        let java_yaw = if self.kind == VehicleKind::Boat { rotation.yaw - 90.0 } else { rotation.yaw };
        cx.session.send_vehicle_move(x, y, z, java_yaw, rotation.pitch, base.is_on_ground());
    }

    fn gravity(&self, cx: Cx) -> f64 {
        self.component.gravity(cx.flag(EntityFlag::HasGravity), cx.base().motion().y)
    }

    /// Ported from: `VehicleComponent.getFluidGravity`
    fn fluid_gravity(&self, cx: Cx, y: f32, gravity: f64, is_falling: bool) -> f32 {
        if gravity == 0.0 || cx.flag(EntityFlag::Sprinting) {
            return y;
        }
        let new_y = (y as f64 - gravity / 16.0) as f32;
        if is_falling && (y - 0.005).abs() >= MIN_VELOCITY && new_y.abs() < MIN_VELOCITY {
            return -MIN_VELOCITY;
        }
        new_y
    }

    /// Whether the vehicle fits on the shore next to it, where there must not be a fluid either
    ///
    /// Ported from: `VehicleComponent.shouldApplyFluidJumpBoost`
    fn can_jump_out_of_fluid(&self, cx: Cx, motion: Vec3f, original_y: f64) -> bool {
        let mut target = shrunk(&self.component.bounding_box, 1.0e-7);
        let moved_up = self.component.bounding_box.min_y() - original_y;
        let up = motion.y as f64 + 0.6 - moved_up;
        target.translate(motion.x as f64, up, motion.z as f64);
        !self.context.is_colliding(cx.session, &target, |state| {
            BlockUtils::get_collision(state).or_else(|| {
                let full_block = || BlockCollision::new(vec![BoundingBox::new(0.5, 0.5, 0.5, 1.0, 1.0, 1.0)]);
                (get_fluid(state) != Fluid::Empty).then(full_block)
            })
        })
    }

    /// The eye height of the vehicles that float in water while somebody rides them
    fn eye_height(&self, cx: Cx) -> Option<f64> {
        let is_baby = cx.class().is_baby(cx);
        let height = match self.kind {
            VehicleKind::Horse => if is_baby { 0.76 } else { 1.52 },
            VehicleKind::Camel if cx.flag(EntityFlag::Standing) => if is_baby { 1.02375 } else { 2.275 },
            VehicleKind::Camel => if is_baby { 0.38025 } else { 0.845 },
            _ => return None,
        };
        Some(height * self.component.scale)
    }

    /// Ported from: `ClientVehicle.getVehicleSpeed`
    fn vehicle_speed(&self, cx: Cx) -> f32 {
        let move_speed = self.component.move_speed;
        match self.kind {
            VehicleKind::Boat | VehicleKind::HappyGhast => 0.0,
            VehicleKind::Horse => move_speed,
            VehicleKind::Camel => {
                let sprints = !cx.flag(EntityFlag::HasDashCooldown)
                    && cx.session.player_entity().base().get_flag(EntityFlag::Sprinting);
                move_speed + if sprints { 0.1 } else { 0.0 }
            }
            VehicleKind::Nautilus if self.component.in_water => 0.0325 * move_speed,
            VehicleKind::Nautilus => 0.02 * move_speed,
            VehicleKind::Pig => move_speed * 0.225 * self.boostable.boost_multiplier(),
            VehicleKind::Strider => {
                let is_cold = cx.class().find::<StriderEntity>().is_some_and(StriderEntity::is_cold);
                move_speed * if is_cold { 0.35 } else { 0.55 } * self.boostable.boost_multiplier()
            }
        }
    }

    fn block(&self, cx: Cx, (x, y, z): (i32, i32, i32)) -> BlockState {
        BlockState::from_java_id(self.context.block_id(cx.session, x, y, z))
    }

    /// Where the feet of the vehicle are
    fn center(&self) -> (i32, i32, i32) {
        let (x, y, z) = self.component.bounding_box.bottom_center();
        (x.floor() as i32, y.floor() as i32, z.floor() as i32)
    }

    fn center_block(&self, cx: Cx) -> BlockState {
        self.block(cx, self.center())
    }

    /// Blocks that hold the vehicle back while it is in them. The last one counts.
    fn block_movement_multiplier(&self, cx: Cx) -> Option<(f32, f32, f32)> {
        touched_blocks(&self.component.bounding_box, 1.0e-7)
            .filter_map(|position| {
                let multiplier = match self.block(cx, position).block()?.id() {
                    "cobweb" if self.component.effect_weaving => (0.5, 0.25, 0.5),
                    "cobweb" => (0.25, 0.05, 0.25),
                    "powder_snow" => (0.9, 1.5, 0.9),
                    "sweet_berry_bush" => (0.8, 0.75, 0.8),
                    _ => return None,
                };
                Some((position, multiplier))
            })
            .max_by_key(|(position, _)| *position)
            .map(|(_, multiplier)| multiplier)
    }

    /// Ported from: `VehicleComponent.applyBlockCollisionEffects`
    fn apply_block_effects(&self, cx: Cx) {
        let base = cx.base();
        for position in touched_blocks(&self.component.bounding_box, 1.0e-7) {
            let state = self.block(cx, position);
            let mut motion = base.motion();
            if is(state, "honey_block") {
                if base.is_on_ground() || motion.y >= -0.08 {
                    continue;
                }
                // It slides down the side of the block
                let slowdown = if motion.y < -0.13 { -0.05 / motion.y } else { 1.0 };
                motion = Vec3f::new(motion.x * slowdown, -0.05, motion.z * slowdown);
            } else if is(state, "bubble_column") {
                motion.y = if state.is_true("drag") {
                    (motion.y - 0.03).max(-0.3)
                } else {
                    (motion.y + 0.06).min(0.7)
                };
            }
            base.set_motion(motion);
        }
    }

    fn is_climbing(&self, cx: Cx) -> bool {
        if !self.can_climb() {
            return false;
        }
        let (x, y, z) = self.center();
        let state = self.block(cx, (x, y, z));
        let Some(block) = state.block() else { return false };
        if cx.session.java_registries().is(&BlockTag::CLIMBABLE, block.registry_id()) {
            return true;
        }
        // An open trapdoor continues the ladder below it
        block.class() == BlockClass::TrapDoorBlock && state.is_true("open") && {
            let below = self.block(cx, (x, y - 1, z));
            is(below, "ladder") && below.value("facing") == state.value("facing")
        }
    }

    /// The block that carries the vehicle, which is the one closest to its center
    ///
    /// Ported from: `VehicleComponent.getSupportingBlockPos`
    fn supporting_block(&self, cx: Cx) -> Option<(i32, i32, i32)> {
        if !cx.base().is_on_ground() {
            return None;
        }
        let (x, y, z) = self.component.bounding_box.bottom_center();
        let mut feet = self.component.bounding_box;
        feet.extend(0.0, -1.0e-6, 0.0);
        let floor_y = feet.min_y().floor() as i32;
        let distance = |(bx, by, bz): (i32, i32, i32)| {
            (x - (bx as f64 + 0.5)).powi(2)
                + (y - (by as f64 + 0.5)).powi(2)
                + (z - (bz as f64 + 0.5)).powi(2)
        };
        touched_blocks(&feet, 0.0)
            .take_while(|position| position.1 == floor_y)
            .filter(|&(bx, by, bz)| {
                let state = self.context.block_id(cx.session, bx, by, bz);
                let collision = if self.can_walk_on_lava() {
                    CollisionManager::get_collision_lava_walking(state, by, &self.component.bounding_box)
                } else {
                    BlockUtils::get_collision(state)
                };
                collision.is_some_and(|collision| collision.check_intersection_i(bx, by, bz, &feet))
            })
            // The last one counts if two are as close
            .reduce(|a, b| if distance(b) <= distance(a) { b } else { a })
    }

    fn block_under_support(&self, cx: Cx, distance: f32) -> BlockState {
        let (x, _, z) = self.supporting_block(cx).unwrap_or_else(|| self.center());
        let y = self.component.bounding_box.min_y() - distance as f64;
        self.block(cx, (x, y.floor() as i32, z))
    }

    /// The block that decides how fast the vehicle is. Below a slab, it is the block under it.
    fn velocity_block(&self, cx: Cx) -> BlockState {
        self.block_under_support(cx, 0.500001)
    }

    fn velocity_multiplier(&self, cx: Cx) -> f32 {
        let is_slow = |state| is(state, "soul_sand") || is(state, "honey_block");
        let center = self.center_block(cx);
        if is(center, "water") || is(center, "bubble_column") {
            return 1.0;
        }
        if is_slow(center) || is_slow(self.velocity_block(cx)) { 0.4 } else { 1.0 }
    }

    fn jump_multiplier(&self, cx: Cx) -> f32 {
        let is_sticky = |state| is(state, "honey_block");
        if is_sticky(self.center_block(cx)) || is_sticky(self.velocity_block(cx)) { 0.5 } else { 1.0 }
    }
}

const HORIZONTAL: [(i32, i32); 4] = [(0, -1), (0, 1), (-1, 0), (1, 0)];

fn is(state: BlockState, id: &str) -> bool {
    state.block().is_some_and(|block| block.id() == id)
}

fn scale(motion: Vec3f, (x, y, z): (f32, f32, f32)) -> Vec3f {
    Vec3f::new(motion.x * x, motion.y * y, motion.z * z)
}

fn shrunk(bounding_box: &BoundingBox, amount: f64) -> BoundingBox {
    let mut shrunk = *bounding_box;
    shrunk.expand(-amount);
    shrunk
}

/// The blocks in a box that is made a bit smaller, so blocks next to it don't count
fn touched_blocks(bounding_box: &BoundingBox, margin: f64) -> impl Iterator<Item = (i32, i32, i32)> {
    let inside = shrunk(bounding_box, margin);
    let range = |min: f64, max: f64| min.floor() as i32..=max.floor() as i32;
    let xs = range(inside.min_x(), inside.max_x());
    let zs = range(inside.min_z(), inside.max_z());
    range(inside.min_y(), inside.max_y()).flat_map(move |y| {
        let zs = zs.clone();
        xs.clone().flat_map(move |x| zs.clone().map(move |z| (x, y, z)))
    })
}

fn fluid_height(fluid: Fluid, state: i32) -> f64 {
    match fluid {
        Fluid::Water => get_water_height(state),
        Fluid::Lava => get_lava_height(state),
        Fluid::Empty => -1.0,
    }
}

/// The height that decides where a fluid flows to
fn logical_height(fluid: Fluid, state: i32) -> f64 {
    fluid_height(fluid, state).min(MAX_LOGICAL_FLUID_HEIGHT)
}

/// Ported from: `VehicleComponent.isFlowBlocked`
fn blocks_flow(fluid: Fluid, state: i32) -> bool {
    !is(BlockState::from_java_id(state), "ice")
        && get_fluid(state) != fluid
        && BlockUtils::get_collision(state).is_some_and(|collision| collision.is_solid())
}

fn view_vector(pitch: f32, yaw: f32) -> Vec3f {
    calculate_view_vector(pitch, yaw).into()
}

/// How strong a jump is, which the player charged from 0 to 100
fn jump_scale(charge: f32) -> f32 {
    if charge >= 90.0 { 1.0 } else { 0.4 + 0.4 * charge / 90.0 }
}

impl ClientVehicle for VehicleController {
    fn vehicle_kind(&self) -> VehicleKind { self.kind }
}

/// Whether we move a vehicle, because the client does not do that itself. One that rides something
/// goes where that goes, and the server doesn't accept moves for it.
///
/// Ported from: `ClientVehicle.shouldSimulateMovement`
pub fn should_simulate(session: &GeyserSession, vehicle: &dyn Entity) -> bool {
    vehicle.base().vehicle().is_none() && can_simulate(session, vehicle)
}

/// Whether the player controls the vehicle and the client does not move it itself
///
/// Ported from: `ClientVehicle.canSimulateMovement`
fn can_simulate(session: &GeyserSession, vehicle: &dyn Entity) -> bool {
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
#[path = "vehicle_tests.rs"]
mod vehicle_tests;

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
}
