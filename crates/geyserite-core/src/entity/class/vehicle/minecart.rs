//! Minecarts
//!
//! Ported from: org/geysermc/geyser/entity/type/MinecartEntity.java

use bedrock_protocol_rs::packet::{MoveEntityDeltaFlag, MoveEntityDeltaPacket, SetEntityMotionPacket};
use bedrock_protocol_rs::types::entity_data_id;
use geyserite_protocol_java::data::EntityType;
use geyserite_protocol_java::packets::serverbound::Hand;
use geyserite_protocol_java::packets::MinecartStep;

use super::super::{Cx, EntityClass, Field, Root, Rotation};
use crate::entity::Vec3f;
use crate::origin::Shift;
use crate::util::math::wrap_degrees_f32;
use crate::util::{InteractionResult, InteractiveTag};

/// Minecarts further away than this from the player are not moved smoothly.
const MAX_LERP_DISTANCE_SQUARED: f32 = 64.0 * 64.0;
/// In how many ticks a minecart moves to its new position
const LERP_TICKS: i32 = 3;

#[derive(Default)]
pub struct MinecartEntity {
    parent: Root,
    lerp: Field<Lerp>,
    rail_lerp: Field<RailLerp>,
}

#[derive(Clone, Copy, Default)]
struct Lerp {
    target: Vec3f,
    steps: i32,
    dirty_yaw: bool,
    dirty_pitch: bool,
    dirty_head_yaw: bool,
}

/// The way along the rails, for the experimental minecarts of Java
#[derive(Clone, Default)]
struct RailLerp {
    /// What the server sent since the last way began
    next: Vec<MinecartStep>,
    current: Vec<MinecartStep>,
    /// Where the current way began
    start: Option<MinecartStep>,
    ticks_left: i32,
}

impl EntityClass for MinecartEntity {
    inherit!();

    fn set_custom_block(&self, cx: Cx, java_state: i32) {
        cx.put_byte(entity_data_id::CUSTOM_DISPLAY, (java_state != 0).into());
        cx.put_int(entity_data_id::DISPLAY_BLOCK_STATE, cx.session.bedrock_block_id(java_state) as i32);
    }

    fn set_custom_block_offset(&self, cx: Cx, offset: i32) {
        cx.put_int(entity_data_id::DISPLAY_OFFSET, offset);
    }

    fn move_absolute(&self, cx: Cx, position: Vec3f, rotation: Rotation, on_ground: bool, teleported: bool) {
        if !cx.session.is_using_experimental_minecart_logic()
            && position.distance_squared(cx.base().position()) < MAX_LERP_DISTANCE_SQUARED
            && is_near_player(cx, position)
        {
            set_rotation(cx, rotation, on_ground);
            self.lerp.set(Lerp {
                target: position,
                steps: LERP_TICKS,
                dirty_yaw: true,
                dirty_pitch: true,
                dirty_head_yaw: true,
            });
        } else {
            self.parent.move_absolute(cx, position, rotation, on_ground, teleported);
        }
    }

    fn move_relative(&self, cx: Cx, delta: Vec3f, rotation: Rotation, on_ground: bool) {
        let position = cx.base().position();
        if cx.session.is_using_experimental_minecart_logic() || delta == Vec3f::zero() || !is_near_player(cx, position)
        {
            self.parent.move_relative(cx, delta, rotation, on_ground);
            return;
        }
        let previous = cx.rotation();
        let lerp = self.lerp.get();
        let start = if lerp.steps == 0 { position } else { lerp.target };
        set_rotation(cx, rotation, on_ground);
        self.lerp.set(Lerp {
            target: start.add(delta),
            steps: LERP_TICKS,
            dirty_yaw: rotation.yaw != previous.yaw,
            dirty_pitch: rotation.pitch != previous.pitch,
            dirty_head_yaw: rotation.head_yaw != previous.head_yaw,
        });
    }

    fn shift(&self, cx: Cx, by: Shift) {
        self.parent.shift(cx, by);
        self.lerp.with(|lerp| lerp.target = by.vec(lerp.target));
        self.rail_lerp.with(|lerp| {
            for step in lerp.next.iter_mut().chain(&mut lerp.current).chain(&mut lerp.start) {
                by.move_point(&mut step.x, &mut step.y, &mut step.z);
            }
        });
    }

    fn tick(&self, cx: Cx) {
        if cx.session.is_using_experimental_minecart_logic() {
            self.tick_on_rails(cx);
        } else {
            self.tick_lerp(cx);
        }
    }

    fn bedrock_rotation(&self, cx: Cx) -> Vec3f {
        // On rails the client ignores the rotation
        Vec3f::new(0.0, cx.base().yaw(), 0.0)
    }

    fn does_jump_dismount(&self, _cx: Cx) -> bool {
        // As in Java. Players with a touchscreen could not leave it otherwise.
        false
    }

    fn test_interaction(&self, cx: Cx, _hand: Hand) -> InteractiveTag {
        match cx.java_type() {
            EntityType::ChestMinecart | EntityType::HopperMinecart => InteractiveTag::OpenContainer,
            EntityType::TntMinecart => InteractiveTag::None,
            _ if cx.session.sneaking() || cx.has_passengers() => InteractiveTag::None,
            _ => InteractiveTag::RideMinecart,
        }
    }

    fn interact(&self, cx: Cx, _hand: Hand) -> InteractionResult {
        let has_container = matches!(cx.java_type(), EntityType::ChestMinecart | EntityType::HopperMinecart);
        if has_container || !cx.session.sneaking() && !cx.has_passengers() {
            InteractionResult::Success
        } else {
            InteractionResult::Pass
        }
    }
}

impl MinecartEntity {
    /// The next part of the way along the rails
    pub fn add_steps(&self, steps: Vec<MinecartStep>) {
        self.rail_lerp.with(|lerp| lerp.next.extend(steps));
    }

    /// Ported from: `OldMinecartBehavior` in Java
    fn tick_lerp(&self, cx: Cx) {
        let lerp = self.lerp.get();
        if lerp.steps <= 0 {
            return;
        }
        self.lerp.set(Lerp { target: lerp.target, steps: lerp.steps - 1, ..Default::default() });

        let base = cx.base();
        let previous = base.position();
        let position = previous.lerp(lerp.target, 1.0 / lerp.steps as f32);
        base.set_position(position);

        let mut packet = move_packet(cx);
        packet.head_yaw = base.head_yaw();
        // Without `force_move`, as in Java, clients since 26.40 move it smoothly between the steps
        packet.set_flag(MoveEntityDeltaFlag::Teleporting, true);
        packet.set_flag(MoveEntityDeltaFlag::OnGround, base.is_on_ground());
        packet.set_flag(MoveEntityDeltaFlag::HasX, position.x != previous.x);
        packet.set_flag(MoveEntityDeltaFlag::HasY, position.y != previous.y);
        packet.set_flag(MoveEntityDeltaFlag::HasZ, position.z != previous.z);
        packet.set_flag(MoveEntityDeltaFlag::HasYaw, lerp.dirty_yaw);
        packet.set_flag(MoveEntityDeltaFlag::HasHeadYaw, lerp.dirty_head_yaw);
        packet.set_flag(MoveEntityDeltaFlag::HasPitch, lerp.dirty_pitch);
        cx.session.queue_packet_immediately(&packet);
    }

    /// Ported from: `NewMinecartBehavior` in Java
    fn tick_on_rails(&self, cx: Cx) {
        let base = cx.base();
        let Some(step) = self.rail_lerp.with(|lerp| lerp.tick(base.position(), base.motion(), cx.rotation())) else {
            return;
        };
        let motion = Vec3f::new(step.mov_x as f32, step.mov_y as f32, step.mov_z as f32);
        base.set_position(Vec3f::new(step.x as f32, step.y as f32, step.z as f32));
        base.set_motion(motion);
        base.set_yaw(180.0 - step.y_rot);
        base.set_pitch(step.x_rot);

        let mut packet = move_packet(cx);
        for flag in [
            MoveEntityDeltaFlag::HasX,
            MoveEntityDeltaFlag::HasY,
            MoveEntityDeltaFlag::HasZ,
            MoveEntityDeltaFlag::HasYaw,
            MoveEntityDeltaFlag::HasPitch,
        ] {
            packet.set_flag(flag, true);
        }
        cx.session.queue_packet_immediately(&packet);
        cx.session.queue_packet_immediately(&SetEntityMotionPacket {
            runtime_entity_id: base.geyser_id(),
            motion: motion.into(),
            tick: 0,
        });
    }
}

impl RailLerp {
    /// Returns where the minecart is now, or nothing if it doesn't move.
    fn tick(&mut self, position: Vec3f, motion: Vec3f, rotation: Rotation) -> Option<MinecartStep> {
        self.ticks_left -= 1;
        if self.ticks_left <= 0 {
            self.start = Some(MinecartStep {
                x: position.x.into(),
                y: position.y.into(),
                z: position.z.into(),
                mov_x: motion.x.into(),
                mov_y: motion.y.into(),
                mov_z: motion.z.into(),
                y_rot: rotation.yaw,
                x_rot: rotation.pitch,
                weight: 0.0,
            });
            self.current = std::mem::take(&mut self.next);
            self.ticks_left = if self.total_weight() == 0.0 { 0 } else { LERP_TICKS };
        }

        // Steps with more weight take more of the time
        let progress = (LERP_TICKS - self.ticks_left + 1) as f32 / LERP_TICKS as f32;
        let target_weight = self.total_weight() * progress;
        let mut weight = 0.0;
        let mut found = (self.current.len().checked_sub(1)?, 1.0);
        for (index, step) in self.current.iter().enumerate().filter(|(_, step)| step.weight > 0.0) {
            if weight + step.weight >= target_weight {
                found = (index, (target_weight - weight) / step.weight);
                break;
            }
            weight += step.weight;
        }
        let (index, delta) = found;
        let end = &self.current[index];
        let start = if index > 0 { &self.current[index - 1] } else { self.start.as_ref()? };
        let lerp = |start: f64, end: f64| start + f64::from(delta) * (end - start);
        let lerp_rotation = |start: f32, end: f32| start + delta * wrap_degrees_f32(end - start);
        Some(MinecartStep {
            x: lerp(start.x, end.x),
            y: lerp(start.y, end.y),
            z: lerp(start.z, end.z),
            mov_x: lerp(start.mov_x, end.mov_x),
            mov_y: lerp(start.mov_y, end.mov_y),
            mov_z: lerp(start.mov_z, end.mov_z),
            y_rot: lerp_rotation(start.y_rot, end.y_rot),
            x_rot: lerp_rotation(start.x_rot, end.x_rot),
            weight: end.weight,
        })
    }

    fn total_weight(&self) -> f32 {
        self.current.iter().map(|step| step.weight).sum()
    }
}

fn set_rotation(cx: Cx, rotation: Rotation, on_ground: bool) {
    cx.base().set_rotation(rotation.yaw, rotation.pitch, rotation.head_yaw);
    cx.base().set_on_ground(on_ground);
}

fn is_near_player(cx: Cx, position: Vec3f) -> bool {
    position.distance_squared(cx.session.player_entity().position()) < MAX_LERP_DISTANCE_SQUARED
}

fn move_packet(cx: Cx) -> MoveEntityDeltaPacket {
    let mut packet = MoveEntityDeltaPacket::new(cx.entity.geyser_id());
    let position = cx.entity.bedrock_position();
    (packet.x, packet.y, packet.z) = (position.x, position.y, position.z);
    (packet.yaw, packet.pitch) = (cx.base().yaw(), cx.base().pitch());
    packet
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(x: f64, weight: f32) -> MinecartStep {
        MinecartStep { x, y: 0.0, z: 0.0, mov_x: 0.0, mov_y: 0.0, mov_z: 0.0, y_rot: 0.0, x_rot: 0.0, weight }
    }

    #[test]
    fn a_minecart_follows_its_steps_in_three_ticks() {
        let mut lerp = RailLerp { next: vec![step(1.0, 1.0), step(5.0, 2.0)], ..Default::default() };
        let mut position = Vec3f::zero();
        let mut way = Vec::new();
        for _ in 0..4 {
            if let Some(step) = lerp.tick(position, Vec3f::zero(), Rotation::default()) {
                position.x = step.x as f32;
                way.push(step.x);
            }
        }
        assert_eq!(way, [1.0, 3.0, 5.0]);
    }
}
