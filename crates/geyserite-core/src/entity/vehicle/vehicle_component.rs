//! Shared mounted-vehicle physics and the live session controller.
//!
//! Ported from: org/geysermc/geyser/entity/vehicle/VehicleComponent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/vehicle/VehicleComponent.java

use bedrock_protocol_rs::packet::{MoveEntityDeltaFlag, MoveEntityDeltaPacket};

use crate::entity::{EntityFlag, Vec3f};
use crate::level::block::{get_lava_height, get_slipperiness, get_water_height};
use crate::level::physics::{BoundingBox, CollisionManager};
use crate::session::GeyserSession;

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
            move_speed: 0.1,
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
            VehicleEffect::Weaving | VehicleEffect::JumpBoost => {}
        }
    }

    pub fn remove_effect(&mut self, effect: VehicleEffect) {
        match effect {
            VehicleEffect::Levitation => self.effect_levitation = 0,
            VehicleEffect::SlowFalling => self.effect_slow_falling = false,
            VehicleEffect::Weaving | VehicleEffect::JumpBoost => {}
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

/// The state formerly stored by concrete Java `BoatEntity`, `PigEntity`,
/// `AbstractHorseEntity`, `CamelEntity`, `AbstractNautilusEntity`, and
/// `HappyGhastEntity` classes. Exactly one instance exists while the session
/// player rides a supported vehicle.
#[derive(Debug, Clone)]
pub struct VehicleController {
    kind: VehicleKind,
    vehicle_geyser_id: u64,
    component: VehicleComponent,
    input: (f32, f32),
    jump_strength: f32,
    was_jumping: bool,
    jumping_ticks: i32,
    jump_scale: f32,
    client_predicted: bool,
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
        if kind == VehicleKind::HappyGhast { component.move_speed = 0.05; }
        Self {
            kind, vehicle_geyser_id, component, input: (0.0, 0.0), jump_strength: 0.0,
            was_jumping: false, jumping_ticks: -10, jump_scale: 0.0, client_predicted: false, boat: BoatVehicleComponent::default(),
            boostable: BoostableVehicleComponent::default(), camel: CamelVehicleComponent::default(),
            horse: HorseVehicleComponent::default(), nautilus: NautilusVehicleComponent::new(0.1),
            happy_ghast: HappyGhastVehicleComponent::default(),
        }
    }

    pub fn kind(&self) -> VehicleKind { self.kind }
    pub fn vehicle_geyser_id(&self) -> u64 { self.vehicle_geyser_id }
    pub fn component(&self) -> &VehicleComponent { &self.component }
    pub fn component_mut(&mut self) -> &mut VehicleComponent { &mut self.component }
    pub fn set_client_predicted(&mut self, value: bool) { self.client_predicted = value; }
    pub fn set_input(&mut self, input: (f32, f32)) { self.input = input; }
    pub fn set_jump_strength(&mut self, strength: f32) { self.jump_strength = strength; }

    /// Java `BedrockPlayerAuthInputTranslator.processVehicleInput` horse/nautilus
    /// jump-charge state. Returns the final Java packet payload when the key is released.
    pub fn update_jump_input(&mut self, holding_jump: bool) -> Option<i32> {
        if !self.kind.is_horse_family() || self.nautilus.dash_cooldown > 0 { return None; }
        if self.jumping_ticks < 0 {
            self.jumping_ticks += 1;
            if self.jumping_ticks == 0 { self.jump_scale = 0.0; }
        }
        let released = self.was_jumping && !holding_jump;
        if released {
            let strength = (self.jump_scale * 100.0).floor() as i32;
            self.jumping_ticks = -10;
            self.jump_strength = strength as f32;
            if self.kind == VehicleKind::Horse { self.horse.allow_stand_sliding = true; }
            self.was_jumping = false;
            return Some(strength);
        }
        if !self.was_jumping && holding_jump {
            self.jumping_ticks = 0;
            self.jump_scale = 0.0;
        } else if holding_jump {
            self.jumping_ticks += 1;
            self.jump_scale = if self.jumping_ticks < 10 {
                self.jumping_ticks as f32 * 0.1
            } else {
                0.8 + 2.0 / (self.jumping_ticks - 9) as f32 * 0.1
            };
        } else {
            self.jump_scale = 0.0;
        }
        self.was_jumping = holding_jump;
        None
    }
    pub fn start_boost(&mut self, length: i32) { self.boostable.start_boost(length); }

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
            VehicleAttribute::MovementEfficiency => {
                self.component.movement_efficiency = value;
                self.nautilus.movement_efficiency = value;
            }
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
        if !self.should_simulate_movement() {
            return;
        }
        let Some(entity) = session.entity_cache().read().get_entity_by_geyser_id(self.vehicle_geyser_id) else { return; };
        let base = entity.base();
        let position = base.position();
        self.component.move_absolute(position);
        let mut motion = base.motion();
        let mut yaw = base.yaw();
        let mut pitch = base.pitch();

        if self.kind == VehicleKind::Boat {
            self.tick_boat(session, base, &mut motion, &mut yaw, &mut pitch);
        } else {
            self.tick_living(session, base, &mut motion, &mut yaw, &mut pitch);
        }
    }

    fn tick_boat(&mut self, session: &GeyserSession, base: &crate::entity::EntityBase, motion: &mut Vec3f, yaw: &mut f32, pitch: &mut f32) {
        let (new_yaw, mx, mz, steering_left, steering_right) = self.boat.control(*yaw, self.input);
        *yaw = new_yaw;
        *motion = motion.add(Vec3f::new(mx, 0.0, mz));
        session.set_steering_left(steering_left);
        session.set_steering_right(steering_right);
        // `floatBoat`: air drag is 0.9; water collision is represented by the
        // center fluid check below and uses Java's 0.9 horizontal multiplier.
        let fluid = self.fluid_at_center(session);
        let friction = if fluid.0 > 0.0 { 0.9 } else { 0.9 };
        motion.x *= friction;
        motion.z *= friction;
        motion.y -= 0.04;
        self.move_with_collision(session, base, motion, *yaw, *pitch, true);
    }

    fn tick_living(&mut self, session: &GeyserSession, base: &crate::entity::EntityBase, motion: &mut Vec3f, yaw: &mut f32, pitch: &mut f32) {
        let player = session.player_entity();
        let ridden_yaw = player.base().yaw();
        let ridden_pitch = player.base().pitch() * 0.5;
        match self.kind {
            VehicleKind::HappyGhast => *yaw = HappyGhastVehicleComponent::yaw_after_input(*yaw, ridden_yaw),
            VehicleKind::Nautilus => *yaw += super::happy_ghast_vehicle_component::wrap_degrees(ridden_yaw - *yaw) * 0.5,
            VehicleKind::Camel if self.camel.is_stationary(session.ticks()) => {},
            _ => { *yaw = ridden_yaw; *pitch = ridden_pitch; }
        }

        let mut ridden_input = match self.kind {
            VehicleKind::Horse | VehicleKind::Camel => (self.input.0 * 0.5, 0.0, self.input.1 * if self.input.1 < 0.0 { 0.25 } else { 1.0 }),
            VehicleKind::HappyGhast | VehicleKind::Nautilus => (self.input.0, 0.0, self.input.1),
            VehicleKind::Pig | VehicleKind::Strider => (self.input.0, 0.0, self.input.1),
            VehicleKind::Boat => unreachable!(),
        };
        let mut speed = self.vehicle_speed();
        if matches!(self.kind, VehicleKind::Pig | VehicleKind::Strider) { speed *= self.boostable.boost_multiplier(); self.boostable.tick_boost(); }
        if self.kind == VehicleKind::HappyGhast { ridden_input.1 = self.input.1; speed = self.happy_ghast.flying_speed * 5.0 / 3.0; }
        let mut input_velocity = VehicleComponent::input_vector(ridden_input, speed, *yaw);

        if self.kind == VehicleKind::Horse && self.jump_strength > 0.0 && base.is_on_ground() {
            input_velocity.y = self.horse.jump_velocity(1.0);
            if ridden_input.2 > 0.0 {
                let radians = yaw.to_radians();
                input_velocity.x += -0.4 * radians.sin() * HorseVehicleComponent::jump_scale(self.jump_strength);
                input_velocity.z += 0.4 * radians.cos() * HorseVehicleComponent::jump_scale(self.jump_strength);
            }
            self.jump_strength = 0.0;
        }
        if self.kind == VehicleKind::Camel && !self.camel.is_stationary(session.ticks()) && self.jump_strength > 0.0 && base.is_on_ground() {
            let strength = CamelVehicleComponent::jump_scale(self.jump_strength);
            let radians = (-player.base().yaw()).to_radians();
            input_velocity.x += radians.sin() * 22.2222 * strength * self.component.move_speed;
            input_velocity.z += radians.cos() * 22.2222 * strength * self.component.move_speed;
            input_velocity.y += 1.4285 * strength * (self.camel.horse_jump_strength + self.camel.effect_jump_boost as f32 * 0.1);
            self.jump_strength = 0.0;
        }
        if self.kind == VehicleKind::Nautilus && self.jump_strength > 0.0 {
            let (sin_pitch, cos_pitch) = player.base().pitch().to_radians().sin_cos();
            let yaw_radians = player.base().yaw().to_radians();
            let strength = NautilusVehicleComponent::jump_scale(self.jump_strength) * self.nautilus.move_speed;
            input_velocity.x += -yaw_radians.sin() * cos_pitch * strength;
            input_velocity.y += -sin_pitch * strength;
            input_velocity.z += yaw_radians.cos() * cos_pitch * strength;
            self.nautilus.set_dash_cooldown(40);
            self.jump_strength = 0.0;
        }

        *motion = motion.add(input_velocity);
        let fluid = self.fluid_at_center(session);
        self.component.in_water = fluid.0 > 0.0;
        if self.kind == VehicleKind::HappyGhast { *motion = motion.add(Vec3f::zero()); }
        let gravity = self.component.gravity(base.get_flag(EntityFlag::HasGravity), motion.y) as f32;
        if self.kind == VehicleKind::HappyGhast { *motion = Vec3f::new(motion.x * 0.91, motion.y * 0.91, motion.z * 0.91); }
        else if fluid.0 > 0.0 { *motion = Vec3f::new(motion.x * 0.8, motion.y - gravity / 16.0, motion.z * 0.8); }
        else if fluid.1 > 0.0 { *motion = Vec3f::new(motion.x * 0.5, motion.y - gravity / 4.0, motion.z * 0.5); }
        else {
            let (x, y, z) = self.component.bounding_box.bottom_center();
            let under = session.chunk_cache().read().get_block_at(x.floor() as i32, (y - 0.500001).floor() as i32, z.floor() as i32);
            let slipperiness = get_slipperiness(under);
            let drag = if base.is_on_ground() { 0.91 * slipperiness } else { 0.91 };
            // `landMovement`: movement speed is scaled by 0.6³/slipperiness³ on ground.
            if base.is_on_ground() && slipperiness > 0.0 {
                let correction = BASE_SLIPPERINESS_CUBED / slipperiness.powi(3);
                motion.x *= correction;
                motion.z *= correction;
            }
            *motion = Vec3f::new(motion.x * drag, motion.y - gravity, motion.z * drag);
        }
        self.nautilus.tick();
        self.move_with_collision(session, base, motion, *yaw, *pitch, false);
    }

    fn vehicle_speed(&self) -> f32 {
        match self.kind {
            VehicleKind::Boat => 0.0,
            VehicleKind::Horse => self.component.move_speed,
            VehicleKind::Camel => self.component.move_speed + if self.client_predicted { 0.1 } else { 0.0 },
            VehicleKind::Nautilus => if self.component.in_water { 0.0325 * self.nautilus.move_speed } else { 0.02 * self.nautilus.move_speed },
            VehicleKind::HappyGhast => 0.0,
            VehicleKind::Pig | VehicleKind::Strider => self.component.move_speed,
        }
    }

    fn fluid_at_center(&self, session: &GeyserSession) -> (f64, f64) {
        let (x, y, z) = self.component.bounding_box.bottom_center();
        let block = session.chunk_cache().read().get_block_at(x.floor() as i32, y.floor() as i32, z.floor() as i32);
        (get_water_height(block), get_lava_height(block))
    }

    fn move_with_collision(&mut self, session: &GeyserSession, base: &crate::entity::EntityBase, motion: &mut Vec3f, yaw: f32, pitch: f32, boat: bool) {
        motion.x = if motion.x.abs() < MIN_VELOCITY { 0.0 } else { motion.x };
        motion.y = if motion.y.abs() < MIN_VELOCITY { 0.0 } else { motion.y };
        motion.z = if motion.z.abs() < MIN_VELOCITY { 0.0 } else { motion.z };
        let corrected = CollisionManager::correct_movement_for_collisions(
            session, (motion.x as f64, motion.y as f64, motion.z as f64), &self.component.bounding_box, true, self.kind == VehicleKind::Strider,
        );
        let horizontal_collision = (corrected.0 - motion.x as f64).abs() > f64::EPSILON || (corrected.2 - motion.z as f64).abs() > f64::EPSILON;
        let on_ground = (corrected.1 - motion.y as f64).abs() > f64::EPSILON && motion.y < 0.0;
        self.component.bounding_box.translate(corrected.0, corrected.1, corrected.2);
        let (x, y, z) = self.component.bounding_box.bottom_center();
        let next = Vec3f::new(x as f32, y as f32, z as f32);
        if horizontal_collision { motion.x = 0.0; motion.z = 0.0; }
        if on_ground { motion.y = 0.0; }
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
    }
}

impl ClientVehicle for VehicleController {
    fn vehicle_kind(&self) -> VehicleKind { self.kind }
    fn vehicle_speed(&self) -> f32 { self.vehicle_speed() }
    fn should_simulate_movement(&self) -> bool { !self.client_predicted || !self.kind.is_client_predicted() }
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
}
